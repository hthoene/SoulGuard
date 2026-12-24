"""The extra flags of docs/extra-flags.md. Part of `server.py test`, on a server of its own.

Everything is done once where the flags are deny and once in the open.
"""

import time

SETTINGS = "refusals.repeat-after-ms = 0\nrefusals.repeat-entry-after-ms = 0\n"
Y = -60
HALL, OPEN, ARENA, SAFE = 0, 30, 60, 80
SWITCHES = ("villager-trade", "enderchest-access", "frostwalker", "nether-portals", "item-durability", "lightning-damage")
BOX = "type: cuboid, min: {{x: {}, y: -64, z: 0}}, max: {{x: {}, y: 99, z: 19}}"
REGIONS = f"""regions:
  hall: {{{BOX.format(HALL, HALL + 19)}, flags: {{build: allow, {', '.join(flag + ': deny' for flag in SWITCHES)}}}}}
  arena: {{{BOX.format(ARENA, ARENA + 9)}, flags: {{build: allow, godmode: deny}}}}
  safe: {{{BOX.format(SAFE, SAFE + 9)}, flags: {{build: allow, godmode: allow}}}}
"""
OFFERS = (
    "NoAI:1b,Silent:1b,VillagerData:{profession:'minecraft:farmer',level:1,type:'minecraft:plains'},"
    "Offers:{Recipes:[{buy:{id:'minecraft:dirt',count:1},sell:{id:'minecraft:stone',count:1},maxUses:9}]}"
)
HANDLERS = ("LightPortal", "Wear", "Safety")


