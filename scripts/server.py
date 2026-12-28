#!/usr/bin/env python3
"""A real Soulshale server with this plugin, in a new world below target/server.

usage: server.py run [--wasm]                     starts it with its console; `stop` ends it
       server.py test [--native|--wasm]           tries both builds, or one: commands, settings, files, and
                                                  what players may do
       server.py tricks [--native|--wasm] [<case>...]
                                                  the cases of docs/known-tricks.md, both builds side by
                                                  side; takes minutes
       server.py costs [--native|--wasm] [<what>...]
                                                  what 50,000 regions cost machines, explosions and
                                                  walking players: native in instructions, with
                                                  valgrind, WASM and with CLOCK=1 in time
       server.py crash                            what stays refused while the WASM build starts
                                                  again after a crash
       server.py measure [--wasm] <command>...    tick time and peak memory after each command

Builds the packages first; SKIP_BUILD=1 uses those in dist/. `test` and `tricks` run several servers side
by side, fewer on a busy machine and SERVERS=<n> at most. The server is the release of Soulshale
named below, or the program SERVER names. LAYER names a folder with the WebAssembly layer to use
instead of the one the server brings along; the WASM build needs 0.1.5 or newer.
By starting the server you accept Minecraft's EULA (https://aka.ms/MinecraftEULA). `measure` needs
Linux.
"""

import hashlib
import json
import os
import pathlib
import platform
import re
import shutil
import socket
import struct
import subprocess
import sys
import threading
import time
import urllib.request
import uuid

import costs
import fights
import trial_chunks
import trial_commands
import trial_crash
import trial_dying
import trial_halt
import trial_hiding
import trial_pushing
import trial_identity
import trial_neighbour
import trial_extra
import trial_permits
import trial_blacklist
import trial_settings
import trial_worlds
import tricks
from borders import SETTINGS as BORDERS, light, test_borders
from project import ID, ROOT, TARGET, VERSION, WASM_WAITS
from side_by_side import claimed, compiled_once, free_port, launched, share_out, unpacked_once
from trial_movement import test_movement

RELEASE = "0.1.0-beta.40"
GAME = "26.4.1"
BUILDS = {
    ("Linux", "x86_64"): ("linux-x86_64-gnu", "c35786199907934ac91a0741193dbb7cbe5101fe22f11746716e389fdd5b2c8d"),
    ("Linux", "aarch64"): ("linux-aarch64-gnu", "7b00c8e2348addd9c8d62e3fe0bfbc75bf3963f285d5158c662f020bf8dc4889"),
    ("Darwin", "arm64"): ("macos-aarch64", "452955fc258ebef066cf558cce38766134028c05fc7909a350773cdfa19b4e6c"),
    ("Darwin", "x86_64"): ("macos-x86_64", "63bae64f010685294f1f12bc6685eec6f672567ae8512dc1461802a9b4d05bcc"),
}
SETTINGS = """online-mode=false
level-type=minecraft\\:flat
level-seed=1
gamemode=creative
allow-flight=true
spawn-protection=0
spawn-monsters=false
max-tick-time=-1
pause-when-empty-seconds=-1
"""
CACHE = pathlib.Path(os.environ.get("XDG_CACHE_HOME") or pathlib.Path.home() / ".cache") / "soulshale-plugin-tools"
START_SECONDS = 120
STOP_SECONDS = 60
# How long a player waits for what must not come, after a click on a being and after steps, before
# asking the server whether it is done with them. It says so by itself after a click on a block.
PATIENCE_SECONDS = 0.25
# On a loaded machine a server stands still for a while. So much longer than expected is waited for
# what has to come.
PATIENCE = 4


def server_program():
    """The pinned release, downloaded once and checked, or the program SERVER names."""
    if own := os.environ.get("SERVER"):
        return pathlib.Path(own).resolve(strict=True)
    key = (platform.system(), platform.machine())
    if key not in BUILDS:
        sys.exit(f"no server build for {key}")
    build, sha256 = BUILDS[key]
    name = f"soulshale-{RELEASE}-mc{GAME}-{build}"
    program = CACHE / name
    if not program.exists():
        CACHE.mkdir(parents=True, exist_ok=True)
        url = f"https://github.com/hthoene/soulshale/releases/download/v{RELEASE}%2Bmc{GAME}/{name}"
        print(f"downloading {url}", flush=True)
        with urllib.request.urlopen(url) as answer:
            content = answer.read()
        if hashlib.sha256(content).hexdigest() != sha256:
            sys.exit(f"{name}: the download has another SHA-256 than expected")
        part = program.with_suffix(f".{os.getpid()}")
        part.write_bytes(content)
        part.chmod(0o755)
        part.replace(program)
    return program


class Server:
    """A running server; its console output is kept in console.log and in `lines`."""

    def __init__(self, wasm, console=False, again=False, trial="", under=(), also=()):
        """With `again` everything stays as the server before it left it. Servers side by side
        are a `trial` each. `under` is a program that runs the server, with its arguments. `also` are
        more plugins, each with the folder it belongs into."""
        self.wasm = wasm
        self.trial = trial
        self.under = under
        kind = ("wasm" if wasm else "native") + trial
        self.folder = TARGET / "server" / kind
        claimed(self.folder).close()
        if again:
            properties = (self.folder / "server.properties").read_text()
            self.port = int(re.search(r"server-port=(\d+)", properties)[1])
            self.rcon_port = int(re.search(r"rcon\.port=(\d+)", properties)[1])
            self.start(console)
            return
        # Everything is new but Minecraft's data, which is unpacked once for all servers.
        shutil.rmtree(self.folder, ignore_errors=True)
        unpacked_once(self.folder, CACHE, GAME)
        plugins = self.folder / "plugins" / "wasm" if wasm else self.folder / "plugins"
        plugins.mkdir(parents=True)
        shutil.copy(ROOT / "dist" / f"{ID}.{'wasm' if wasm else 'soul'}", plugins)
        self.port, self.rcon_port = 25565 if console else free_port(CACHE), free_port(CACHE)
        rcon = "" if console else f"enable-rcon=true\nrcon.port={self.rcon_port}\nrcon.password=trial-trial\n"
        if wasm or any(folder == "plugins/wasm" for folder, _ in also):
            if layer := os.environ.get("LAYER"):
                shutil.copytree(layer, self.folder / "plugins/wasm", dirs_exist_ok=True)
        for folder, package in also:
            (self.folder / folder).mkdir(parents=True, exist_ok=True)
            if package.is_dir():
                shutil.copytree(package, self.folder / folder / package.name)
            else:
                shutil.copy(package, self.folder / folder)
        if wasm:
            # Without them nobody asks the plugin about commands, other plugins get no answers, and
            # regions run no commands.
            grants = ["commands.watch", "services.provide", "commands.run", "commands.console", "files.read.WorldGuard"]
            (plugins / "permissions.toml").write_text(f"[grants]\n{ID} = {json.dumps(grants)}\n")
            # The layer opens it when the plugin starts.
            (self.folder / "plugins/WorldGuard").mkdir(parents=True, exist_ok=True)
        (self.folder / "eula.txt").write_text("eula=true\n")
        (self.folder / "server.properties").write_text(f"server-port={self.port}\n{rcon}{SETTINGS}")
        self.start(console)

    def start(self, console):
        with compiled_once(self.folder / "plugins/wasm", TARGET / "server/compiled"):
            self.launch(console)

    def launch(self, console):
        self.lines = []
        self.news = threading.Condition()
        # The plugin says which handlers wake and rest.
        env = {"SOULSHALE_LOG": "info" if console else "debug", **os.environ}
        self.process = launched(self.folder, [*self.under, server_program()], console, env=env)
        if not console:
            threading.Thread(target=self.read, daemon=True).start()
            self.wait_for(r"Done \(", START_SECONDS * (5 if self.under else 1))

    def read(self):
        with open(self.folder / "console.log", "w") as log:
            for line in self.process.stdout:
                line = re.sub(r"\x1b\[[0-9;]*m", "", line.rstrip())
                print(line, file=log, flush=True)
                with self.news:
                    self.lines.append(line)
                    self.news.notify_all()
        self.process.wait()
        with self.news:
            self.news.notify_all()

    def wait_for(self, pattern, seconds, start=0):
        """The first line from `start` on that matches."""

        def find():
            return next((l for l in self.lines[start:] if re.search(pattern, l)), None)

        with self.news:
            self.news.wait_for(lambda: find() or self.process.poll() is not None, seconds * PATIENCE)
            if found := find():
                return found
        self.process.kill()
        tail = "\n".join([line for line in self.lines if "/DEBUG]" not in line][-30:])
        sys.exit(f"no line like {pattern!r} within {seconds} s:\n{tail}")

    def say(self, command):
        self.process.stdin.write(command + "\n")
        self.process.stdin.flush()

    def ask(self, command, pattern, seconds=10):
        start = len(self.lines)
        self.say(command)
        return self.wait_for(pattern, seconds, start)

    def from_afar(self, *commands):
        """What an RCON client reads after each command, and after how many seconds."""
        with socket.create_connection(("127.0.0.1", self.rcon_port), 10) as line, line.makefile("rb") as answers:

            def say(kind, text):
                body = struct.pack("<ii", 1, kind) + text.encode() + b"\0\0"
                line.sendall(struct.pack("<i", len(body)) + body)
                return answers.read(struct.unpack("<i", answers.read(4))[0])[8:-2].decode()

            say(3, "trial-trial")
            for command in commands:
                start = time.monotonic()
                yield say(2, command), time.monotonic() - start

    def stop(self):
        self.process.stdin.write("stop\n")
        self.process.stdin.flush()
        try:
            code = self.process.wait(STOP_SECONDS)
        except subprocess.TimeoutExpired:
            self.process.kill()
            sys.exit(f"the server did not stop within {STOP_SECONDS} s")
        if code:
            sys.exit(f"the server ended with {code}, see {self.folder / 'console.log'}")

    def memory_mb(self, field):
        status = pathlib.Path(f"/proc/{self.process.pid}/status").read_text()
        return int(re.search(rf"{field}:\s+(\d+)", status)[1]) // 1024

    def reset_peak(self):
        pathlib.Path(f"/proc/{self.process.pid}/clear_refs").write_text("5")


