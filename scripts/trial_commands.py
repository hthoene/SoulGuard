"""What the commands for players and admins do. Part of `server.py test`, on a server of its own."""

import re
import time

Y, X, Z = -60, 4.5, 2.5
HOME = """regions:
  home: {type: cuboid, min: {x: 0, y: -64, z: 0}, max: {x: 9, y: 99, z: 9}, priority: 3, flags: {pvp: deny}}
"""


class Trial:
    def __init__(self, wasm, server, player, report):
        self.build, self.wasm = "WASM" if wasm else "native", wasm
        self.new_server, self.new_player, self.report = server, player, report
        self.failed = []

    def check(self, is_right, what):
        """Goes on after a mistake, so that all of them are seen."""
        self.report("ok " if is_right else "NOT", self.build, what)
        if not is_right:
            self.failed.append(what)

    def run(self):
        self.server = self.new_server(self.wasm, trial="-commands")
        self.config = next((self.server.folder / "plugins").rglob("config.toml"))
        self.server.ask("forceload add 0 0 15 15", "force loaded")
        while "failed" in self.server.ask("execute if loaded 9 0 9", r"Test (passed|failed)"):
            time.sleep(0.1)
        self.anna, self.kim, self.other = (self.new_player(self.server, name) for name in ("Anna", "KimA", "KimB"))
        self.server.ask("op Anna", "operator")
        for number, player in enumerate((self.anna, self.kim, self.other)):
            self.server.ask(f"gamemode survival {player.name}", "game mode")
            player.go(X, Y, Z + 3 * number)
        self.reload()
        self.why()
        self.gods()
        self.healing()
        self.stack()
        self.compass()
        self.fire()
        self.about_the_server()
        self.slaying()
        self.server.stop()
        if self.failed:
            raise SystemExit(f"{len(self.failed)} of the commands: {self.failed}")

    def types(self, player, line, *patterns):
        """The player types it and reads these lines, one after the other. Answers can come later."""
        start = len(player.heard)
        player.do(line)
        self.reads(player, line, start, *patterns)

    def reads(self, player, what, start, *patterns):
        until = time.monotonic() + 5
        while True:
            told = [text[5:] for text in player.heard[start:] if text.startswith("chat ")]
            told = [text for text in told if "chat.type.admin" not in text]
            # An answer begins with the plugin's name, and its other lines are indented.
            is_ours = all(text.startswith(("SoulGuard » ", "  ", "death.")) for text in told)
            told = [text.removeprefix("SoulGuard » ").strip() for text in told]
            is_right = is_ours and len(told) == len(patterns) and all(map(re.fullmatch, patterns, told))
            if is_right or time.monotonic() > until:
                return self.check(is_right, f"{player.name}: {what}: {told}")
            time.sleep(0.05)

    def says(self, command, pattern):
        self.report("ok ", self.build, self.server.ask(command, pattern))

    def number(self, name, what):
        answer = self.server.ask(f"data get entity {name} {what}", "entity data:|Found no")
        found = re.search(r"data: (-?[\d.]+)", answer)
        return float(found[1]) if found else None

    def hurt(self, name, kind="generic"):
        """How much a hit of three hearts takes."""
        self.server.say(f"effect give {name} instant_health 1 10")
        # Nobody is hurt twice within ten ticks, and ticks can be slow.
        time.sleep(1.5)
        before = self.number(name, "Health")
        self.server.ask(f"damage {name} 6 minecraft:{kind}", "damage|invulnerable")
        return before - self.number(name, "Health")

    def reload(self):
        """Settings and regions come in while the server runs, and wrong ones do not."""
        world = self.config.parent / "worlds/world"
        world.mkdir(parents=True, exist_ok=True)
        (world / "regions.yml").write_text(HOME)
        self.says("soulguard reload", r"world is loaded\. Regions: 1\.")
        self.check(self.hurt("KimA", "lava") > 0, "lava hurts")
        settings = self.config.read_text()
        own = world / "config.toml"
        own.write_text("player-damage.disable-lava-damage = true\nregions.wand = 5\n")
        start = len(self.server.lines)
        self.says("soulguard reload", r"worlds/world/config\.toml:2: regions\.wand: ")
        self.check(self.hurt("KimA", "lava") > 0, "with a mistake in the file everything stays as it was")
        told = "\n".join(self.server.lines[start:])
        self.check("Regions: 1" in told, "but the regions are read")
        own.write_text("player-damage.disable-lava-damage = true\n")
        self.config.write_text(settings.replace("\nop-permissions = true\n", "\nop-permissions = false\n"))
        self.says("soulguard reload", r"These count after the next start of the server: op-permissions")
        self.check(self.hurt("KimA", "lava") == 0, "lava does not hurt any more")
        own.write_text("regions.enable = false\n")
        self.config.write_text(settings)
        self.server.ask("soulguard reload", "are up to date")
        self.says("rg list -w world", r"world.*(off|no regions)")
        own.unlink()
        self.says("soulguard reload", r"world is loaded\. Regions: 1\.")
        self.says("rg info -w world home", r"Priority: 3|priority 3")

    @staticmethod
    def look(player, line):
        """Looks there and waits until the server knows, for a command can overtake it."""
        player.do(line)
        time.sleep(0.5)

    def why(self):
        """What is asked and decided for the block and the player in the crosshairs."""
        self.look(self.anna, "look 0 90")
        title = r"minecraft:grass_block at 4, -61, 2 in world, for {}"
        place = r"home with priority 3"
        no = rf"no\. Not a member of {place}\."
        self.types(
            self.anna, "/soulguard why kima", title.format("KimA"),
            f"Break: {no}", f"Place a block there: {no}", r"Use: nothing SoulGuard is asked about\.",
        )
        excepted = r"\s*It happens all the same: .*Anna.*"
        self.types(self.anna, "/soulguard debug testbreak", title.format("Anna"), f"Break: {no}", excepted)
        self.look(self.anna, "look 0 0")
        flag = rf"no\. pvp is deny in {place}\."
        victim = r"minecraft:player at 4, -60, 5 in world, for {}"
        self.types(self.anna, "/soulguard why hurt", victim.format("Anna"), f"Hurt: {flag}")
        self.look(self.anna, "look 0 -90")
        self.types(self.anna, "/soulguard why", r"Nothing is in the crosshairs within 20 blocks\.")
        self.look(self.kim, "look 0 90")
        self.types(
            self.anna, "/soulguard why KimA place -t", r"minecraft:grass_block at 4, -61, 5 in world, for KimA",
            f"Place a block there: {no}",
        )
        self.says("soulguard why KimA", "Only players have crosshairs")

    def gods(self):
        start = len(self.kim.heard)
        self.types(self.anna, "/god kim", r"Nothing can hurt them any more: KimA, KimB\.")
        self.reads(self.kim, "is told", start, r"Anna has made you invincible\.")
        self.check(self.hurt("KimA") == self.hurt("KimB") == 0, "nothing hurts them")
        start = len(self.other.heard)
        self.types(self.anna, "/soulguard ungod @KimB -s", r"They can be hurt again: KimB\.")
        self.reads(self.other, "is told nothing", start)
        self.check(self.hurt("KimB") > 0 and self.hurt("KimA") == 0, "one of them can be hurt again")
        self.types(self.anna, "/god @kim", r"Nobody here has exactly this name\.", ".*", "Usage: .*")
        self.says("god", r"Name a player\.")
        self.kim.leave()
        self.server.wait_for("KimA lost connection", 10)
        self.kim = self.new_player(self.server, "KimA")
        self.kim.go(X, Y, Z + 3)
        self.check(self.hurt("KimA") > 0, "god mode ends when somebody leaves")
        self.types(self.kim, "/god", ".*")
        self.check(self.hurt("KimA") > 0, "not everybody may do that")

    def healing(self):
        self.server.say("effect give KimB hunger 60 255")
        until = time.monotonic() + 20
        while self.number("KimB", "foodLevel") > 17 and time.monotonic() < until:
            time.sleep(0.1)
        self.server.ask("effect clear KimB", "Removed")
        self.hurt("KimB")
        start = len(self.other.heard)
        self.says("heal KimB", r"Healed and fed: KimB\.")
        full = [self.number("KimB", what) for what in ("Health", "foodLevel", "foodSaturationLevel")]
        self.check(full == [20, 20, 20], f"health, food and saturation are full: {full}")
        self.reads(self.other, "is told", start, r"The console has healed and fed you\.")

    def stack(self):
        self.server.ask("clear Anna", "Removed|No items")
        for slot, item in {
            "hotbar.0": "dirt 5",
            "hotbar.1": "dirt[custom_name='Mine'] 5",
            "hotbar.2": "ender_pearl 10",
            "inventory.3": "dirt 62",
            "inventory.4": "ender_pearl 10",
            "inventory.5": "dirt[custom_name='Mine'] 5",
            "armor.head": "dirt 5",
        }.items():
            self.server.ask(f"item replace entity Anna {slot} with {item}", "Replaced")
        self.types(self.anna, "/;", r"Equal items lie together now\.")

        def has(slot):
            answer = self.server.ask(f"data get entity Anna Inventory[{{Slot:{slot}b}}].count", "data:|Found no")
            return int(re.search(r"(\d+)$", answer)[1]) if "data:" in answer else 0

        found = [has(slot) for slot in (0, 1, 2, 12, 13, 14)]
        self.check(found == [64, 10, 16, 3, 4, 0], f"equal items lie together: {found}")
        head = self.server.ask("execute if items entity Anna armor.head dirt[count=5]", r"Test (passed|failed)")
        self.check("passed" in head, "what is worn stays")
        self.types(self.anna, "/stack", r"There is nothing to put together\.")

    def compass(self):
        """Where the game shows it: each target is a packet to this player alone."""
        def points(player, line, answer, *places):
            start, others = len(player.heard), len(self.kim.heard)
            self.types(player, line, answer)
            found = [text[8:] for text in player.heard[start:] if text.startswith("compass ")]
            self.check(found == list(places), f"{player.name}: {line} points to {found}")
            if player is not self.kim:
                told = [text for text in self.kim.heard[others:] if text.startswith("compass ")]
                self.check(not told, "and nobody else's compass moves")

        self.server.ask("setworldspawn 3 -60 7", "spawn point")
        self.other.go(200.5, Y, -300.5)
        # The server tells where somebody is as of the last tick.
        time.sleep(0.5)
        spawn = "minecraft:overworld 3 -60 7"
        # The server keeps its own command from a WASM plugin.
        locate = "soulguard:locate" if self.wasm else "locate"
        there = r"Your compass points to where KimB is now\."
        points(self.anna, f"/{locate} kimb", there, "minecraft:overworld 200 -60 -301")
        points(self.anna, f"/{locate}", r"Your compass points to the spawn\.", spawn)
        self.types(self.anna, f"/{locate} kim", r"Several players fit\..*", ".*", "Usage: .*")
        points(self.anna, "/soulguard locate @KIMB", there, "minecraft:overworld 200 -60 -301")
        start = len(self.anna.heard)
        self.other.go(X, Y, Z + 6)
        self.check(not any(text.startswith("compass ") for text in self.anna.heard[start:]), "it does not follow KimB")
        self.server.ask(f"execute in the_nether run tp Anna {X} 100 {Z}", "Teleported")
        self.anna.wait_for("compass", start)
        self.check(self.anna.wait_for("compass", start) == spawn, "in another world it points to the spawn again")
        self.types(self.anna, f"/{locate}", r"Your compass points to the spawn\.")
        last = [text for text in self.anna.heard if text.startswith("compass ")][-1]
        self.check(last.startswith("compass minecraft:the_nether "), f"in the Nether /locate means the spawn there: {last}")
        self.anna.go(X, Y, Z)
        self.server.ask(f"execute in overworld run tp Anna {X} {Y} {Z}", "Teleported")
        start = len(self.kim.heard)
        self.kim.do(f"/{locate} Anna")
        self.kim.wait_for("chat command.unknown.command", start)
        self.says(f"{locate} Anna", "Only players|player")

    def fire(self):
        def burn(seconds):
            """Whether wool burns down within this time; the ticks are five times as fast."""
            self.server.say("fill 11 -60 1 15 -60 5 white_wool")
            self.server.say("fill 11 -59 1 15 -59 5 fire")
            until = time.monotonic() + seconds
            while time.monotonic() < until:
                count = self.server.ask("execute if blocks 11 -60 1 15 -60 5 11 -50 1 all", r"Test (passed|failed)")
                if "failed" in count:
                    return True
            return False

        self.server.say("fill 11 -50 1 15 -50 5 white_wool")
        self.server.ask("tick rate 100", "tick rate")
        start = len(self.kim.heard)
        self.types(self.anna, "/stopfire", r"Anna has stopped fire in world\. .*")
        self.reads(self.kim, "everybody is told", start, r"Anna has stopped fire in world\. .*")
        self.check(not burn(3), "nothing burns down")
        self.says("stopfire world", r"Fire is stopped in world already\.")
        self.says("allowfire world", r"The console lets fire spread in world again\.")
        self.check(burn(20), "wool burns again")
        self.server.ask("tick rate 20", "tick rate")
        self.server.say("fill 11 -60 1 15 -50 5 air")

    def about_the_server(self):
        self.types(self.anna, "/soulguard flushstates kima", r"Everything around these players .*: KimA\.")
        self.says("soulguard running", r"Nothing works in the background\.")
        told = self.server.ask("soulguard report", r"The report is in ")
        file = self.config.parent / re.search(r"The report is in (\S+)", told)[1]
        text = file.read_text()
        self.check(f'build = "{self.build}"' in text and "pvp = 1" in text, "the report tells of the server")
        private = [word for word in ("Anna", "Kim", "home", "127.0.0.1", str(self.server.folder)) if word in text]
        self.check(not private, f"but nothing private: {private}")

    def slaying(self):
        self.types(self.anna, "/god kima -s", r"Nothing can hurt them any more: KimA\.")
        start = len(self.kim.heard)
        self.types(self.anna, "/slay kima", r"death\.attack\..*", r"Killed: KimA\.")
        until = time.monotonic() + 5
        while time.monotonic() < until and not any("has killed you." in text for text in self.kim.heard[start:]):
            time.sleep(0.05)
        self.check(any(text == "chat SoulGuard » Anna has killed you." for text in self.kim.heard[start:]), "KimA is told")
        self.check(self.number("KimA", "Health") in (0, None), "KimA is dead, although invincible")
        self.types(self.anna, "/slay kima", r"Nobody was reached\. They have died or left\.")