def refusal(what):
    return f"Protected! You are not allowed to {what} here."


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
        self.server = self.new_server(self.wasm, trial="-extra")
        self.config = next((self.server.folder / "plugins").rglob("config.toml"))
        self.server.stop()
        self.config.write_text(SETTINGS)
        world = self.config.parent / "worlds/world"
        world.mkdir(parents=True, exist_ok=True)
        (world / "regions.yml").write_text(REGIONS)
        known = self.config.parent / "known-flags.txt"
        known.write_text(known.read_text().replace("godmode\n", ""))
        self.server = self.new_server(self.wasm, again=True, trial="-extra")
        begun = [line for line in self.server.lines if "did not know before" in line]
        is_named = len(begun) == 1 and "worlds/world/regions.yml" in begun[0] and "from now on: godmode." in begun[0]
        self.check(is_named, f"a flag that begins to work is named once: {begun}")
        self.check("godmode\n" in known.read_text(), "and is known from then on")
        for command in ("fire_spread_radius_around_player 0", "players_nether_portal_creative_delay 1"):
            self.server.say(f"gamerule {command}")
        self.server.ask("forceload add 0 0 95 19", "force loaded")
        while not self.is_so("if loaded 95 0 19"):
            time.sleep(0.1)
        self.ben = self.new_player(self.server, "Ben")
        self.trading()
        self.ender_chests()
        self.frost_walker()
        self.durability()
        self.lightning()
        self.gods()
        self.portals()
        self.at_rest(world / "regions.yml")
        self.server.stop()
        if self.failed:
            raise SystemExit(f"{len(self.failed)} of the extra flags: {self.failed}")

    def is_so(self, condition):
        return "passed" in self.server.ask(f"execute {condition}", r"Test (passed|failed)")

    def becomes(self, condition, seconds=5):
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            if self.is_so(condition):
                return True
        return False

    def reload(self, settings=""):
        self.config.write_text(SETTINGS + settings)
        self.server.ask("soulguard reload", r"Settings and texts are up to date")

    def mode(self, mode):
        self.server.ask(f"gamemode {mode} Ben", "game mode|Set")

    def holds(self, item, slot="hotbar.0"):
        self.server.ask(f"item replace entity Ben {slot} with {item}", "Replaced")

    def stand(self, x, z=5.5, look="look 0 45"):
        self.ben.go(x, Y, z)
        self.ben.do(look)

    def told(self, line):
        """What Ben reads, and whether a menu opens."""
        start = len(self.ben.heard)
        told = [text for text in self.ben.told(line) if "Protected!" in text]
        return told, "screen" in self.ben.heard[start:]

    def trades(self, x):
        self.stand(x + 5.5)
        # Other beings come into sight on the way.
        self.ben.settle()
        start = len(self.ben.heard)
        self.server.ask(f"summon villager {x + 5.5} {Y} 7.5 {{{OFFERS}}}", "Summoned")
        being = self.ben.wait_for("being", start).split()[0]
        done = self.told(f"touch main {being}")
        self.server.say("kill @e[type=villager]")
        return done

    def trading(self):
        self.holds("air")
        done = self.trades(HALL), self.trades(OPEN)
        self.check(done == (([refusal("trade")], False), ([], True)), f"villager-trade: {done}")

    def opens(self, x):
        self.server.say(f"setblock {x + 5} {Y} 7 ender_chest")
        self.stand(x + 5.5)
        return self.told("click main 0 0 2")

    def ender_chests(self):
        refused, opened = ([refusal("open ender chests")], False), ([], True)
        done = self.opens(HALL), self.opens(OPEN)
        self.check(done == (refused, opened), f"enderchest-access: {done}")
        self.reload('extra-flags.switched-off = ["enderchest-access"]\n')
        self.check(self.opens(HALL) == opened, "a flag that is switched off does nothing")
        self.server.ask("rg flag -w world hall enderchest-access deny", "extra-flags.switched-off")
        self.reload()
        self.check(self.opens(HALL) == refused, "and works again afterwards")
        self.server.ask("rg flag -w world hall enderchest-access clear", "is no longer set")
        self.check(self.opens(HALL) == opened, "clear takes a flag away")

    def freezes(self, x):
        self.server.say(f"fill {x + 1} {Y - 1} 10 {x + 14} {Y - 1} 18 water")
        for step in range(5):
            self.ben.go(x + 3.5 + step, Y, 14.5)
        is_frozen = self.becomes(f"if block {x + 7} {Y - 1} 14 frosted_ice", 1)
        self.server.say(f"fill {x + 1} {Y - 1} 10 {x + 14} {Y - 1} 18 grass_block")
        return is_frozen

    def frost_walker(self):
        self.mode("survival")
        self.holds("diamond_boots[enchantments={frost_walker:2}]", "armor.feet")
        done = self.freezes(HALL), self.freezes(OPEN)
        self.check(done == (False, True), f"frostwalker: {done}")
        self.holds("air", "armor.feet")

    def wears(self, x):
        self.server.ask(f"setblock {x + 5} {Y} 7 oak_log", "Changed")
        self.holds("netherite_axe[enchantments={efficiency:255}]")
        self.stand(x + 5.5)
        self.ben.do("break 0 0 2")
        is_broken = self.is_so(f"if block {x + 5} {Y} 7 air")
        return is_broken, not self.is_so("if items entity Ben hotbar.0 netherite_axe[damage=0]")

    def durability(self):
        for x in (HALL, OPEN):
            self.server.say(f"setblock {x + 5} {Y} 7 air")
        done = self.wears(HALL), self.wears(OPEN)
        self.check(done == ((True, False), (True, True)), f"item-durability: {done}")

    def health(self):
        return float(self.server.ask("data get entity Ben Health", "entity data: ").rsplit(" ", 1)[1].rstrip("f"))

    def heal(self):
        self.server.say("effect give Ben instant_health 1 10")
        # Nobody is hurt twice within ten ticks, and ticks can be slow.
        time.sleep(1.2)

    def struck(self, x):
        self.stand(x + 5.5)
        self.heal()
        before = self.health()
        self.server.say(f"summon lightning_bolt {x + 5.5} {Y} 5.5")
        time.sleep(0.5)
        return before - self.health()

    def lightning(self):
        # The fire it lights is not part of the flag.
        self.server.ask("effect give Ben fire_resistance infinite", "Applied")
        done = self.struck(HALL), self.struck(OPEN)
        self.check(done[0] == 0 < done[1], f"lightning-damage: {done}")

    def hurt(self, x):
        self.ben.go(x + 5.5, Y, 5.5)
        self.heal()
        before = self.health()
        self.server.ask("damage Ben 6 minecraft:generic", "damage|invulnerable")
        return before > self.health()

    def gods(self):
        self.check(self.hurt(OPEN) and not self.hurt(SAFE), "godmode allow: nothing hurts there")
        self.server.ask("god Ben", "Nothing can hurt them")
        done = [self.hurt(x) for x in (OPEN, ARENA, OPEN)]
        self.check(done == [False, True, True], f"godmode deny takes /god away for good: {done}")
        self.reload("extra-flags.godmode-returns = true\n")
        self.server.ask("god Ben", "Nothing can hurt them")
        done = [self.hurt(x) for x in (OPEN, ARENA, OPEN)]
        self.check(done == [False, True, False], f"or only inside: {done}")
        self.server.ask("ungod Ben", "can be hurt again")
        self.reload()

    def lights(self, x):
        self.server.say(f"fill {x + 4} {Y - 1} 9 {x + 7} {Y + 3} 9 obsidian")
        self.server.say(f"fill {x + 5} {Y} 9 {x + 6} {Y + 2} 9 air")
        self.holds("flint_and_steel")
        self.stand(x + 5.5, 7.5)
        told, _ = self.told("click main 0 -1 2")
        return told, self.is_so(f"if block {x + 5} {Y + 1} 9 nether_portal")

    def travels(self):
        """Whether the portal in the hall takes Ben through, and what they read."""
        self.ben.go(HALL + 5.5, Y, 7.5)
        time.sleep(0.5)
        start = len(self.ben.heard)
        self.ben.go(HALL + 5.5, Y, 9.5)
        there = self.becomes("in the_nether if entity @a[name=Ben,distance=0..]", 6)
        told = [text for text in self.ben.heard[start:] if "Protected!" in text]
        start = len(self.ben.heard)
        self.server.say(f"execute in overworld run tp Ben {OPEN + 5.5} {Y} 5.5")
        self.ben.wait_for("at", start)
        return there, told

    def portals(self):
        done = self.lights(HALL), self.lights(OPEN)
        self.check(done == (([refusal("make a portal")], False), ([], True)), f"nether-portals: {done}")
        x = HALL + 5
        self.mode("creative")
        self.server.say(f"fill {x} {Y} 9 {x + 1} {Y + 2} 9 nether_portal[axis=x]")
        self.reload("extra-flags.nether-portals-also-using = true\n")
        there, told = self.travels()
        self.check(not there and set(told) == {f"chat {refusal('use portals')}"}, f"nobody goes through: {there}, {len(told)} times told")
        self.reload()
        there, told = self.travels()
        self.check(there and not told, f"by default a portal that stands there works: {there}, {told}")

    def at_rest(self, file):
        start = len(self.server.lines)
        file.write_text("regions: {}\n")
        self.server.ask("rg load -f -w world", r"world is loaded\. Regions: 0\.")
        rest = self.server.wait_for(r"handlers that rest: \[", 10, start)
        self.check(all(name in rest for name in HANDLERS), f"without the flags the handlers rest: {rest}")