class Player:
    """A player on a server. `heard` holds what the server sent, as words."""

    def __init__(self, server, name, address="localhost"):
        self.server = server
        self.name = name
        self.heard = []
        self.process = subprocess.Popen(
            [TARGET / "tester/debug/player", str(server.port), name, address],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
        )
        threading.Thread(target=self.read, daemon=True).start()
        self.wait_for("at")

    def read(self):
        for line in self.process.stdout:
            self.heard.append(line.rstrip("\n").split(" ", 1)[1])

    def wait_for(self, kind, start=0, seconds=20):
        """The first line of this kind from `start` on, without the kind."""
        until = time.monotonic() + seconds
        while time.monotonic() < until:
            for line in self.heard[start:]:
                if (line + " ").startswith(kind + " "):
                    return line[len(kind) + 1 :]
            time.sleep(0.02)
        sys.exit(f"{self.name} got no {kind!r} within {seconds} s; last: {self.heard[-10:]}")

    def sees(self, around, before, seconds=10):
        """The number under which the player knows the being that the commands `before` summon there, as soon as
        it is in sight."""
        kind = next(command.split()[1] for command in before if command.startswith("summon "))
        one = f"@e[type={kind},distance=..4,limit=1]"
        answer = self.server.ask(f"execute {around} run data get entity {one} UUID", r"entity data:|No entity")
        parts = re.findall(r"-?\d+", answer.split("data:")[1])
        uuid = "".join(f"{int(part) % 2**32:08x}" for part in parts)
        return self.wait_for_being(uuid, seconds)

    def wait_for_being(self, id, seconds=20):
        """The number under which the player knows the being with this UUID, as soon as it is in sight."""
        until = time.monotonic() + seconds
        while time.monotonic() < until:
            seen = [line.split()[1] for line in self.heard if line.startswith("being ") and line.endswith(id)]
            if seen:
                return seen[-1]
            time.sleep(0.02)
        sys.exit(f"{self.name} does not see the being {id}")

    def send(self, line):
        self.process.stdin.write(line + "\n")
        self.process.stdin.flush()

    def do(self, line):
        """Does it and answers what the server sent since."""
        start = len(self.heard)
        self.send(line)
        if line.split()[0] in ("click", "use", "break"):
            self.wait_for("done", start)
            # What the player is told can come a moment later.
            time.sleep(0.1)
        else:
            time.sleep(PATIENCE_SECONDS)
            self.settle()
        return self.heard[start:]

    def settle(self):
        """Waits until the server has dealt with everything the player did, however busy it is."""
        start = len(self.heard)
        self.send("settle")
        self.wait_for("settled", start)

    def told(self, line, answers=False):
        """Does it and answers what the player reads then. `answers`: something comes, however late."""
        start = len(self.heard)
        heard = self.do(line)
        if answers:
            self.wait_for("chat", start)
            heard = self.heard[start:]
        # The game's own news about commands of the console can come late.
        news = ("chat.type.admin", "gameMode.changed")
        return [text[5:] for text in heard if text.startswith("chat ") and not any(word in text for word in news)]

    def go(self, x, y, z):
        start = len(self.heard)
        self.server.say(f"tp {self.name} {x} {y} {z}")
        self.wait_for("at", start)

    def leave(self):
        self.process.stdin.close()
        self.process.wait(10)


def build_tester():
    manifest = ROOT / "scripts/tester/Cargo.toml"
    build = f"cargo build --quiet --locked --manifest-path {manifest} --target-dir {TARGET / 'tester'}"
    subprocess.run(["bash", "-c", f". {ROOT}/scripts/env.sh && {build}"], check=True)


def report(*words):
    # In one piece, since both builds are tried at the same time.
    sys.stdout.write(" ".join(str(word) for word in words) + "\n")
    sys.stdout.flush()


def test(builds):
    build_tester()

    def one(kind, _, trials):
        for _, trial in trials:
            trial(kind.startswith("WASM"))

    tried = (test_build, test_moving, test_rights, test_fighting, test_nature, test_settings, test_neighbour, test_commands, test_blacklist, test_permits, test_extra, test_ways, test_doors, test_felt, test_lists, test_items, test_dying, test_chunks, test_halt, test_hiding, test_pushing, test_worlds, test_identity)
    # Each on servers of its own.
    kinds = {f"{'WASM' if wasm else 'native'} {trial.__name__}": {trial.__name__: trial} for trial in tried for wasm in builds}
    failed = share_out(kinds, one, TARGET / "server/took-test.json")
    for kind, _, error in failed:
        report("FAILED", f"{kind}:", error)
    if failed:
        sys.exit(1)


BROKEN = """regions:
  gate: {type: cuboid, min: {x: 0, y: 0, z: 0}
"""


def regions(count):
    """Regions as somebody writes them by hand, the first ones with what SoulGuard does not know."""
    first = """regions:
  town: {type: cuboid, min: {x: 0, y: 0, z: 0}, max: {x: 99, y: 99, z: 99}, flags: {worth: 5}}
"""
    plot = "  p{0}: {{type: cuboid, min: {{x: {0}, y: 0, z: 0}}, max: {{x: {0}, y: 9, z: 9}}, parent: town}}\n"
    return first + "".join(plot.format(number) for number in range(1, count))


