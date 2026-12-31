"""The flag disable-collision, with what the server says of a player and what the clients are told. Part of
`server.py test`, on a server of its own, together with another plugin that keeps players from being pushed
as well (scripts/tester).
"""

import re
import time

import trial_hiding
from trial_hiding import BOX, DARK, IN, LIT, OUT, Y
from trial_neighbour import install

REGIONS = f"""regions:
  calm: {{{BOX.format(DARK, DARK + 9)}, flags: {{disable-collision: true}}}}
  lit: {{{BOX.format(LIT, LIT + 3)}, priority: 5, flags: {{disable-collision: false}}}}
"""
FREE, KEPT = (True, True), (False, False)
# Team.CollisionRule of the game.
ALWAYS, NEVER = 0, 1


class Trial(trial_hiding.Trial):
    def run(self):
        self.server = self.new_server(self.wasm, trial="-pushing")
        self.server.stop()
        plugins = self.server.folder / "plugins"
        config = next(plugins.rglob("config.toml"))
        install(plugins)
        self.file = config.parent / "worlds/world/regions.yml"
        self.file.parent.mkdir(parents=True, exist_ok=True)
        self.file.write_text(REGIONS)
        self.server = self.new_server(self.wasm, again=True, trial="-pushing")
        self.server.ask("forceload add 0 0 79 19", "force loaded")
        self.anna = self.new_player(self.server, "Anna")
        self.anna.go(OUT, Y, 9.5)
        self.ben = self.new_player(self.server, "Ben")
        for part in (self.steps, self.cows, self.changes, self.worlds, self.deaths, self.joining, self.teams, self.others, self.bypass, self.plugin, self.at_rest):
            part()
        self.server.stop()
        if self.failed:
            raise SystemExit(f"{len(self.failed)} of disable-collision: {self.failed}")

    @staticmethod
    def rule(viewer, name="Ben"):
        """By which rule the client of a player moves away from others, or others from them."""
        rules, member = {}, None
        for line in list(viewer.heard):
            if not (match := re.fullmatch(r'team "(.*)" (\w+) ?(.*)', line)):
                continue
            team, what, rest = match[1], match[2], match[3].split(" ")
            if what in ("add", "change"):
                rules[team] = int(rest[0])
            if what in ("add", "join") and name in rest:
                member = team
            if what == "remove" and member == team or what == "leave" and name in rest:
                member = None
        return rules[member] if member is not None else ALWAYS

    def now(self):
        start = len(self.server.lines)
        self.server.ask("neighbour pushes Ben", "neighbour: ")
        line = self.server.wait_for(r"pushes: server", 10, start)
        return tuple(word == "true" for word in re.search(r"server (\w+), client (\w+)", line).groups()), self.rule(self.ben)

    def is_(self, pushed, what, rule=ALWAYS):
        """It has to stay so for a moment."""
        wanted = pushed, rule if pushed[1] else NEVER
        end = time.monotonic() + 5
        while self.now() != wanted and time.monotonic() < end:
            time.sleep(0.05)
        time.sleep(0.2)
        now = self.now()
        self.check(now == wanted, f"{what}: pushed by the server and by the client {now[0]}, rule {now[1]}")
        others = self.rule(self.anna)
        self.check(others == rule, f"{what}: Anna's client knows nothing of it: {others}")

    def steps(self):
        self.go(OUT)
        self.is_(FREE, "outside")
        self.go(DARK - 0.5)
        self.ben.do("walk 0.2 0 10")
        self.ben.wait_for("walked")
        self.is_(KEPT, "after a step inside")
        start = len(self.ben.heard)
        self.go(IN + 1)
        told = [line for line in self.ben.heard[start:] if line.startswith("team ")]
        self.check(not told, f"a step within the region says nothing: {told}")
        self.go(LIT + 1.5)
        self.is_(FREE, "false in a region above it")
        self.go(IN)
        self.is_(KEPT, "after a teleport")
        self.go(OUT)
        self.is_(FREE, "outside again")

    def cows(self):
        """A cow that cannot walk stands in Ben's way."""
        moved = []
        for x in (OUT, IN):
            self.go(x)
            self.server.ask(f"summon cow {x + 0.3} {Y} 5.5 {{Silent:1b,attributes:[{{id:'minecraft:movement_speed',base:0d}}]}}", "Summoned")
            time.sleep(1)
            at = self.server.ask("data get entity @e[type=cow,limit=1] Pos[0]", "entity data: ").rpartition(" ")[2]
            moved.append(abs(float(at.rstrip("d")) - x - 0.3) > 0.1)
            self.server.ask("kill @e[type=cow]", "Killed")
        self.check(moved == [True, False], f"a cow is pushed outside and not inside: {moved}")

    def changes(self):
        flag = "rg flag -w world calm disable-collision"
        self.go(IN)
        for value, answer, pushed in (("false", "is now", FREE), ("true", "is now", KEPT), ("clear", "is no longer set", FREE), ("true", "is now", KEPT)):
            self.server.ask(f"{flag} {value}", answer)
            self.is_(pushed, f"the flag set to {value} while Ben stands inside")
        for text, what, pushed in (
            (REGIONS.replace(BOX.format(DARK, DARK + 9), BOX.format(DARK + 5, DARK + 9)), "the region is smaller", FREE),
            (REGIONS, "the region is as before", KEPT),
        ):
            self.file.write_text(text)
            self.server.ask("rg load -f -w world", r"world is loaded\. Regions: 2\.")
            self.is_(pushed, what)

    def worlds(self):
        self.travel(self.ben, "the_nether")
        self.is_(FREE, "in another world")
        self.server.ask("rg flag -w world_nether __global__ disable-collision true", "is now")
        self.is_(KEPT, "the flag in a whole world")
        self.go_home(IN)
        self.is_(KEPT, "from one such place into another")
        self.server.ask("rg flag -w world_nether __global__ disable-collision clear", "is no longer set")

    def deaths(self):
        for x, pushed, what in ((IN, KEPT, "inside"), (OUT, FREE, "outside")):
            self.go(IN)
            self.server.ask(f"spawnpoint Ben {int(x)} {Y} 5", "spawn point")
            self.dies(self.ben)
            self.ben.do("respawn")
            self.is_(pushed, f"back to life {what}")

    def joining(self):
        self.go(IN)
        self.is_(KEPT, "before leaving")
        self.ben.leave()
        self.server.wait_for("Ben lost connection", 10)
        self.ben = self.new_player(self.server, "Ben")
        self.is_(KEPT, "Ben joins inside")
        self.go(OUT)
        self.is_(FREE, "and leaves the region")

    def teams(self):
        """The team stays the player's, with its own rule outside."""
        for command in ("team add trial", "team modify trial collisionRule pushOwnTeam", "team join trial Ben"):
            self.server.say(command)
        own = 3
        self.is_(FREE, "in a team", own)
        self.go(IN)
        self.is_(KEPT, "in a team inside", own)
        self.go(OUT)
        self.is_(FREE, "in a team outside again", own)
        self.server.say("team remove trial")
        self.is_(FREE, "without the team")

    def others(self):
        """Whom another plugin keeps from being pushed stays so."""
        self.neighbour("push Ben false")
        self.is_(KEPT, "by another plugin")
        self.go(IN)
        self.go(OUT)
        self.is_(KEPT, "by another plugin, after the region")
        self.neighbour("push Ben true")
        self.is_(FREE, "until that ends it")
        self.go(IN)
        self.neighbour("push Ben false")
        self.go(OUT)
        self.is_(KEPT, "by another plugin since Ben was inside")
        self.go(IN)
        self.neighbour("push Ben true")
        self.is_(KEPT, "the region still says so when the other plugin has ended it")
        self.neighbour("push Ben false")
        self.switch("disable")
        self.is_(KEPT, "by another plugin, SoulGuard is off")
        self.neighbour("push Ben true")
        self.is_(FREE, "nobody says so any more")
        self.switch("enable")
        self.is_(KEPT, "SoulGuard is on again, and says so again")
        self.go(OUT)
        self.is_(FREE, "and ends it")

    def bypass(self):
        self.server.ask("op Ben", "operator")
        self.go(IN)
        self.is_(FREE, "with bypass")
        self.server.ask("deop Ben", "operator")
        self.go(OUT)
        self.go(IN)
        self.is_(KEPT, "without it")

    def switch(self, how):
        done = {"disable": "(turned )?off|disabled", "enable": "(turned )?on|enabled"}[how]
        self.server.ask(f"soulshale plugins {how} soulguard", f"(?i)soulguard.* (is )?({done})", 30)

    def plugin(self):
        self.switch("disable")
        self.is_(FREE, "SoulGuard is off")
        self.switch("enable")
        self.is_(KEPT, "SoulGuard is on again")
        self.server.ask("soulguard reload", "Settings and texts are up to date")
        self.is_(KEPT, "/soulguard reload")
        self.go(OUT)
        self.is_(FREE, "and Ben leaves the region after it")
        self.go(IN)

    def at_rest(self):
        start = len(self.server.lines)
        self.file.write_text("regions: {}\n")
        self.server.ask("rg load -f -w world", r"world is loaded\. Regions: 0\.")
        rest = self.server.wait_for(r"handlers that rest: \[", 10, start)
        self.check(all(name in rest for name in ("Moved", "Arrive")), f"without the flag the handlers rest: {rest}")
        self.is_(FREE, "without the regions")
        wrong = [line for line in self.server.lines if re.search("/(WARN|ERROR)]", line) and "[soulguard]" in line and " in vain: " not in line]
        # The server keeps its own command from a WASM plugin.
        wrong = [line for line in wrong if not line.endswith("taken already: /locate (the server has it; use /soulguard:locate)")]
        self.check(not wrong, f"nothing to complain about: {wrong}")
