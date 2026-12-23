#!/usr/bin/env python3
"""A real Soulshale server with this plugin, in a new world below target/server.

usage: server.py run [--wasm]                     starts it with its console; `stop` ends it
       server.py test                             tries both builds: commands, settings, files, and
                                                  what players may do
       server.py measure [--wasm] <command>...    tick time and peak memory after each command

Builds the packages first; SKIP_BUILD=1 uses those in dist/. By starting the server you accept
Minecraft's EULA (https://aka.ms/MinecraftEULA). `measure` needs Linux.
"""

import hashlib
import os
import pathlib
import platform
import re
import shutil
import socket
import subprocess
import sys
import threading
import time
import urllib.request
import uuid

from project import ID, ROOT, TARGET, VERSION

RELEASE = "0.1.0-beta.38"
GAME = "26.4.1"
BUILDS = {
    ("Linux", "x86_64"): ("linux-x86_64-gnu", "78e7d2655be1fef3c818e6fc2bd46ef2bbe79017ffcf3e46d3c57d852f47c794"),
    ("Linux", "aarch64"): ("linux-aarch64-gnu", "c17682c8733aabc289bcf90e5707ea86117adbb1605c4ee612c14fe5589a940d"),
    ("Darwin", "arm64"): ("macos-aarch64", "219840ec99b83aadb9e14a4ed849e4f6aa0d8fb475e22e148f2ab4fb5704f4af"),
    ("Darwin", "x86_64"): ("macos-x86_64", "b15ce6844fac11d5383725cf748d1a32e534264d622d293aeea3788ffdf4a812"),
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
# How long a player waits for what must not come.
PATIENCE_SECONDS = 0.6


def server_program():
    """The pinned release, downloaded once and checked."""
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

    def __init__(self, wasm, console=False, again=False):
        """With `again` everything stays as the server before it left it."""
        kind = "wasm" if wasm else "native"
        self.folder = TARGET / "server" / kind
        if again:
            properties = (self.folder / "server.properties").read_text()
            self.port = int(re.search(r"server-port=(\d+)", properties)[1])
            self.start(console)
            return
        # Minecraft's data stays unpacked for the next start, everything else is new.
        for entry in self.folder.glob("*"):
            if entry.name != "cache":
                shutil.rmtree(entry) if entry.is_dir() else entry.unlink()
        plugins = self.folder / "plugins" / "wasm" if wasm else self.folder / "plugins"
        plugins.mkdir(parents=True)
        shutil.copy(ROOT / "dist" / f"{ID}.{'wasm' if wasm else 'soul'}", plugins)
        with socket.socket() as free:
            free.bind(("127.0.0.1", 0))
            self.port = 25565 if console else free.getsockname()[1]
        (self.folder / "eula.txt").write_text("eula=true\n")
        (self.folder / "server.properties").write_text(f"server-port={self.port}\n{SETTINGS}")
        self.start(console)

    def start(self, console):
        self.lines = []
        self.news = threading.Condition()
        self.process = subprocess.Popen(
            [server_program()],
            cwd=self.folder,
            stdin=None if console else subprocess.PIPE,
            stdout=None if console else subprocess.PIPE,
            stderr=None if console else subprocess.STDOUT,
            text=True,
            errors="replace",
            # The plugin says which handlers wake and rest.
            env={"SOULSHALE_LOG": "info" if console else "debug", **os.environ},
        )
        if not console:
            threading.Thread(target=self.read, daemon=True).start()
            self.wait_for(r"Done \(", START_SECONDS)

    def read(self):
        with open(self.folder / "console.log", "w") as log:
            for line in self.process.stdout:
                line = re.sub(r"\x1b\[[0-9;]*m", "", line.rstrip())
                print(line, file=log, flush=True)
                with self.news:
                    self.lines.append(line)
                    self.news.notify_all()

    def wait_for(self, pattern, seconds, start=0):
        """The first line from `start` on that matches."""

        def find():
            return next((l for l in self.lines[start:] if re.search(pattern, l)), None)

        with self.news:
            if self.news.wait_for(find, seconds):
                return find()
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

    def __init__(self, server, name):
        self.server = server
        self.name = name
        self.heard = []
        self.process = subprocess.Popen(
            [TARGET / "tester/debug/player", str(server.port), name],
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
                if line.startswith(kind + " "):
                    return line[len(kind) + 1 :]
            time.sleep(0.02)
        sys.exit(f"{self.name} got no {kind!r} within {seconds} s; last: {self.heard[-10:]}")

    def do(self, line):
        """Does it and answers what the server sent since."""
        start = len(self.heard)
        self.process.stdin.write(line + "\n")
        self.process.stdin.flush()
        time.sleep(PATIENCE_SECONDS)
        return self.heard[start:]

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


def test():
    build_tester()
    # Side by side: most of the time is the start of the servers.
    failed = []

    def one(wasm):
        try:
            test_build(wasm)
        except (SystemExit, Exception) as end:
            failed.append(end)
            report("FAILED", "WASM:" if wasm else "native:", end)

    threads = [threading.Thread(target=one, args=(wasm,)) for wasm in (False, True)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    if failed:
        sys.exit(1)


BROKEN = """regions:
  gate: {type: cuboid, min: {x: 0, y: 0, z: 0}
"""


def regions(count):
    """Regions as somebody writes them by hand, the first ones with what SoulGuard does not know."""
    first = """regions:
  town: {type: cuboid, min: {x: 0, y: 0, z: 0}, max: {x: 99, y: 99, z: 99}, flags: {fly: allow}}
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


def test_players(server, worlds, ask, check):
    """What strangers and members may, with breaking and placing blocks."""
    ours = "Protected! You are not allowed to {} here."
    # Without regions nothing is asked.
    for world in ("world", "world_nether"):
        (worlds / world / "regions.yml").write_text("regions: {}\n")
        server.ask(f"rg load -f -w {world}", rf"{world} is loaded\. Regions: 0\.")
    server.wait_for(r"handlers that rest: \[Break, Place\]", 10)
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
    server.wait_for(r"handlers that wake: \[Break, Place\]", 10, start)
    tries(anna, 201, True)
    tries(ben, 203, False, ours)
    tries(anna, 211, True)
    tries(ben, 213, False, "No, Ben: {}!")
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

    server.ask("op Ben", "operator")
    tries(ben, 205, True)
    ben.do("/rg bypass")
    tries(ben, 207, False, ours)
    ben.do("/rg bypass on")
    tries(ben, 207, True)
    ben.do("/rg bypass off")
    ben.leave()
    ben = Player(server, "Ben")
    said = ben.wait_for("chat Regions")
    check(said.startswith("do not hold you up"), "Ben is told on joining that the bypass is on again")
    try_teleports(server, ben, ask, check)
    ask("rg save -w world", r"world is saved")
    start = len(server.lines)
    (worlds / "world/regions.yml").write_text("regions: {}\n")
    server.ask("rg load -w world", r"world is loaded\. Regions: 0\.")
    server.wait_for(r"handlers that rest: \[Break, Place\]", 10, start)
    check(not any("does not know these blocks" in line for line in server.lines), "all blocks are known")
    anna.leave()
    ben.leave()


def try_teleports(server, ben, ask, check):
    """Where `/rg teleport` leads an operator: within a world and to another one."""

    def goes(line, place, said, world="overworld"):
        start = len(ben.heard)
        ben.do(line)
        ben.wait_for("chat", start)
        told = [text[5:] for text in ben.heard[start:] if text.startswith("chat ")]
        x, y, z = place
        near = f"execute in minecraft:{world} positioned {x} {y} {z} if entity @a[name=Ben,distance=..1]"
        answer = server.ask(near, r"Test (passed|failed)")
        check("passed" in answer and said in told, f"{line} leads to {place}: {told}")

    ask("rg flag -w world home teleport 205.5,-60,205.5,90,0", r"teleport of home is now")
    ask("rg flag -w world home spawn 201.5,-60,201.5", r"spawn of home is now")
    goes("/rg tp home", (205.5, -60, 205.5), "You are at home now.")
    ask("rg flag -w world home teleport-message Hi %name%", r"teleport-message of home is now")
    goes("/rg teleport home -s", (201.5, -60, 201.5), "Hi Ben")
    ask("rg define -w world_nether -b 40,40,40,60,99,60 away", r"away is a region now")
    ask("rg flag -w world_nether away teleport 50.5,90,50.5", r"teleport of away is now")
    goes("/rg tp -w world_nether away", (50.5, 90, 50.5), "You are at away now.", "the_nether")
    told = ben.do("/rg tp -w world home -c")
    check("chat Only spectators can go to the middle of a region." in told, "the middle is for spectators")
    server.ask("gamemode spectator Ben", "game mode")
    goes("/rg tp -w world home -c", (205, 18, 205), "Hi Ben")
    ask("rg remove -w world_nether away", r"away is removed")


def test_build(wasm):
    build = "WASM" if wasm else "native"
    server = Server(wasm)

    def ask(command, pattern):
        report("ok ", build, server.ask(command, pattern))

    def saw(pattern):
        report("ok ", build, server.wait_for(pattern, 10))

    def check(is_right, what):
        if not is_right:
            sys.exit(f"{build}: not so: {what}")
        report("ok ", build, what)

    version = rf"SoulGuard {re.escape(VERSION)} \({build}\) on Soulshale {re.escape(RELEASE)} for Minecraft {GAME}"
    ask("soulguard version", version)
    ask("wg version", version)
    config = next((server.folder / "plugins").rglob("config.toml"))
    settings = config.read_text()
    if "\nfamiliar-names = true\n" not in settings:
        sys.exit(f"config.toml lacks its defaults:\n{settings}")
    server.stop()
    config.write_text(settings.replace("\nannounce-bypass-status = false\n", "\nannounce-bypass-status = true\n"))
    worlds = config.parent / "worlds"
    check(not worlds.exists(), "without regions there are no files")

    # Written by hand before the start: one world is right, one is broken.
    town, nether = worlds / "world/regions.yml", worlds / "world_nether/regions.yml"
    for file, text in ((town, regions(3)), (nether, BROKEN)):
        file.parent.mkdir(parents=True)
        file.write_text(text)
    (town.parent / "config.toml").write_text("commands.familiar-names = false\n")
    server = Server(wasm, again=True)
    saw(r"world is loaded\. Regions: 3\.")
    saw(r"worlds/world/regions\.yml:2: fly: Unknown flag")
    saw(r"worlds/world/config\.toml:1: commands\.familiar-names: ")
    saw(r"worlds/world_nether/regions\.yml:\d+: Cannot be read")
    saw(r"worlds/world_nether/regions\.yml: Until this is repaired")

    ask("rg save -w world", r"world is saved\. Regions: 3\.")
    text = town.read_text()
    check("fly: allow" in text and text.startswith("# The regions"), "the file is written in full")
    backups = list((town.parent / "backups").iterdir())
    check([backup.read_text() for backup in backups] == [regions(3)], "the file from before is a backup")
    edited = text.replace("    p2:", "    p3: {type: global}\n    p2:")
    town.write_text(edited)
    ask("rg save -w world", r"world: the file was changed by somebody else")
    check(town.read_text() == edited, "the edit by hand is still there")
    check((town.parent / "regions.conflict.yml").read_text() == text, "the regions are beside it")
    ask("rg load -w world", r"world is loaded\. Regions: 4\.")

    ask("rg save", r"world_nether is closed")
    ask("rg load -w world_nether", r"world_nether stays closed")
    check(nether.read_text() == BROKEN, "the broken file is as it was")
    nether.write_text(regions(1))
    ask("rg load -w world_nether", r"world_nether is loaded\. Regions: 1\.")

    test_players(server, worlds, ask, check)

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
    try_regions(ask, check, nether)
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


def main():
    match sys.argv[1:]:
        case ["run" | "test" | "measure" as mode, *rest]:
            wasm = "--wasm" in rest
            commands = [a for a in rest if a != "--wasm"]
        case _:
            sys.exit(__doc__)
    if not os.environ.get("SKIP_BUILD"):
        only = [] if mode == "test" else ["--wasm" if wasm else "--native"]
        subprocess.run([ROOT / "scripts/package.sh", *only], check=True)
    if mode == "run":
        Server(wasm, console=True).process.wait()
    elif mode == "test":
        test()
    else:
        measure(wasm, commands)


if __name__ == "__main__":
    main()