def protected():
    """Where players try what they may: the ground of the flat world is at y -61."""
    # The UUID a server without accounts gives to Anna.
    anna = uuid.UUID(bytes=hashlib.md5(b"OfflinePlayer:Anna").digest(), version=3)
    box = "type: cuboid, min: {{x: {}, y: {}, z: 200}}, max: {{x: {}, y: 99, z: 209}}"
    return f"""regions:
  home: {{{box.format(200, -64, 209)}, members: {{unique-ids: [{anna}]}}}}
  yard: {{{box.format(210, -64, 219)}, members: {{players: [anna]}}, flags: {{deny-message: '`rNo, %name%: %what%!'}}}}
  attic: {{{box.format(220, -59, 229)}}}
"""


# For the world where players try things, stricter than by default: refusals follow each other quickly, and every one is to
# be heard. It is read at the start.
WORLD_SETTINGS = """refusals.repeat-after-ms = 0
refusals.repeat-entry-after-ms = 0
event-handling.interaction-whitelist = ["lever", "minecraft:minecart"]
strict.double-chests = true
strict.spawn-eggs-on-fluids = true
player-damage.disable-lava-damage = true
player-damage.teleport-on-suffocation = true
player-damage.teleport-on-void-falling = true
player-damage.disable-death-messages = true
mobs.block-vehicle-entry = true
mobs.anti-wolf-dumbness = true
"""


def test_players(server, worlds, ask, check):
    """What strangers and members may, with breaking and placing blocks."""
    ours = "SoulGuard » You are not allowed to {} here."
    # Without regions nothing is asked.
    for world in ("world", "world_nether"):
        (worlds / world / "regions.yml").write_text("regions: {}\n")
        server.ask(f"rg load -f -w {world}", rf"{world} is loaded\. Regions: 0\.")
    server.wait_for(r"handlers that rest: \[.*Break\).*Pass\)", 10)
    server.ask("forceload add 200 200 239 209", "force loaded")
    while "failed" in server.ask("execute if loaded 239 0 209", r"Test (passed|failed)"):
        time.sleep(0.1)
    anna, ben = Player(server, "Anna"), Player(server, "Ben")

    def block(x, y, z, kind):
        answer = server.ask(f"execute if block {x} {y} {z} {kind}", r"Test (passed|failed)")
        return "passed" in answer

    def tries(player, x, may, said=None):
        """Breaks the ground at x and places a stone on the ground beside it."""
        player.go(x + 0.5, -60, 203.5)
        server.ask(f"item replace entity {player.name} hotbar.0 with stone", "Replaced")
        where, name = f"at {x}", player.name
        for what, line, place, free in (
            ("break blocks", "break 1 -1 0", (x + 1, -61, 203), True),
            ("place blocks", "click main 0 -1 1", (x, -60, 204), False),
        ):
            heard = player.do(line)
            is_done = block(*place, "air") == free
            told = [text[5:] for text in heard if text.startswith("chat ") and "chat.type.admin" not in text]
            wanted = [] if may else [said.format(what)]
            check(is_done == may and told == wanted, f"{name} may {'' if may else 'not '}{what} {where}: {told}")
            smoke = any(text == "particles" for text in heard)
            check(smoke != may, f"{name} sees {'no ' if may else ''}smoke")
            if not may:
                back = "block {} {} {} ".format(*place)
                check(any(text.startswith(back) for text in heard), "the client gets the block again")

    tries(ben, 230, True)
    start = len(server.lines)
    (worlds / "world/regions.yml").write_text(protected())
    ask("rg load -w world", r"world is loaded\. Regions: 3\.")
    server.wait_for(r"handlers that wake: \[.*Break\).*Pass\)", 10, start)
    tries(anna, 201, True)
    tries(ben, 203, False, ours)
    tries(anna, 211, True)
    tries(ben, 213, False, "No, Ben: {}!")
    speaks_to_each(server, worlds, anna, ben, check)
    tries(ben, 233, True)

    # The upper half of a door lies in the region, the lower one does not.
    ben.go(222.5, -60, 203.5)
    server.ask("item replace entity Ben hotbar.0 with oak_door", "Replaced")
    told = ben.do("click main 0 -1 2")
    check(f"chat {ours.format('place blocks')}" in told and block(222, -60, 205, "air"), "no half of a door")
    server.ask("setblock 224 -60 203 oak_door[half=lower]", "Changed")
    server.ask("setblock 224 -59 203 oak_door[half=upper]", "Changed")
    told = ben.do("break 2 0 0")
    check(f"chat {ours.format('break blocks')}" in told and block(224, -60, 203, "oak_door"), "the door stays")
    told = [text for line in ("break 2 0 0", "break 2 1 0") for text in ben.do(line)]
    check(len([text for text in told if text.startswith("chat ")]) == 2, "and Ben is told each time")

    test_using(server, anna, ben, check)
    test_tricks(server, anna, ben, check)
    test_whitelist(server, ben, check)
    server.ask("op Ben", "operator")
    tries(ben, 205, True)
    ben.do("/rg bypass")
    tries(ben, 207, False, ours)
    ben.do("/rg bypass on")
    tries(ben, 207, True)
    ben.do("/rg bypass off")
    ben.leave()
    ben = Player(server, "Ben")
    said = ben.wait_for("chat SoulGuard » Regions")
    check(said.startswith("do not hold you up"), "Ben is told on joining that the bypass is on again")
    try_teleports(server, ben, ask, check)
    ask("rg save -w world", r"world is saved")
    server.ask("gamemode creative Ben", "game mode")
    test_wand(server, ben, check)
    start = len(server.lines)
    (worlds / "world/regions.yml").write_text("regions: {}\n")
    server.ask("rg load -w world", r"world is loaded\. Regions: 0\.")
    server.wait_for(r"handlers that rest: \[.*Break\).*Pass\)", 10, start)
    check(not any("does not know these blocks" in line for line in server.lines), "all blocks are known")
    anna.leave()
    ben.leave()


def speaks_to_each(server, worlds, anna, ben, check):
    """What was refused, in a text of an admin: in the language of the reader. The language is one that whoever runs
    the server has added, and a part of it only."""
    config = worlds.parent / "config.toml"
    settings = config.read_text()
    default = '\ndefault-language = "{}"\n'.format
    check(default("en_us") in settings, "players read English unless an admin wants something else")
    english, german = "break blocks", "Blöcke abbauen"
    words = {
        "refused.here": "Du darfst hier %s.",
        "refused.what.break": "keine Blöcke abbauen",
        "refused.what.break.alone": german,
        "common.unknown-flag": "Die Option %s gibt es hier nicht.",
    }
    added = worlds.parent / "lang/de.json"
    added.parent.mkdir(exist_ok=True)
    added.write_text(json.dumps({f"soulguard.{key}": text for key, text in words.items()}))
    server.ask("rg removemember -w world yard Anna", "yard")
    for player in (anna, ben):
        player.go(213.5, -60, 203.5)
    for language, words in (("en_us", (english,) * 3), ("de", (english, english, german))):
        config.write_text(settings.replace(default("en_us"), default(language)))
        server.ask("soulguard reload", "Settings and texts are up to date")
        texts = {"de_at": german, **dict(zip(("en_us", "en_gb", "fr_fr"), words))}
        for player, (locale, wanted) in zip((ben, anna, anna, ben), texts.items()):
            player.do(f"speak {locale}")
            told = player.told("break 1 -1 0")
            check(told == [f"No, {player.name}: {wanted}!"], f"{locale}, otherwise {language}: {told}")
    for locale, wanted in (("de_de", "Du darfst hier keine Blöcke abbauen."), ("en_gb", "You are not allowed to break blocks here.")):
        ben.do(f"speak {locale}")
        ben.go(203.5, -60, 203.5)
        told = ben.told("break 1 -1 0")
        check(told == [f"SoulGuard » {wanted}"], f"our own sentence, {locale}: {told}")
    server.ask("op Ben", "operator")
    for locale, wanted in (("de_de", "Die Option -y gibt es hier nicht."), ("en_gb", "There is no flag -y here.")):
        ben.do(f"speak {locale}")
        told = ben.told("/rg list -y", answers=True)
        check(any(line.startswith(f"SoulGuard » {wanted}") for line in told), f"a text of the library, {locale}: {told}")
    ben.do("speak de_de")
    told = ben.told("/rg info nowhere", answers=True)
    check(any("nowhere" in line for line in told) and "»" in told[0], f"English where the language has no text: {told}")
    server.ask("deop Ben", "operator")
    ben.do("speak en_us")
    added.unlink()
    config.write_text(settings)
    server.ask("soulguard reload", "Settings and texts are up to date")
    server.ask("rg addmember -w world yard Anna", "yard")


