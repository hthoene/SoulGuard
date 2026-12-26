"""The flag hide-players, with players who watch each other: one beside the region, one in another world, and
one who comes later. Part of `server.py test`, on a server of its own, together with another plugin that hides
players as well (scripts/tester).
"""

import re
import time

from fights import offline
from trial_neighbour import install

ON = "extra-flags.switched-off = []\n"
Y = -60
OPEN, DARK, LIT = 20, 40, 46
BOX = "type: cuboid, min: {{x: {}, y: -64, z: 0}}, max: {{x: {}, y: 99, z: 19}}"
REGIONS = f"""regions:
  dark: {{{BOX.format(DARK, DARK + 9)}, flags: {{hide-players: true}}}}
  lit: {{{BOX.format(LIT, LIT + 3)}, priority: 5, flags: {{hide-players: false}}}}
"""
IN, OUT = DARK + 2.5, OPEN + 15.5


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
        self.server = self.new_server(self.wasm, trial="-hiding")
        self.server.stop()
        plugins = self.server.folder / "plugins"
        self.config = next(plugins.rglob("config.toml"))
        self.config.write_text("")
        install(plugins)
        self.file = self.config.parent / "worlds/world/regions.yml"
        self.file.parent.mkdir(parents=True, exist_ok=True)
        self.file.write_text(REGIONS)
        self.server = self.new_server(self.wasm, again=True, trial="-hiding")
        self.server.ask("forceload add 0 0 79 19", "force loaded")
        self.anna = self.new_player(self.server, "Anna")
        self.anna.go(OUT, Y, 9.5)
        self.cleo = self.new_player(self.server, "Cleo")
        self.travel(self.cleo, "the_nether")
        self.ben = self.new_player(self.server, "Ben")
        self.settings()
        self.steps()
        self.changes()
        self.worlds()
        self.deaths()
        self.joining()
        self.others()
        self.bypass()
        self.plugin()
        self.at_rest()
        self.server.stop()
        if self.failed:
            raise SystemExit(f"{len(self.failed)} of hide-players: {self.failed}")

    def go(self, x, player=None):
        (player or self.ben).go(x, Y, 5.5)
        (player or self.ben).settle()

    def travel(self, player, world):
        start = len(player.heard)
        self.server.say(f"execute in {world} run tp {player.name} 5.5 {140 if world == 'the_nether' else Y} 5.5")
        player.wait_for("at", start)
        player.settle()

    def sight(self, viewer, name="Ben"):
        """Whether the client has the player in its list and in its world."""
        uuid = f"{offline(name).int:032x}"
        listed, being, beings = False, None, set()
        for words in (line.split() for line in list(viewer.heard)):
            match words:
                case ["listed", who] if who == uuid:
                    listed = True
                case ["unlisted", who] if who == uuid:
                    listed = False
                case ["being", number, who]:
                    beings.discard(number)
                    if who == uuid:
                        being = number
                        beings.add(number)
                case ["gone", number]:
                    beings.discard(number)
        return listed, being in beings

    def sees(self, viewer, wanted, what, name="Ben"):
        """`wanted`: in the list, in the world. It has to stay so for a moment."""
        end = time.monotonic() + 5
        while (now := self.sight(viewer, name)) != wanted and time.monotonic() < end:
            time.sleep(0.05)
        time.sleep(0.3)
        now = self.sight(viewer, name)
        asked = self.server.ask(f"neighbour sees {viewer.name} {name}", "neighbour: ").endswith("true")
        self.check((now, asked) == (wanted, wanted[0]), f"{what}: {viewer.name} has {name} in the list, in the world: {now}, by the server {asked}")

    def hidden(self, what):
        self.sees(self.anna, (False, False), what)
        self.sees(self.cleo, (False, False), f"{what}, in another world")

    def seen(self, what):
        self.sees(self.anna, (True, True), what)
        self.sees(self.cleo, (True, False), f"{what}, in another world")

    def settings(self):
        self.go(IN)
        self.seen("switched off by default")
        self.config.write_text(ON)
        self.server.ask("soulguard reload", "Settings and texts are up to date")
        self.hidden("switched on while Ben stands inside")

    def steps(self):
        self.go(OUT)
        self.seen("outside")
        self.go(DARK - 0.5)
        self.ben.do("walk 0.2 0 10")
        self.ben.wait_for("walked")
        self.hidden("after a step inside")
        self.go(LIT + 1.5)
        self.seen("false in a region above it")
        self.go(IN)
        self.hidden("after a teleport")
        self.go(IN + 1, self.anna)
        self.hidden("whoever is inside does not see them either")
        self.sees(self.ben, (False, False), "nor they whoever comes in", "Anna")
        self.anna.go(OUT, Y, 9.5)
        self.sees(self.ben, (True, True), "outside again", "Anna")

    def changes(self):
        flag = "rg flag -w world dark hide-players"
        self.server.ask(f"{flag} false", "is now")
        self.seen("the flag is false now")
        self.server.ask(f"{flag} true", "is now")
        self.hidden("the flag is true again")
        self.server.ask(f"{flag} clear", "is no longer set")
        self.seen("the flag is gone")
        self.server.ask(f"{flag} true", "is now")
        self.hidden("the flag is back")
        for text, what, look in (
            (REGIONS.replace(BOX.format(DARK, DARK + 9), BOX.format(DARK + 5, DARK + 9)), "the region is smaller", self.seen),
            (REGIONS, "the region is as before", self.hidden),
        ):
            self.file.write_text(text)
            self.server.ask("rg load -f -w world", r"world is loaded\. Regions: 2\.")
            look(what)

    def worlds(self):
        self.travel(self.anna, "the_nether")
        self.sees(self.anna, (False, False), "Anna goes to another world")
        self.travel(self.anna, "overworld")
        self.go(OUT, self.anna)
        self.hidden("and comes back")
        self.travel(self.ben, "the_nether")
        self.sees(self.cleo, (True, True), "Ben leaves the region for another world")
        self.sees(self.anna, (True, False), "and Anna has him in the list")
        self.server.ask("rg flag -w world_nether __global__ hide-players true", "is now")
        self.sees(self.cleo, (False, False), "the flag in a whole world")
        self.sees(self.anna, (False, False), "also for other worlds")
        self.go_home(IN)
        self.hidden("from one such place into another")
        self.server.ask("rg flag -w world_nether __global__ hide-players clear", "is no longer set")
        self.hidden("and the other world does not matter")
        self.travel(self.ben, "the_nether")
        self.go_home(OUT)
        self.seen("back outside")

    def go_home(self, x):
        start = len(self.ben.heard)
        self.server.say(f"execute in overworld run tp Ben {x} {Y} 5.5")
        self.ben.wait_for("at", start)
        self.ben.settle()

    def dies(self, player):
        self.server.ask(f"kill {player.name}", "Killed")
        time.sleep(0.5)

    def deaths(self):
        for x, look, what in ((IN, self.hidden, "inside"), (OUT, self.seen, "outside")):
            self.go(IN)
            self.server.ask(f"spawnpoint Ben {int(x)} {Y} 5", "spawn point")
            self.dies(self.ben)
            self.hidden("dead inside")
            self.ben.do("respawn")
            look(f"back to life {what}")
        self.go(IN)
        self.server.ask(f"spawnpoint Anna {int(OUT)} {Y} 9", "spawn point")
        self.dies(self.anna)
        self.anna.do("respawn")
        self.hidden("Anna has died")

    def joining(self):
        self.ben.leave()
        self.server.wait_for("Ben lost connection", 10)
        time.sleep(0.5)
        starts = {player: len(player.heard) for player in (self.anna, self.cleo)}
        self.ben = self.new_player(self.server, "Ben")
        self.hidden("Ben joins inside")
        self.dora = self.new_player(self.server, "Dora")
        self.go(OUT, self.dora)
        self.sees(self.dora, (False, False), "somebody joins later")
        uuid = f"{offline('Ben').int:032x}"
        for player, start in ((self.anna, starts[self.anna]), (self.dora, 0)):
            named = [line for line in player.heard[start:] if uuid in line and not line.startswith("unlisted")]
            self.check(not named, f"{player.name} never hears of Ben: {named}")
        self.report("   ", self.build, f"in another world meanwhile: {[line for line in self.cleo.heard[starts[self.cleo]:] if uuid in line]}")
        self.go(OUT)
        self.seen("and leaves the region")
        self.sees(self.dora, (True, True), "for the new one as well")
        self.go(IN)
        self.hidden("and comes in")
        self.ben.leave()
        self.server.wait_for("Ben lost connection", 10, len(self.server.lines) - 50)
        self.server.ask("rg flag -w world dark hide-players false", "is now")
        self.ben = self.new_player(self.server, "Ben")
        self.seen("Ben joins where the flag is gone meanwhile")
        self.server.ask("rg flag -w world dark hide-players true", "is now")
        self.hidden("it is there again")

    def neighbour(self, line):
        self.server.ask(f"neighbour {line}", "neighbour: ")

    def others(self):
        """Whom another plugin hides stays hidden."""
        self.go(OUT)
        self.neighbour("hide Anna Ben")
        self.sees(self.anna, (False, False), "another plugin hides Ben from Anna")
        self.go(IN)
        self.sees(self.dora, (False, False), "and the region from all")
        self.go(OUT)
        self.sees(self.dora, (True, True), "Ben leaves the region")
        self.sees(self.anna, (False, False), "but stays hidden from Anna")
        self.go(IN)
        self.neighbour("show Anna Ben")
        self.sees(self.anna, (False, False), "the other plugin shows Ben inside")
        self.go(OUT)
        self.seen("and outside")
        self.neighbour("default Ben false")
        self.sees(self.anna, (False, False), "another plugin hides Ben from everybody")
        self.go(IN)
        self.sees(self.anna, (False, False), "in the region as well")
        self.go(OUT)
        self.sees(self.anna, (False, False), "and outside again")
        self.neighbour("default Ben true")
        self.seen("until it shows Ben")
        self.go(IN)
        self.neighbour("default Ben false")
        time.sleep(0.3)
        self.go(OUT)
        self.sees(self.anna, (False, False), "hidden from everybody only inside the region")
        self.neighbour("default Ben true")
        self.seen("and shown outside")

    def bypass(self):
        self.server.ask("op Ben", "operator")
        self.go(IN)
        self.seen("with bypass")
        self.server.ask("deop Ben", "operator")
        self.go(OUT)
        self.go(IN)
        self.hidden("without it")

    def plugin(self):
        self.server.ask("soulshale plugins disable soulguard", "(?i)soulguard.* (is )?((turned )?off|disabled)")
        self.seen("SoulGuard is off")
        self.server.ask("soulshale plugins enable soulguard", "(?i)soulguard.* (is )?((turned )?on|enabled)", 30)
        self.hidden("SoulGuard is on again")

    def at_rest(self):
        start = len(self.server.lines)
        self.file.write_text("regions: {}\n")
        self.server.ask("rg load -f -w world", r"world is loaded\. Regions: 0\.")
        rest = self.server.wait_for(r"handlers that rest: \[", 10, start)
        self.check(all(name in rest for name in ("Hide", "Moved", "Arrive")), f"without the flag the handlers rest: {rest}")
        self.seen("without the regions")
        wrong = [line for line in self.server.lines if re.search("/(WARN|ERROR)]", line) and "[soulguard]" in line and " in vain: " not in line]
        # The server keeps its own command from a WASM plugin.
        wrong = [line for line in wrong if not line.endswith("taken already: /locate (the server has it; use /soulguard:locate)")]
        self.check(not wrong, f"nothing to complain about: {wrong}")
