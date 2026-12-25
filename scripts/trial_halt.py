"""What `/stoplag` stops, and the ladders and portals that hold by themselves. Part of
`server.py test`, on a server of its own."""

import re
import time

SETTINGS = """physics.vine-like-rope-ladders = true
physics.allow-portal-anywhere = true
"""
Y = -60
# What goes, and what stays.
DOOMED = {
    "cow": "cow",
    "named": "cow ~ ~ ~ {CustomName:'Bella',PersistenceRequired:1b,Tags:[%s]}",
    "villager": "villager",
    "item": "item ~ ~ ~ {Item:{id:'minecraft:diamond',count:1},Tags:[%s]}",
    "orb": "experience_orb ~ ~ ~ {Value:5,Tags:[%s]}",
    "tnt": "tnt ~ ~ ~ {fuse:30000,Tags:[%s]}",
    "cart": "tnt_minecart",
}
KEPT = {
    "dog": "wolf ~ ~ ~ {Owner:[I;1,2,3,4],Sitting:1b,Tags:[%s]}",
    "stand": "armor_stand",
    "boat": "oak_boat",
    "minecart": "minecart",
    "crystal": "end_crystal",
}
STOPPED = r"{} has stopped all activity on the server\. /stoplag -c lets it go on\."
ENDED = r"{} lets activity on the server go on\."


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
        self.server = self.new_server(self.wasm, trial="-halt")
        config = next((self.server.folder / "plugins").rglob("config.toml"))
        self.server.ask("gamerule minecraft:spawn_mobs false", "spawn_mobs")
        self.load(0)
        self.anna, self.ben = (self.new_player(self.server, name) for name in ("Anna", "Ben"))
        self.server.ask("op Anna", "operator")
        self.anna.go(2.5, Y, 12.5)
        self.ben.go(4.5, Y, 12.5)
        self.ladders(False)
        self.portals(False)
        self.stop_lag()
        config.write_text(SETTINGS)
        start = len(self.server.lines)
        self.says("soulguard reload", r"is up to date|are up to date|is loaded")
        self.woke(start, "wake", ["Rope", "Frameless"])
        self.ladders(True)
        self.portals(True)
        self.server.stop()
        if self.failed:
            raise SystemExit(f"{len(self.failed)} of lag, ladders and portals: {self.failed}")

    def says(self, command, pattern):
        self.report("ok ", self.build, self.server.ask(command, pattern))

    def woke(self, start, how, topics):
        line = self.server.wait_for(rf"handlers that {how}: \[", 10, start)
        self.check(all(topic in line for topic in topics), f"handlers {how} with it: {line[-200:]}")

    def load(self, x):
        self.server.ask(f"forceload add {x} 0 {x + 31} 15", "force loaded")
        while not (self.is_so(f"if loaded {x} 0 0") and self.is_so(f"if loaded {x + 31} 0 15")):
            time.sleep(0.1)

    def is_so(self, condition):
        return "passed" in self.server.ask(f"execute {condition}", r"Test (passed|failed)")

    def comes(self, condition, seconds=5):
        """Whether it becomes so within this time."""
        until = time.monotonic() + seconds
        while time.monotonic() < until:
            if self.is_so(condition):
                return True
            time.sleep(0.1)
        return False

    def places(self, *blocks):
        for block in blocks:
            self.server.say(f"setblock {block}")

    def told(self, player, start):
        told = [text[5:] for text in player.heard[start:] if text.startswith("chat ")]
        return [text.removeprefix("SoulGuard » ").strip() for text in told if "chat.type.admin" not in text]

    def types(self, line, *patterns):
        """Anna types it and reads these lines. Answers can come later. Answers what Ben reads."""
        start, others = len(self.anna.heard), len(self.ben.heard)
        self.anna.do(line)
        until = time.monotonic() + 5
        while True:
            told = self.told(self.anna, start)
            is_right = len(told) == len(patterns) and all(map(re.fullmatch, patterns, told))
            if is_right or time.monotonic() > until:
                break
            time.sleep(0.05)
        self.check(is_right, f"{line}: {told}")
        return self.told(self.ben, others)

    def ladders(self, is_on):
        """A wall of five blocks with ladders on it."""
        def ladder(y):
            return f"if block 6 {Y + y} 2 ladder"

        def build():
            self.server.say(f"fill 5 {Y} 2 5 {Y + 4} 2 stone")
            self.server.say(f"fill 6 {Y} 2 6 {Y + 4} 2 ladder[facing=east]")

        build()
        self.server.say(f"fill 5 {Y} 2 5 {Y + 3} 2 air")
        if not is_on:
            left = [y for y in range(5) if not self.comes(f"unless block 6 {Y + y} 2 ladder")]
            self.check(left == [4], f"off: ladders need a wall each: {left}")
            self.server.say(f"fill 5 {Y} 2 6 {Y + 4} 2 air")
            return
        time.sleep(0.5)
        left = [y for y in range(5) if self.is_so(ladder(y))]
        self.check(left == [0, 1, 2, 3, 4], f"ladders hang on the topmost: {left}")
        self.places(f"6 {Y + 4} 2 air destroy")
        left = [y for y in range(5) if not self.comes(f"unless block 6 {Y + y} 2 ladder")]
        self.check(not left, f"without it they fall: {left}")
        build()
        self.server.say(f"fill 5 {Y} 2 5 {Y + 1} 2 air")
        self.places(f"5 {Y + 3} 2 air")
        self.anna.go(7.5, Y, 2.5)
        self.anna.do("break -1 3 0")
        gone = self.comes(f"unless block 6 {Y + 3} 2 ladder")
        left = [y for y in range(5) if self.is_so(ladder(y))]
        self.check(gone and left == [0, 1, 2, 4], f"a player breaks one, those below have a wall: {left}")
        self.places(f"5 {Y + 2} 2 air")
        left = [y for y in range(5) if not self.comes(f"unless block 6 {Y + y} 2 ladder")]
        self.check(left == [4], f"the topmost below loses its wall: {left}")
        self.server.say(f"fill 5 {Y} 2 6 {Y + 4} 2 air")

    def portals(self, is_on):
        self.places(f"10 {Y} 2 nether_portal[axis=x]", f"11 {Y} 2 stone", f"11 {Y} 2 air")
        gone = self.comes(f"unless block 10 {Y} 2 nether_portal", 1)
        self.check(gone != is_on, f"a portal without a frame {'stays' if is_on else 'goes'}")
        self.places(f"10 {Y} 2 air")

    def summon(self, tag, what, x):
        what = what % tag if "%s" in what else f"{what} ~ ~ ~ {{Tags:[{tag}]}}"
        self.server.say(f"execute positioned {x} {Y} 8.5 run summon {what}")

    def beings(self, prefix, x):
        for number, (name, what) in enumerate({**DOOMED, **KEPT}.items()):
            self.summon(prefix + name, what, x + 2 * number + 0.5)
        came = [name for name in (*DOOMED, *KEPT) if not self.comes(f"if entity @e[tag={prefix}{name}]")]
        self.check(not came, f"beings and things are there, except {came}")

    def left(self, prefix, names):
        return [name for name in names if self.is_so(f"if entity @e[tag={prefix}{name}]")]

    def stop_lag(self):
        self.load(320)
        self.beings("far", 320)
        self.server.ask("forceload remove 320 0 351 15", "for force loading")
        away = self.comes("unless entity @e[tag=farstand]", 30)
        self.check(away, "the chunks far away are saved")
        self.beings("", 2)
        for _ in range(12):
            self.summon("herd", "sheep", 8.5)

        ask = ("This removes all .*", r"Type /soulguard stoplag confirm to do it\.")
        self.types("/stoplag", *ask)
        self.types("/stoplag -i", r"Everything on this server goes on as usual\.")
        self.check(len(self.left("", DOOMED)) == len(DOOMED), "nothing happens before the confirmation")
        start = len(self.server.lines)
        heard = self.types("/stoplag confirm", STOPPED.format("Anna"), r"Removed from world: \d+\.")
        self.check(not heard, f"others are not told: {heard}")
        self.woke(start, "wake", ["Halt"])
        self.server.wait_for(STOPPED.format("Anna"), 10, start)
        self.halted()
        start = len(self.server.lines)
        self.says("stoplag -c", ENDED.format("The console"))
        self.woke(start, "rest", ["Halt"])
        self.goes_on()
        self.types("/stoplag confirm -s", STOPPED.format("Anna"))
        self.types("/stoplag -c -s", ENDED.format("Anna"))

    def halted(self):
        left = self.left("", DOOMED)
        self.check(not left and not self.is_so("if entity @e[tag=herd]"), f"beings and items go: {left}")
        left = self.left("", KEPT)
        self.check(left == list(KEPT), f"what is tame, parked or put up stays: {left}")
        self.types("/stoplag -i", r"Activity on this server is stopped\. /stoplag -c lets it go on\.")
        for name, what in {"new": "cow", "newstand": "armor_stand", "newitem": DOOMED["item"]}.items():
            self.summon(name, what, 20.5)
        self.check(self.comes("if entity @e[tag=newitem]"), "items still appear")
        appeared = self.left("", ["new", "newstand"])
        self.check(not appeared, f"beings do not: {appeared}")

        self.places(f"3 {Y} 3 water", f"14 {Y} 3 stone", f"14 {Y + 1} 3 torch", f"14 {Y} 3 air")
        self.places(f"17 {Y} 3 redstone_lamp", f"18 {Y} 3 redstone_block")
        time.sleep(1.5)
        self.check(self.is_so(f"if block 4 {Y} 3 air"), "water does not flow")
        self.check(self.is_so(f"if block 14 {Y + 1} 3 torch"), "a torch stays without a floor")
        self.check(self.is_so(f"if block 17 {Y} 3 redstone_lamp[lit=false]"), "redstone does nothing")
        self.load(320)
        self.check(self.comes("if entity @e[tag=farstand]", 20), "the chunks far away come back")
        self.comes("unless entity @e[tag=farcow]")
        left = self.left("far", (*DOOMED, *KEPT))
        self.check(left == list(KEPT), f"beings and items go as chunks load: {left}")

    def goes_on(self):
        self.places(f"3 {Y} 3 air", f"3 {Y} 3 water", f"18 {Y} 3 air", f"18 {Y} 3 redstone_block")
        self.places(f"13 {Y + 1} 3 stone", f"14 {Y} 3 stone", f"14 {Y} 3 air")
        self.summon("again", "cow", 20.5)
        self.check(self.comes(f"if block 4 {Y} 3 water"), "water flows again")
        self.check(self.comes(f"if block 17 {Y} 3 redstone_lamp[lit=true]"), "redstone works again")
        self.check(self.comes(f"unless block 14 {Y + 1} 3 torch"), "a torch needs a floor again")
        self.check(self.comes("if entity @e[tag=again]"), "beings appear again")
        self.server.say(f"fill 0 {Y} 0 31 {Y + 2} 6 air")