def test_fights(server, worlds, ask, check):
    """Fighting, explosions, mobs and vehicles."""
    (worlds / "world/regions.yml").write_text(fights.regions())
    ask("rg load -w world", r"world is loaded\. Regions: 4\.")
    anna, ben = Player(server, "Anna"), Player(server, "Ben")
    fights.Fights(server, anna, ben, check).all()
    anna.leave()
    ben.leave()


def test_using(server, anna, ben, check):
    """Ben and Anna do the same with the same things in Anna's region, first Ben, who may not."""
    # They stand here and look south and down, at the ground two blocks away.
    x, y, z = 205, -60, 203
    for player in (anna, ben):
        player.go(x + 0.5, y, z + 0.5)
        player.do("look 0 45")
    there = f"{x} {y} {z + 2}"
    # Also what fell to the ground: no armour stand is placed where an item lies, and nobody is asked then.
    beings = "@e[distance=..9,type=!player]"
    around = f"positioned {there}"

    def passes(condition):
        return "passed" in server.ask(f"execute {around} {condition}", r"Test (passed|failed)")

    # A plate refuses without a word.
    server.say(f"setblock 207 {y} 206 stone_pressure_plate")
    for player, may in ((ben, False), (anna, True)):
        # What the last refusal said can still be on its way.
        time.sleep(0.5)
        start = len(player.heard)
        player.go(207.5, y, 206.5)
        player.do("look 0 45")
        is_down = "passed" in server.ask(f"execute if block 207 {y} 206 stone_pressure_plate[powered=true]", r"Test (passed|failed)")
        said = [text for text in player.heard[start:] if "SoulGuard »" in text]
        check(is_down == may, f"{player.name} may {'' if may else 'not '}press a plate")
        check(not said, f"{player.name} reads nothing about it: {said}")
        player.go(x + 0.5, y, z + 0.5)
    server.say(f"setblock 207 {y} 206 air")

    def tries(name, before, item, line, after, what, alone=False):
        """`before` are commands, `after` is what is so if it happened: a condition, or "screen"."""
        for command in (f"kill {beings}", "fill ~-2 ~ ~ ~2 ~2 ~2 air", *before):
            server.say(f"execute {around} run {command}")
        for player, other, may in ((ben, anna, False), (anna, ben, True)):
            if alone:
                other.go(230.5, y, z + 0.5)
                player.go(x + 0.5, y, z + 0.5)
            server.ask(f"item replace entity {player.name} hotbar.0 with {item}", "Replaced")
            if "being" in line:
                line = line.replace("being", player.sees(around, before))
            start = len(player.heard)
            told = player.told(line)
            if after == "screen":
                is_done = "screen" in player.heard[start:]
            else:
                is_done = passes(after)
            ours = [text for text in told if text.startswith("SoulGuard »")]
            wanted = [] if may else [f"SoulGuard » You are not allowed to {what} here."]
            check(is_done == may and ours == wanted, f"{player.name} may {'' if may else 'not '}{name}: {told}")

    click = "click main 0 0 2"
    ground = "click main 0 -1 2"
    tries("open a chest", ["setblock ~ ~ ~ chest"], "stone", click, "screen", "open containers")
    door = ["setblock ~ ~ ~ oak_door[half=lower]", "setblock ~ ~1 ~ oak_door[half=upper]"]
    tries("open a door", door, "stone", click, "if block ~ ~ ~ oak_door[open=true]", "use that")
    button = ["setblock ~ ~ ~ stone_button[face=floor]"]
    tries("press a button", button, "air", click, "if block ~ ~ ~ stone_button[powered=true]", "use that")
    bed = ["time set 18000", "setblock ~ ~ ~ red_bed[part=foot,facing=south]", "setblock ~ ~ ~1 red_bed[part=head,facing=south]"]
    tries("sleep", bed, "air", click, "if block ~ ~ ~1 red_bed[occupied=true]", "sleep")
    anna.go(x + 0.5, y, z + 0.5)
    server.say("time set day")
    tries("empty a bucket", [], "water_bucket", "use main", "if block ~ ~ ~ water", "place blocks")
    tries("fill a bucket", ["setblock ~ ~ ~ water"], "bucket", "use main", "if block ~ ~ ~ air", "break blocks")
    wheat = ["setblock ~ ~-1 ~ farmland", "setblock ~ ~ ~ wheat"]
    tries("use bone meal", wheat, "bone_meal", click, "unless block ~ ~ ~ wheat[age=0]", "use bone meal")
    server.say(f"execute {around} run setblock ~ ~-1 ~ grass_block")
    tries("write on a sign", ["setblock ~ ~ ~ oak_sign"], "air", click, "screen", "write on signs")
    tries("strip a log", ["setblock ~ ~ ~ oak_log"], "iron_axe", click, "if block ~ ~ ~ stripped_oak_log", "change that")
    frame = ["summon item_frame ~ ~ ~ {Facing:1b}"]
    tries("place a frame", [], "item_frame", ground, "if entity @e[distance=..4,type=item_frame]", "place that")
    tries("fill a frame", frame, "stone", "touch main being", "if data entity @e[type=item_frame,distance=..4,limit=1] Item", "change that")
    full = ["summon item_frame ~ ~ ~ {Facing:1b,Item:{id:'minecraft:stone',count:1}}"]
    tries("turn an item", full, "air", "touch main being", "if entity @e[type=item_frame,distance=..4,nbt={ItemRotation:1b}]", "turn that")
    tries("break a frame", frame, "air", "hit being", "unless entity @e[type=item_frame,distance=..4]", "break that")
    stands = "@e[type=armor_stand,distance=..4{}]"
    tries("place an armour stand", [], "armor_stand", ground, f"if entity {stands.format('')}", "place that")
    dressed = f"if entity {stands.format(',nbt={equipment:{head:{id:`minecraft:iron_helmet`}}}')}".replace("`", '"')
    tries("dress an armour stand", ["summon armor_stand ~ ~ ~"], "iron_helmet", "touch main being", dressed, "change that")
    # Nobody places a boat with somebody else before their eyes.
    boat = "if entity @e[type=oak_boat,distance=..4]"
    tries("place a boat", [], "oak_boat", "use main", boat, "place that", alone=True)
    ben.go(x + 0.5, y, z + 0.5)
    tries("place a cushion", [], "red_cushion", ground, "if entity @e[type=cushion,distance=..4]", "place that")
    leashed = "if data entity @e[type=oak_boat,distance=..4,limit=1] leash"
    tries("put a boat on a lead", ["summon oak_boat ~ ~ ~"], "lead", "touch main being", leashed, "use that")
    cow = "if entity @e[type=cow,distance=..4]"
    tries("let a cow out", [], "cow_spawn_egg", ground, cow, "place that")
    pond = ["fill ~-1 ~-1 ~ ~1 ~-1 ~2 water"]
    tries("let a cow out into water", pond, "cow_spawn_egg", "use main", cow, "place that")
    server.say(f"execute {around} run fill ~-1 ~-1 ~ ~1 ~-1 ~2 grass_block")
    tries("open a barrel", ["setblock ~ ~ ~ barrel"], "stone", click, "screen", "open containers")
    server.say(f"execute {around} run setblock ~ ~ ~ air")

    # A chest beside one in the region would become one with it.
    server.say(f"setblock 205 {y} 209 chest[facing=east]")
    ben.go(207.5, y, 210.5)
    ben.do("look 90 30")
    server.ask("item replace entity Ben hotbar.0 with chest", "Replaced")
    told = ben.told("click main -2 -1 0")
    alone = "passed" in server.ask(f"execute if block 205 {y} 209 chest[type=single]", r"Test (passed|failed)")
    check(alone and len(told) == 1, f"a chest outside does not join one inside: {told}")
    server.say(f"setblock 205 {y} 209 air")


