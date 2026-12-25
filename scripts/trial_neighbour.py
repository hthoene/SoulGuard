"""What other plugins get from SoulGuard: answers, placeholders and events. Part of `server.py test`.

The other plugin is scripts/tester/src/lib.rs. With SOULEDIT=<folder with souledit.soul or
souledit.wasm>, a player also edits a foreign region with SoulEdit. The native one
serves for the WASM build too if there is no other.
"""

import os
import pathlib
import shutil
import time

from fights import offline
from project import ID, ROOT, TARGET

BOX = "type: cuboid, min: {{x: {}, y: -64, z: 0}}, max: {{x: {}, y: 99, z: 9}}"
REGIONS = f"""regions:
  home: {{{BOX.format(10, 29)}, priority: 2, owners: {{players: [anna]}}, flags: {{greeting: 'Hi', pvp: deny, entry: allow}}}}
  shut: {{{BOX.format(40, 49)}, members: {{players: [anna]}}, flags: {{entry: deny}}}}
  open: {{{BOX.format(60, 69)}, flags: {{passthrough: allow}}}}
  yard: {{{BOX.format(50, 59)}, flags: {{use: allow, ride: allow, damage-animals: allow}}}}
"""
Y, Z = -60, 3.5
TEST = r"Test (passed|failed)"


def install(plugins):
    """Puts the other plugin beside SoulGuard."""
    (plugins / "neighbour").mkdir()
    shutil.copy(ROOT / "scripts/tester/plugin.toml", plugins / "neighbour")
    shutil.copy(TARGET / "tester/debug/libneighbour.so", plugins / "neighbour")