def test_tricks(server, anna, ben, check):
    """What docs/known-tricks.md tells of blocks: afterwards all is as before, and no item lies there."""
    x, y, z = 205, -60, 203
    around = f"execute positioned {x} {y} {z + 2}"
    clean = "fill ~-2 ~ ~ ~2 ~2 ~4 air"

    def passes(condition):
        return "passed" in server.ask(f"{around} {condition}", r"Test (passed|failed)")

    def prepare(player, before, item):
        # Twice: an animal that has come by drops its meat when it dies.
        for command in (clean, *before, *["kill @e[type=!player,distance=..12]"] * 2):
            server.say(f"{around} run {command}")
        server.ask(f"item replace entity {player.name} hotbar.0 with {item}", "Replaced")

    def refused(name, before, item, line, same, what):
        """Ben does it, and `same` still holds."""
        prepare(ben, before, item)
        told = ben.told(line)
        is_same = passes(f"if block {same}")
        no_item = passes("unless entity @e[type=item,distance=..12]")
        wanted = [f"SoulGuard » You are not allowed to {what} here."]
        check(is_same and no_item and told == wanted, f"nothing comes of it to {name}: {told}, {is_same}, {no_item}")

    for player in (anna, ben):
        player.go(x + 0.5, y, z + 0.5)
        player.do("look 0 45")
    click = "click main 0 0 2"
    field = ["setblock ~ ~-1 ~ farmland", "setblock ~ ~ ~ wheat[age=7]"]
    refused("place a bed on ripe wheat", field, "red_bed", click, "~ ~ ~ wheat[age=7]", "place blocks")
    grass = ["setblock ~ ~-1 ~ grass_block", "setblock ~ ~ ~ short_grass"]
    refused("place a sunflower in grass", grass, "sunflower", click, "~ ~ ~ short_grass", "place blocks")
    refused("break a head", ["setblock ~ ~ ~ skeleton_skull"], "air", "break 0 0 2", "~ ~ ~ skeleton_skull", "break blocks")
    box = ["setblock ~ ~ ~ shulker_box{Items:[{Slot:0b,id:'minecraft:stone',count:1}]}"]
    refused("break a full shulker box", box, "air", "break 0 0 2", "~ ~ ~ shulker_box", "break blocks")
    roots = ["setblock ~ ~1 ~ dirt", "setblock ~ ~ ~ hanging_roots"]
    server.ask("gamemode survival Ben", "game mode")
    refused("break hanging roots", roots, "air", "break 0 0 2", "~ ~ ~ hanging_roots", "break blocks")
    server.ask("gamemode creative Ben", "game mode")

    # The last eye of a portal.
    ring = [
        "fill ~-1 ~ ~ ~1 ~ ~ end_portal_frame[facing=south,eye=true]",
        "fill ~-1 ~ ~4 ~1 ~ ~4 end_portal_frame[facing=north,eye=true]",
        "fill ~-2 ~ ~1 ~-2 ~ ~3 end_portal_frame[facing=east,eye=true]",
        "fill ~2 ~ ~1 ~2 ~ ~3 end_portal_frame[facing=west,eye=true]",
        "setblock ~ ~ ~ end_portal_frame[facing=south,eye=false]",
    ]
    frame = "~ ~ ~ end_portal_frame[eye=false]"
    prepare(ben, ring, "ender_eye")
    told = ben.told(click)
    check(passes(f"if block {frame}") and passes("unless block ~ ~ ~2 end_portal") and len(told) == 1, f"no portal opens: {told}")
    server.ask("item replace entity Anna hotbar.0 with ender_eye", "Replaced")
    told = anna.told(click)
    check(passes("if block ~ ~ ~2 end_portal") and not told, f"Anna opens it: {told}")

    # A block that can be used is no way around for what the hand holds.
    ben.do("sneak on")
    table = ["setblock ~ ~ ~ crafting_table"]
    refused("place a stone on a table while sneaking", table, "stone", click, "~ ~1 ~ air", "place blocks")
    refused("empty a bucket on it", table, "water_bucket", "use main", "~ ~1 ~ air", "place blocks")
    ben.do("sneak off")

    # The water goes into the slab or beside the block, on either side of the border at x 200.
    server.say(f"{around} run {clean}")

    def pours(name, stands, yaw, before, item, place, may, what="place blocks"):
        server.say(f"fill 198 {y} 203 201 {y} 203 air")
        server.say(f"setblock {before}")
        ben.go(stands, y, 203.5)
        ben.do(f"look {yaw} 43")
        server.ask(f"item replace entity Ben hotbar.0 with {item}", "Replaced")
        told = ben.told("use main")
        is_so = "passed" in server.ask(f"execute if block {place}", r"Test (passed|failed)")
        wanted = [] if may else [f"SoulGuard » You are not allowed to {what} here."]
        check(is_so and told == wanted, f"{name}: {told}")

    east, west = -90, 90
    dry, wet = "oak_slab[waterlogged=false]", "oak_slab[waterlogged=true]"
    inner, outer = f"200 {y} 203", f"199 {y} 203"
    pours("no water into a slab inside", 198.5, east, f"{inner} {dry}", "water_bucket", f"{inner} {dry}", False)
    pours("no fish either", 198.5, east, f"{inner} {dry}", "cod_bucket", f"{inner} {dry}", False)
    pours("no water out of it", 198.5, east, f"{inner} {wet}", "bucket", f"{inner} {wet}", False, "break blocks")
    pours("water into a slab outside", 200.8, west, f"{outer} {dry}", "water_bucket", f"{outer} {wet}", True)
    pours("no water beside a block outside", 201.5, west, f"{outer} stone", "water_bucket", f"{inner} air", False)
    server.say(f"fill 198 {y} 203 201 {y} 203 air")

    # Who burns puts it out neither with the water nor with the snow of others.
    server.say(f"setblock 231 {y - 1} 203 netherrack")
    server.say(f"setblock 231 {y} 203 fire")
    server.say("effect give @a fire_resistance 60")

    def burns(player, kind, after, what):
        server.say(f"setblock {x} {y} {z + 2} {kind}")
        server.ask(f"gamemode survival {player.name}", "game mode")
        player.go(231.5, y, 203.5)
        # It takes a second until somebody burns.
        while "data: -" in server.ask(f"data get entity {player.name} Fire", "entity data"):
            time.sleep(0.05)
        player.go(x + 0.5, y + 0.3, z + 2.5)
        player.do("look 0 0")
        time.sleep(0.3)
        check(passes(f"if block ~ ~ ~ {after}"), what)
        player.go(x + 0.5, y, z + 0.5)
        server.ask(f"gamemode creative {player.name}", "game mode")

    full = "water_cauldron[level=3]"
    burns(ben, full, full, "Ben does not use up the water of a cauldron")
    burns(anna, full, "water_cauldron[level=2]", "Anna puts herself out in her own cauldron")
    burns(ben, "powder_snow", "powder_snow", "Ben does not melt powder snow")
    burns(anna, "powder_snow", "air", "Anna does")
    server.say(f"setblock 231 {y} 203 air")
    server.say(f"{around} run {clean}")
    server.say(f"{around} run setblock ~ ~-1 ~ grass_block")


def test_whitelist(server, ben, check):
    """What everybody may use, also as a stranger."""
    ben.go(205.5, -60, 203.5)
    server.say("setblock 205 -60 205 lever[face=floor]")
    server.ask("item replace entity Ben hotbar.0 with air", "Replaced")
    told = ben.told("click main 0 0 2")
    is_on = "passed" in server.ask("execute if block 205 -60 205 lever[powered=true]", r"Test (passed|failed)")
    check(is_on and not told, f"Ben may use a lever, which is on the list: {told}")
    told = ben.told("break 0 0 2")
    check(len(told) == 1, "but not break it")
    server.say("setblock 205 -60 205 air")


def test_wand(server, ben, check):
    """An operator asks a chest in Anna's region, and later as somebody else."""
    ben.go(205.5, -60, 203.5)
    server.say("setblock 205 -60 205 chest")
    server.ask("item replace entity Ben hotbar.0 with leather", "Replaced")
    start = len(ben.heard)
    told = ben.told("click main 0 0 2")
    is_right = told[:2] == ["SoulGuard » Regions at this block: home", "  You cannot build here."] and len(told) == 3
    check(is_right and "screen" not in ben.heard[start:], f"the wand tells: {told}")
    server.ask("deop Ben", "operator")
    told = ben.told("click main 0 0 2")
    check(len(told) == 1 and told[0].startswith("SoulGuard »"), "nobody else has the wand")
    server.say("setblock 205 -60 205 air")


def try_teleports(server, ben, ask, check):
    """Where `/rg teleport` leads an operator: within a world and to another one."""

    def goes(line, place, said, world="overworld"):
        start = len(ben.heard)
        ben.do(line)
        ben.wait_for(f"chat {said}", start)
        told = [text[5:] for text in ben.heard[start:] if text.startswith("chat ")]
        x, y, z = place
        near = f"execute in minecraft:{world} positioned {x} {y} {z} if entity @a[name=Ben,distance=..1]"
        answer = server.ask(near, r"Test (passed|failed)")
        check("passed" in answer and said in told, f"{line} leads to {place}: {told}")

    ask("rg flag -w world home teleport 205.5,-60,205.5,90,0", r"teleport of home is now")
    ask("rg flag -w world home spawn 201.5,-60,201.5", r"spawn of home is now")
    goes("/rg tp home", (205.5, -60, 205.5), "SoulGuard » You are at home now.")
    ask("rg flag -w world home teleport-message Hi %name%", r"teleport-message of home is now")
    goes("/rg teleport home -s", (201.5, -60, 201.5), "Hi Ben")
    ask("rg define -w world_nether -b 40,40,40,60,99,60 away", r"away is a region now")
    ask("rg flag -w world_nether away teleport 50.5,90,50.5", r"teleport of away is now")
    goes("/rg tp -w world_nether away", (50.5, 90, 50.5), "SoulGuard » You are at away now.", "the_nether")
    told = ben.do("/rg tp -w world home -c")
    check("chat SoulGuard » Only spectators can go to the middle of a region." in told, "the middle is for spectators")
    server.ask("gamemode spectator Ben", "game mode")
    goes("/rg tp -w world home -c", (205, 18, 205), "Hi Ben")
    ask("rg remove -w world_nether away", r"away is removed")


def checks_of(build):
    def check(is_right, what):
        if not is_right:
            sys.exit(f"{build}: not so: {what}")
        report("ok ", build, what)

    return check


def in_strict_world(wasm, trial):
    """A server whose world has WORLD_SETTINGS and those of the borders: itself, the folder of the
    worlds, and how to ask and check there."""
    build = "WASM" if wasm else "native"
    server = Server(wasm, trial=trial)
    config = next((server.folder / "plugins").rglob("config.toml"))
    server.stop()
    config.write_text(config.read_text().replace("\nannounce-bypass-status = false\n", "\nannounce-bypass-status = true\n"))
    worlds = config.parent / "worlds"
    for world in ("world", "world_nether"):
        (worlds / world).mkdir(parents=True, exist_ok=True)
        (worlds / world / "regions.yml").write_text(regions(1))
    (worlds / "world/config.toml").write_text(WORLD_SETTINGS + BORDERS)
    server = Server(wasm, again=True, trial=trial)
    return server, worlds, lambda command, pattern: report("ok ", build, server.ask(command, pattern)), checks_of(build)


def test_moving(wasm):
    server, worlds, _, check = in_strict_world(wasm, "-moving")
    test_movement(server, worlds, check, Player)


def test_rights(wasm):
    server, worlds, ask, check = in_strict_world(wasm, "-rights")
    test_players(server, worlds, ask, check)
    server.stop()


def test_fighting(wasm):
    server, worlds, ask, check = in_strict_world(wasm, "-fighting")
    test_fights(server, worlds, ask, check)
    server.stop()


def test_nature(wasm):
    server, worlds, _, check = in_strict_world(wasm, "-nature")
    ben = Player(server, "Ben")
    test_borders(server, worlds / "world/regions.yml", check)
    light(ben, server, check)
    ben.leave()
    server.stop()


def test_build(wasm):
    build = "WASM" if wasm else "native"
    server, check = Server(wasm), checks_of(build)

    def ask(command, pattern):
        report("ok ", build, server.ask(command, pattern))

    def saw(pattern):
        report("ok ", build, server.wait_for(pattern, 10))

    version = rf"Version {re.escape(VERSION)}, {build} build, on Soulshale \S+ for Minecraft \d"
    ask("soulguard version", version)
    config = next((server.folder / "plugins").rglob("config.toml"))
    settings = config.read_text()
    if "\nop-permissions = true\n" not in settings:
        sys.exit(f"config.toml lacks its defaults:\n{settings}")
    server.stop()
    config.write_text(settings.replace("\nannounce-bypass-status = false\n", "\nannounce-bypass-status = true\n"))
    worlds = config.parent / "worlds"
    check(not list(worlds.rglob("regions.yml")), "without regions there are no files of regions")

    # Written by hand before the start: one world is right, one is broken.
    town, nether = worlds / "world/regions.yml", worlds / "world_nether/regions.yml"
    for file, text in ((town, regions(3)), (nether, BROKEN)):
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(text)
    (town.parent / "config.toml").write_text("commands.familiar-names = false\n" + WORLD_SETTINGS + BORDERS)
    server = Server(wasm, again=True)
    saw(r"world is loaded\. Regions: 3\.")
    saw(r"worlds/world/regions\.yml:2: worth: Unknown flag")
    saw(r"worlds/world/config\.toml:1: commands\.familiar-names: ")
    saw(r"worlds/world_nether/regions\.yml:\d+: Cannot be read")
    saw(r"worlds/world_nether/regions\.yml: Everything regions can forbid is refused")

    ask("rg save -w world", r"world is saved\. Regions: 3\.")
    text = town.read_text()
    check("worth: 5" in text and text.startswith("# The regions"), "the file is written in full")
    backups = list((town.parent / "backups").iterdir())
    check([backup.read_text() for backup in backups] == [regions(3)], "the file from before is a backup")
    edited = text.replace("    p2:", "    p3: {type: global}\n    p2:")
    town.write_text(edited)
    ask("rg save -w world", r"Somebody else has changed the file of world")
    check(town.read_text() == edited, "the edit by hand is still there")
    check((town.parent / "regions.conflict.yml").read_text() == text, "the regions are beside it")
    ask("rg load -w world", r"world is loaded\. Regions: 4\.")

    ask("rg save", r"world_nether is closed")
    ask("rg load -w world_nether", r"world_nether stays closed")
    check(nether.read_text() == BROKEN, "the broken file is as it was")
    nether.write_text(regions(1))
    ask("rg load -w world_nether", r"world_nether is loaded\. Regions: 1\.")

    try_import(server, wasm, config, ask, check)

    # Killed while it writes a large file.
    town.write_text(regions(20_000))
    nether.write_text(regions(1))
    ask("rg load -w world", r"world is loaded\. Regions: 20000\.")
    part = town.with_name("regions.yml.part")
    server.process.stdin.write("rg save -w world\n")
    server.process.stdin.flush()
    end = time.monotonic() + 10
    while not part.exists() and time.monotonic() < end:
        pass
    server.process.kill()
    server.process.wait()
    report("ok ", build, "killed", "with a part of the new file" if part.exists() else "after writing")
    server = Server(wasm, again=True)
    saw(r"world is loaded\. Regions: 20000\.")
    # The server knows the names of those who have been there.
    Player(server, "Ben").leave()
    try_regions(ask, check, nether)
    if not wasm:
        try_afar(server, check)
    server.stop()
    migrates = "\nperform-on-next-start = {}\n".format
    settings = config.read_text()
    check(migrates("false") in settings, "names stay names unless an admin wants it")
    config.write_text(settings.replace(migrates("false"), migrates("true")))
    server = Server(wasm, again=True)
    saw(r"Names in regions of world_nether that are UUIDs now: 1\.")
    try_restart(ask)
    check(config.read_text() == settings, "names are replaced only once")
    server.stop()
    report("ok ", build, "stopped")