class Trial:
    def __init__(self, wasm, new_server, new_player, report):
        self.wasm, self.build = wasm, "WASM" if wasm else "native"
        self.new_server, self.new_player, self.report = new_server, new_player, report

    def check(self, is_right, what):
        if not is_right:
            raise SystemExit(f"{self.build}: not so: {what}")
        self.report("ok ", self.build, what)

    def run(self):
        """The first start writes the files, the second one has everything."""
        server = self.new_server(self.wasm, trial="-neighbour")
        server.stop()
        plugins = server.folder / "plugins"
        config = next(plugins.rglob("config.toml"))
        self.config = config
        self.file = config.parent / "worlds/world/regions.yml"
        self.file.parent.mkdir(parents=True, exist_ok=True)
        install(plugins)
        editor = os.environ.get("SOULEDIT")
        if editor:
            package = pathlib.Path(editor) / "souledit.wasm"
            if not (self.wasm and package.exists()):
                package = package.with_suffix(".soul")
            shutil.copy(package, plugins / "wasm" if package.suffix == ".wasm" else plugins)
        self.server = server = self.new_server(self.wasm, again=True, trial="-neighbour")
        self.is_asked(False)
        self.server.ask("gamerule spawn_monsters false", "spawn_monsters|[Gg]amerule")
        server.ask("forceload add 0 0 79 15", "force loaded")
        while "failed" in server.ask("execute if loaded 79 0 15", TEST):
            time.sleep(0.1)
        self.loads(REGIONS, 4)
        self.is_asked(True)
        self.anna, self.ben = self.new_player(server, "Anna"), self.new_player(server, "Ben")
        self.answers()
        self.tries()
        self.placeholders()
        self.changes()
        self.crossings()
        self.fights()
        if editor:
            self.edits()
        self.loads("regions: {}\n", 0)
        self.is_asked(False)
        server.stop()

    def ask(self, line):
        """What the neighbour answers."""
        return self.server.ask(f"neighbour {line}", "neighbour:").split("neighbour:", 1)[1].strip()

    def is_asked(self, is_asked):
        found = self.ask("providers").split()
        self.check(found == [ID] * is_asked, f"who is asked about protection: {found}")

    def loads(self, regions, count):
        start = len(self.server.lines)
        self.file.write_text(regions)
        self.server.ask("rg load -f -w world", rf"world is loaded\. Regions: {count}\.")
        self.hears("region: change=all|world=minecraft:overworld", start)

    def hears(self, what, start):
        """The first event from the line `start` on that begins so."""
        event = "heard soulguard:" + what
        until = time.monotonic() + 5
        while time.monotonic() < until:
            for line in self.server.lines[start:]:
                if event in line:
                    line = line[line.index("heard soulguard:") + len("heard soulguard:") :]
                    self.report("ok ", self.build, "others hear", line)
                    return line
            time.sleep(0.02)
        heard = [line for line in self.server.lines[start:] if "heard " in line]
        raise SystemExit(f"{self.build}: nobody hears {what}, only {heard}")

    def answers(self):
        for who, what, x, may in (
            ("Anna", "break", 12, True),
            ("Ben", "break", 12, False),
            ("Ben", "place", 12, False),
            ("Ben", "interact", 12, False),
            ("nobody", "place", 12, False),
            ("Ben", "break", 5, True),
            ("Ben", "break", 62, True),
            ("Ben", "damage:Anna", 12, False),
            ("Ben", "damage:Anna", 5, True),
            ("Ben", "enter", 42, False),
            ("Anna", "enter", 42, True),
            ("Ben", "enter", 12, True),
            # What is named counts for itself.
            ("Ben", "interact", 52, True),
            ("Ben", "interact@lever", 52, True),
            ("Ben", "interact@chest", 52, False),
            ("Ben", "interact@chest", 5, True),
            ("Anna", "interact@chest", 12, True),
            ("Ben", "interact:horse", 52, True),
            ("Ben", "interact:chest_minecart", 52, False),
            ("Ben", "interact:item_frame", 52, False),
            ("Ben", "damage:cow", 52, True),
            ("Ben", "damage:cow", 12, False),
            ("Ben", "damage:zombie", 12, True),
            ("Ben", "damage:minecart", 52, False),
            ("Ben", "damage:item_frame", 52, False),
            # The other half of a bed lies behind the border.
            ("Ben", "interact@red_bed[part=foot,facing=east]", 9, False),
            ("Ben", "interact@red_bed[part=foot,facing=west]", 9, True),
        ):
            answer = self.ask(f"may {who} {what} {x} -61 3")
            self.check(answer == str(may).lower(), f"{who} may {what} at {x}: {answer}")

    def tries(self):
        """What others do regions see only if they do it as a player or through the server."""
        self.ben.go(9.5, Y, 5.5)
        self.server.ask("fill 8 -60 8 12 -60 8 glass", "filled")

        def left():
            time.sleep(0.4)
            tests = [self.server.ask(f"execute if block {x} -60 8 glass", TEST) for x in range(8, 13)]
            return "".join("g" if "passed" in test else "." for test in tests)

        for line, expected, what in (
            ("break Ben 11 -60 8", "ggggg", "Ben cannot be used to break a block"),
            ("break Ben 9 -60 8", "g.ggg", "except outside"),
            ("explode 9 -60 8", "..ggg", "an explosion outside ends at the border"),
            ("explode 11 -60 8", "..ggg", "one inside breaks nothing"),
            ("destroy 11 -60 8", "..g.g", "but who changes blocks directly asks nobody"),
        ):
            self.ask(line)
            found = left()
            self.check(found == expected, f"{what}: {found}")
        self.server.ask("fill 8 -60 8 12 -60 8 air", "filled")

    def placeholders(self):
        self.ben.go(12.5, Y, Z)
        text = "%soulguard_region%|%soulguard_can_build%|%soulguard_flag_greeting%|%soulguard_owners%|%soulguard_colour%"
        for who, expected in (("Ben", "home|false|Hi|anna|%soulguard_colour%"), ("nobody", "||||%soulguard_colour%")):
            found = self.ask(f"read {who} {text}")
            self.check(found == expected, f"{who} reads {found}")
        self.anna.go(5.5, Y, Z)
        found = self.ask("read Anna %soulguard_region%|%soulguard_can_build%|%soulguard_region_count%")
        self.check(found == "|true|1", f"Anna reads {found}")

    def changes(self):
        start = len(self.server.lines)
        self.server.ask("rg define -w world -b 70,0,0,72,5,5 shed Anna", "shed is a region now")
        self.hears("region: change=made|world=minecraft:overworld|region=shed|shape=cuboid", start)
        self.server.ask("rg flag -w world shed greeting Hello", "is now")
        told = self.hears("region: change=changed|", start)
        self.check("|region=shed|" in told and told.endswith("flag.greeting=Hello"), "a flag is told")
        found = self.ask("read Anna %soulguard_region_count%")
        self.check(found == "2", f"Anna owns one more: {found}")
        self.server.ask("rg remove -w world shed", "shed")
        self.hears("region: change=removed|world=minecraft:overworld|region=shed|", start)

    def walks(self, player, x, dx):
        """Answers from where on the console tells of it, and where the player is then."""
        player.go(x, Y, Z)
        time.sleep(0.3)
        start, heard = len(self.server.lines), len(player.heard)
        player.do(f"walk {0.25 if dx > 0 else -0.25} 0 {round(abs(dx) / 0.25)}")
        player.wait_for("walked", heard)
        player.settle()
        found = self.server.ask(f"data get entity {player.name} Pos", "entity data:")
        return start, float(found.split("[")[-1].split("d")[0])

    def crossings(self):
        start, x = self.walks(self.ben, 8.5, 3)
        told = self.hears("crossed: ", start)
        self.check(x > 11 and "|way=walk|" in told and told.endswith("|left=|entered=home"), f"Ben comes in: {x}")
        crossed = [line for line in self.server.lines[start:] if "soulguard:crossed" in line]
        self.check(len(crossed) == 1, "which is told once")
        start = len(self.server.lines)
        self.ben.go(5.5, Y, Z)
        told = self.hears("crossed: ", start)
        self.check("|way=teleport|" in told and "|left=home|" in told, "and leaves with a teleport")
        start, x = self.walks(self.ben, 38.5, 3)
        self.check(x < 40, f"regions keep Ben out: {x}")
        self.check(not any("soulguard:cross" in line for line in self.server.lines[start:]), "of which nobody hears")
        self.ask("cancel soulguard:cross")
        start, x = self.walks(self.ben, 8.5, 3)
        self.hears("cross: ", start)
        self.check(x < 10, f"another plugin keeps Ben out: {x}")
        self.check(not any("soulguard:crossed" in line for line in self.server.lines[start:]), "so Ben has not come in")
        self.ask("cancel nothing")

    def fights(self):
        for player in (self.anna, self.ben):
            self.server.ask(f"gamemode survival {player.name}", "game mode|Game Mode")
        self.anna.go(12.5, Y, Z)
        self.ben.go(14, Y, Z)
        time.sleep(0.3)
        uuid = offline("Anna").hex
        anna = [line for line in self.ben.heard if line.startswith("being ") and line.endswith(uuid)][-1].split()[1]
        health = lambda: float(self.server.ask("data get entity Anna Health", "entity data:").split()[-1][:-1])
        start = len(self.server.lines)
        self.ben.do(f"hit {anna}")
        told = self.hears("pvp: ", start)
        self.check(told.endswith("|region=home") and health() == 20, f"home refuses a hit: {health()}")
        self.ask("cancel soulguard:pvp")
        time.sleep(0.7)
        self.ben.do(f"hit {anna}")
        self.check(health() < 20, f"which another plugin can permit: {health()}")
        self.ask("cancel nothing")
        for player in (self.anna, self.ben):
            self.server.ask(f"gamemode creative {player.name}", "game mode|Game Mode")

    def edits(self):
        """Half of the area is Anna's home, the other half is nobody's."""
        ben, inside, outside = self.ben, range(10, 13), range(7, 10)

        def stones(kind, columns, y=Y):
            blocks = [f"execute if block {x} {y} 4 {kind}" for x in columns]
            return sum("passed" in self.server.ask(block, TEST) for block in blocks)

        for node in ("selection.pos", "region.set", "history.undo", "brush.sphere"):
            self.ask(f"grant Ben souledit.{node}")
        ben.go(5.5, Y, 2.5)

        def edit(*lines):
            start = len(ben.heard)
            for line in lines:
                ben.do(line)
                # SoulEdit answers and works in the background.
                time.sleep(1)
            return [line[5:] for line in ben.heard[start:] if line.startswith("chat ")]

        told = edit("//pos1 7,-60,4", "//pos2 12,-60,4", "//set stone")
        found = stones("stone", outside), stones("stone", inside)
        self.check(found == (3, 0), f"//set changes nothing in Anna's home: {found}, {told}")
        self.server.ask("fill 10 -60 4 12 -60 4 gold_block", "filled")
        told = edit("//undo")
        found = stones("air", outside), stones("gold_block", inside)
        self.check(found == (3, 3), f"nor does //undo: {found}, {told}")
        self.server.ask("fill 10 -60 4 12 -60 4 air", "filled")

        self.server.ask("item replace entity Ben hotbar.0 with stick", "Replaced")
        ben.go(9.5, Y, 0.5)
        # South and down, at the ground four blocks away.
        ben.do("look 0 22")
        told = edit("/brush sphere stone 2", "use main")
        found = stones("stone", (8, 9), -61), stones("stone", (10, 11), -61)
        self.check(found == (2, 0), f"nor a brush: {found}, {told}")
        edit("//undo")
        self.limits(stones)

    def limits(self, stones):
        """What the setting `edits-only-inside-regions` and the flag `worldedit` take from editing tools."""
        anna, ben, everywhere = self.anna, self.ben, range(7, 13)
        for node in ("selection.pos", "selection.allowed", "region.set", "history.undo", "bypass.regions.switch"):
            self.ask(f"grant Anna souledit.{node}")

        def say(player, *lines):
            """The answer to the last one."""
            for line in lines:
                start = len(player.heard)
                player.do(line)
                until = time.monotonic() + 10
                while not (told := [text[5:] for text in player.heard[start:] if text.startswith("chat ")]):
                    if time.monotonic() > until:
                        raise SystemExit(f"{self.build}: no answer to {line}")
                    time.sleep(0.02)
            return told

        def changed(player, *lines):
            """Which of the blocks from 7 to 12 are stone afterwards; three of them are nobody's."""
            self.server.ask("fill 7 -60 4 12 -60 4 air", "filled|No blocks")
            told = say(player, *lines)
            return "".join("s" if stones("stone", [x]) else "." for x in everywhere), told

        def expect(player, expected, what, *lines):
            found, told = changed(player, *lines or ("//set stone",))
            self.check(found == expected, f"{what}: {found}, {told}")

        def limit(value):
            text = self.config.read_text()
            for old in ("off", "member", "owner"):
                text = text.replace(f'\nedits-only-inside-regions = "{old}"\n', f'\nedits-only-inside-regions = "{value}"\n')
            self.config.write_text(text)
            self.server.ask("soulguard reload", "Settings and texts are up to date")

        def select(player):
            """Once and not before each edit: who sends many commands is thrown out."""
            say(player, "//pos1 7,-60,4", "//pos2 12,-60,4")

        # Anna stands in her home, Ben outside.
        anna.go(12.5, Y, Z)
        ben.go(5.5, Y, 2.5)
        select(anna)
        select(ben)
        expect(anna, "ssssss", "Anna edits at home and outside")
        limit("member")
        told = say(anna, "//undo")
        self.check(stones("stone", everywhere) == 3, f"with the limit //undo keeps to her home: {told}")
        expect(anna, "...sss", "Anna edits only at home")
        expect(ben, "......", "and Ben nowhere")
        self.check(self.ask("may Ben break 5 -61 3") == "true", "though Ben still builds there by hand")
        say(anna, "//wer")
        found = self.ask("read Anna %souledit_selection%")
        self.check(found == "cuboid minecraft:overworld 10,-64,0 29,99,9", f"//wer selects her home: {found}")
        select(anna)
        say(anna, "//wea")
        expect(anna, "ssssss", "//wea lifts the limit")
        say(anna, "//wea")
        expect(anna, "...sss", "and brings it back")
        self.ask("grant Ben soulguard.region.bypass.world")
        expect(ben, "ssssss", "whoever passes regions passes the limit")
        self.ask("deny Ben soulguard.region.bypass.world")
        self.loads("regions: {}\n", 0)
        self.is_asked(True)
        expect(anna, "......", "without any region nobody edits")
        limit("off")
        self.is_asked(False)
        self.loads(REGIONS.replace("entry: allow}", "entry: allow, worldedit: deny}"), 4)
        expect(anna, "sss...", "worldedit deny holds for owners")
        self.check(self.ask("may Anna break 12 -61 3") == "true", "who still build there by hand")
        self.ask("grant Anna soulguard.worldedit.bypass")
        expect(anna, "ssssss", "but not with soulguard.worldedit.bypass")
        expect(ben, "sss...", "and Ben stays out")
        self.ask("deny Anna soulguard.worldedit.bypass")
        self.server.ask("fill 7 -60 4 12 -60 4 air", "filled")