def test_settings(wasm):
    trial_settings.Trial(wasm, Server, Player, report).run()


def test_blacklist(wasm):
    trial_blacklist.Trial(wasm, Server, Player, report).run()


def test_permits(wasm):
    trial_permits.Trial(wasm, Server, Player, report).run()


def test_extra(wasm):
    trial_extra.Trial(wasm, Server, Player, report).run()


def test_ways(wasm):
    trial_extra.Ways(wasm, Server, Player, report).run()


def test_doors(wasm):
    trial_extra.Doors(wasm, Server, Player, report).run()


def test_lists(wasm):
    trial_extra.Lists(wasm, Server, Player, report).run()


def test_items(wasm):
    trial_extra.Items(wasm, Server, Player, report).run()


def test_dying(wasm):
    trial_dying.Dying(wasm, Server, Player, report).run()


def test_felt(wasm):
    trial_extra.Felt(wasm, Server, Player, report).run()


def test_commands(wasm):
    trial_commands.Trial(wasm, Server, Player, report).run()


def test_chunks(wasm):
    trial_chunks.Trial(wasm, Server, Player, report).run()


def test_halt(wasm):
    trial_halt.Trial(wasm, Server, Player, report).run()


def test_hiding(wasm):
    trial_hiding.Trial(wasm, Server, Player, report).run()


def test_pushing(wasm):
    trial_pushing.Trial(wasm, Server, Player, report).run()


def test_neighbour(wasm):
    trial_neighbour.Trial(wasm, Server, Player, report).run()


def test_worlds(wasm):
    trial_worlds.Trial(wasm, Server, Player, report).run()


def test_identity(wasm):
    trial_identity.Trial(wasm, Server, Player, report).run()


def try_import(server, wasm, config, ask, check):
    """Takes over a folder of the plugin admins come from."""
    old = server.folder / "plugins/WorldGuard"
    settings = "ignition:\n    block-lighter: true\nsummary-on-start: false\n"
    # Nothing else here uses barriers.
    listed = "[barrier]\non-place=deny\non-fly=deny\n"
    files = {"config.yml": settings, "worlds/castle/regions.yml": regions(3), "worlds/castle/blacklist.txt": listed}
    for name, text in files.items():
        (old / name).parent.mkdir(parents=True, exist_ok=True)
        (old / name).write_text(text)
    (config.parent / "worlds/world/regions.yml").write_text("regions: {}\n")
    ask("rg load -f -w world", r"world is loaded\. Regions: 0\.")
    before = config.read_text()
    ask("soulguard import", r"The old world castle has no world with its name here")
    config.write_text(before)
    ask("soulguard import -n -w castle=world", r"Nothing has changed yet")
    check(config.read_text() == before, "-n changes nothing")
    ask("soulguard import -w castle=world", r"world: regions taken over: 3\.")
    server.wait_for(r"world: worth: SoulGuard does not know this flag.*town", 10)
    server.wait_for(r"config\.yml:3: summary-on-start: ", 10)
    server.wait_for(r"world: blacklist taken over, sections: 1\.", 10)
    server.wait_for(r"blacklist\.txt:3: on-fly: ", 10)
    server.wait_for(r"The whole list is in import-report\.txt", 10)
    check(config.read_text() == before.replace("block-lighter = false", "block-lighter = true"), "one setting changed")
    check("worth: 5" in (config.parent / "worlds/world/regions.yml").read_text(), "the regions are in the file")
    ask("rg info -w world p2", r"Parents: .*town")
    ask("soulguard import -w castle=world", r"There are regions already: world")
    ask("soulguard import -f -w castle=world", r"world: regions taken over: 0, here already: 3")
    check({name: (old / name).read_text() for name in files} == files, "the old folder is as it was")
    config.write_text(before)
    (config.parent / "worlds/world/blacklist.txt").unlink()
    shutil.rmtree(old)


def try_regions(ask, check, file):
    """The commands for regions, in a world with one region: town."""
    there = "-w world_nether"
    ask(f"rg define {there} -b 9,9,9,0,0,0 market", r"market is a region now: 10 × 10 × 10 blocks")
    ask(f"rg define {there} market", r"There is a region market already")
    ask(f"rg define {there} -g shape", r"shape is a template now")
    ask(f"rg redefine {there} -b 0,0,0,4,4,4 market", r"market has another place now: 5 × 5 × 5 blocks")
    # The server is in offline mode, so there is a UUID for every name.
    ask(f"rg addowner {there} market Cleo", r"Owners added to market: Cleo")
    ask(f"rg addmember {there} market -n Ben", r"Members added to market: Ben")
    ask(f"rg addmember {there} market g:builders", r"Members added to market: g:builders")
    ask(f"rg removemember {there} market g:builders", r"Members removed from market: g:builders")
    ask(f"rg flag {there} market pvp deny", r"pvp of market is now: deny")
    ask(f"rg flag {there} market -g nonmembers use deny", r"use of market is now: deny, for non_?members")
    ask(f"rg flag {there} market greeting Hello, %name%!", r"greeting of market is now: Hello, %name%!")
    ask(f"rg flag {there} market pvp perhaps", r"This is no value for pvp")
    ask(f"rg setpriority {there} market 7", r"market has the priority 7 now")
    ask(f"rg setparent {there} market town", r"town is the parent of market now")
    ask(f"rg setparent {there} town market", r"market cannot be the parent here")
    ask(f"rg list {there}", r"Regions of world_nether")
    ask(f"rg flags {there} market", r"Flags of market")
    ask(f"rg remove {there} town", r"town has children")
    ask("rg define -w world -b 0,0,0,9,255,9 old", r"old is a region now")
    ask("rg migrateheights -w world", r"reach from border to border again, from -64 to 319: 1\.")
    ask("rg info -w world old", r"from 0, ?-64, ?0 to 9, ?319, ?9")
    ask(f"rg remove {there} shape", r"shape is removed")
    # Saved by itself, a moment after the last change.
    end = time.monotonic() + 15
    while "priority: 7" not in file.read_text() and time.monotonic() < end:
        time.sleep(0.1)
    text = file.read_text()
    check("priority: 7" in text and "shape" not in text, "changes are saved by themselves")


def try_afar(server, check):
    """An RCON client reads the answers of commands, also of those that work beside the tick."""
    wanted = {
        "rg info -w world_nether market": "Place: 5",
        "rg list -w world_nether": "market",
        "rg save -w world_nether": "world_nether is saved",
        "rg load -f -w world_nether": "world_nether is loaded",
        "soulguard reload": "up to date",
        "rg addowner -w world_nether market Cleo": "Cleo",
        "rg define -w world_nether -b 0,0,0,9,9,9 afar": "afar is a region now",
        "rg remove -w world_nether afar": "afar is removed",
        "soulguard report": "The report is in",
        "heal Nobody": "Nobody",
        "stopfire world": "has stopped fire in world",
        "allowfire world": "lets fire spread in world",
        "stoplag confirm": "has stopped all activity",
        "stoplag -c": "lets activity on the server go on",
    }
    for (command, text), (said, seconds) in zip(wanted.items(), server.from_afar(*wanted)):
        check(text in said and seconds < 4, f"over RCON, {command}: {said.strip()!r} after {seconds:.1f} s")


def try_restart(ask):
    """What try_regions made is still there."""
    info = "rg info -w world_nether market"
    ask(info, r"Place: 5 × 5 × 5 blocks.*, from 0, ?0, ?0 to 4, ?4, ?4")
    # In offline mode the server knows no name of a player it has never seen.
    ask(info, r"Owners: bc4b4923-e34d-3367-a0e7-f642f34b0a9d")
    # The server has replaced his name by his UUID and knows him from before.
    ask(info, r"Members: Ben")
    ask(info, r"Flags: .*greeting: Hello, %name%!")
    ask(info, r"Parents: .*town")


class NotAsExpected(SystemExit):
    """A case is in the results as wrong already."""


def try_tricks(builds, names):
    """All cases or those named, without stopping at a failure. The servers of a build that have the
    same settings share them out. The results of a build are in target/server/tricks-<build>.json."""
    build_tester()
    found, kinds = {}, {}
    for wasm in builds:
        for settings in tricks.SETTINGS:
            cases = {f"{topic} {name} {act.__name__}": (name, act)
                     for topic in tricks.TOPICS for name, act in tricks.chosen(topic, names, settings)}
            # In the order of the files, whatever is tried first.
            found |= {(wasm, settings, key): [] for key in cases}
            if cases:
                kinds[f"{'WASM' if wasm else 'native'} {settings}"] = cases

    def one(kind, number, cases):
        build, settings = kind.split()
        trial = trial_of_tricks(build == "WASM", settings, number)
        for key, case in cases:
            trial.results = found[build == "WASM", settings, key]
            trial.run([case])
            if not all(result["right"] for result in trial.results):
                trial.server.process.kill()
                # Its folder is free only then.
                trial.server.process.wait()
                # The next server empties the folder.
                words = re.sub(r"[^a-z0-9]+", "-", f"{kind} {key}".lower())
                shutil.copy(trial.server.folder / "console.log", TARGET / "server" / f"failed-{words[:60]}.log")
                raise NotAsExpected
        trial.server.stop()

    for kind, key, error in share_out(kinds, one, TARGET / "server/took-tricks.json"):
        if not isinstance(error, NotAsExpected):
            build, settings = kind.split()
            result = {"case": key, "what": f"the run itself: {error!r}", "right": False}
            found[build == "WASM", settings, key].append(result)
    wrong = 0
    for wasm in builds:
        build = "wasm" if wasm else "native"
        results = [one for (of, *_), some in found.items() if of == wasm for one in some]
        (TARGET / "server" / f"tricks-{build}.json").write_text(json.dumps(results, indent=1))
        for one in results:
            if not one["right"]:
                wrong += 1
                report("FAILED", build, one["case"], one["what"], one.get("why", ""))
    if len(builds) == 2:
        wrong += differences(found)
    report(sum(map(len, found.values())), "tried,", wrong, "not as expected")
    if wrong:
        sys.exit(1)


def differences(found):
    """How often the two builds decide differently about the same."""
    seen = [{}, {}]
    for (wasm, *_), results in found.items():
        for one in results:
            key = one["case"], one.get("settings"), one["what"]
            seen[wasm][key] = one.get("inside"), one.get("open")
    apart = [key for key in {**seen[False], **seen[True]} if seen[False].get(key) != seen[True].get(key)]
    for key in apart:
        report("FAILED", *key, "native (inside, open):", seen[False].get(key), "WASM:", seen[True].get(key))
    return len(apart)


def trial_of_tricks(wasm, settings, number):
    """A server with these settings and the stages, ready for cases."""
    name = f"-tricks-{settings}-{number}"
    server = Server(wasm, trial=name)
    config = next((server.folder / "plugins").rglob("config.toml"))
    server.stop()
    for world in ("world", "world_nether", "world_the_end"):
        folder = config.parent / "worlds" / world
        folder.mkdir(parents=True, exist_ok=True)
        (folder / "config.toml").write_text(tricks.SETTINGS[settings])
    (config.parent / "worlds/world/regions.yml").write_text(tricks.regions(settings))
    trial_neighbour.install(server.folder / "plugins")
    server = Server(wasm, again=True, trial=name)
    anna, ben = Player(server, "Anna"), Player(server, "Ben")
    trial = tricks.Trial(server, anna, ben, "WASM" if wasm else "native", settings, sys.stdout)
    trial.ready()
    return trial


def measure(wasm, commands):
    server = Server(wasm)
    for command in commands:
        server.reset_peak()
        before = server.memory_mb("VmRSS")
        start = len(server.lines)
        server.process.stdin.write(command + "\n")
        server.process.stdin.flush()
        # `tick query` covers the last 100 ticks, so they shall all be ticks after the command.
        time.sleep(5.5)
        for line in server.lines[start:]:
            print("   ", line)
        ticks = server.ask("tick query", r"[Pp]ercentiles")
        print(f"{command}: {ticks.split(': ', 1)[1]}")
        print(f"{command}: peak memory {server.memory_mb('VmHWM')} MiB, {before} MiB before", flush=True)
    server.stop()


def prepare(*only):
    """The server, once for all that start side by side and before the build takes its time; then
    the packages, or `only` one of them."""
    server_program()
    if not os.environ.get("SKIP_BUILD"):
        subprocess.run([ROOT / "scripts/package.sh", *only], check=True)


def builds_of(rest):
    """Whether each build to try is the one for WASM."""
    return [False] * ("--wasm" not in rest) + [True] * ("--native" not in rest and not WASM_WAITS)


def main():
    match sys.argv[1:]:
        case ["tricks", *rest]:
            builds = builds_of(rest)
            names = [a for a in rest if not a.startswith("--")]
            prepare()
            try_tricks(builds, names)
            return
        case ["costs", *rest]:
            builds = builds_of(rest)
            prepare()
            build_tester()
            costs.measure(builds, [a for a in rest if not a.startswith("--")], Server)
            return
        case ["test", *rest]:
            prepare(*rest)
            test(builds_of(rest))
            return
        case ["crash"]:
            mode, wasm = "crash", True
        case ["run" | "measure" as mode, *rest]:
            wasm = "--wasm" in rest
            commands = [a for a in rest if a != "--wasm"]
        case _:
            sys.exit(__doc__)
    prepare("--wasm" if wasm else "--native")
    if mode == "run":
        Server(wasm, console=True).process.wait()
    elif mode == "crash":
        build_tester()
        trial_crash.Trial(Server, Player, report).run()
    else:
        measure(wasm, commands)


if __name__ == "__main__":
    main()
