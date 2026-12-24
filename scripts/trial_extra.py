"""The extra flags of docs/extra-flags.md. Part of `server.py test`, on two servers of its own: `Trial` has
the switches, each once where it is deny and once in the open, `Ways` commands, teleports and sounds.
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
        self.failed, self.summoned = [], 0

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

    def summon(self, what, data=""):
        """The id of a new being once Ben sees it."""
        # Others come into sight at any time, so it is known by its UUID.
        self.summoned += 1
        start = len(self.ben.heard)
        self.server.say(f"summon {what} {{UUID:[I;0,0,0,{self.summoned}],{data}}}")
        end = time.monotonic() + 10
        while time.monotonic() < end:
            seen = [text.split() for text in self.ben.heard[start:] if text.startswith("being ")]
            for _, being, uuid in seen:
                if int(uuid, 16) == self.summoned:
                    return being
            time.sleep(0.02)
        raise SystemExit(f"Ben does not see {what}")

    def trades(self, x):
        self.stand(x + 5.5)
        being = self.summon(f"villager {x + 5.5} {Y} 7.5", OFFERS)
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

    def at_rest(self, file, names=HANDLERS):
        start = len(self.server.lines)
        file.write_text("regions: {}\n")
        self.server.ask("rg load -f -w world", r"world is loaded\. Regions: 0\.")
        rest = self.server.wait_for(r"handlers that rest: \[", 10, start)
        self.check(all(name in rest for name in names), f"without the flags the handlers rest: {rest}")


def box(x):
    return BOX.format(x, x + 9)


def place(x, world="world"):
    return f"{{world: {world}, x: {x}, y: {Y}, z: 5.5, yaw: 0, pitch: 0}}"


SHOP, INNER, HERE, THERE, JAIL, HOP, SHUT, LOBBY, WELCOME, PIT, MUSIC, CLOCK, LOST = range(100, 360, 20)
SAID = "['/say %player% is in', '/nonsense', '/say {uuid} as well']"
WAYS = f"""regions:
  shop: {{{box(SHOP)}, flags: {{command-on-entry: ['/nonsense', '/me comes in'], command-on-exit: ['/me goes out'], console-command-on-entry: {SAID}, console-command-on-exit: ['/say %username% is out']}}}}
  counter: {{type: cuboid, min: {{x: {SHOP + 4}, y: -64, z: 0}}, max: {{x: {SHOP + 6}, y: 99, z: 19}}, priority: 5, flags: {{console-command-on-entry: {SAID}}}}}
  here: {{{box(HERE)}, flags: {{teleport-on-entry: {place(THERE + 5.5)}, greeting: Here}}}}
  there: {{{box(THERE)}, flags: {{teleport-on-entry: {place(HERE + 5.5)}, greeting: There}}}}
  jail: {{{box(JAIL)}, flags: {{teleport-on-exit: {place(JAIL + 5.5)}}}}}
  hop: {{{box(HOP)}, flags: {{teleport-on-entry: {place(SHUT + 5.5)}}}}}
  shut: {{{box(SHUT)}, flags: {{entry: deny}}}}
  lobby: {{{box(LOBBY)}, flags: {{join-location: {place(WELCOME + 5.5)}}}}}
  welcome: {{{box(WELCOME)}, flags: {{console-command-on-entry: ['/say welcome']}}}}
  pit: {{{box(PIT)}, flags: {{respawn-location: {place(OPEN + 5.5)}}}}}
  music: {{{box(MUSIC)}, flags: {{play-sounds: ['trial:bell 10', 'trial:gong -1']}}}}
  clock: {{{box(CLOCK)}, flags: {{console-command-repeat: ['1 say repeat %player%'], console-command-timer: ['2 say timer %player%']}}}}
  lost: {{{box(LOST)}, flags: {{teleport-on-entry: {place(5.5, "gone")}}}}}
"""


class Ways(Trial):
    """What happens on the way into regions, out of them and inside."""

    def run(self):
        self.server = self.new_server(self.wasm, trial="-ways")
        self.config = next((self.server.folder / "plugins").rglob("config.toml"))
        self.server.stop()
        self.config.write_text(SETTINGS)
        world = self.config.parent / "worlds/world"
        world.mkdir(parents=True, exist_ok=True)
        (world / "regions.yml").write_text(WAYS)
        self.server = self.new_server(self.wasm, again=True, trial="-ways")
        wrong = [line for line in self.server.lines if "regions.yml:" in line]
        self.check(not wrong, f"all values are read: {wrong}")
        self.server.ask(f"forceload add 0 0 {LOST + 19} 19", "force loaded")
        while not self.is_so(f"if loaded {LOST + 19} 0 19"):
            time.sleep(0.1)
        self.ben = self.new_player(self.server, "Ben")
        self.out()
        self.commands()
        self.circle()
        self.jail()
        self.shut()
        self.lost()
        self.sounds()
        self.clock()
        self.respawns()
        self.joins()
        self.at_rest(world / "regions.yml", ("Appear", "Respawn", "Moved", "Arrive"))
        self.server.stop()
        if self.failed:
            raise SystemExit(f"{len(self.failed)} of the extra flags: {self.failed}")

    def out(self, x=OPEN + 5.5):
        self.ben.go(x, Y, 5.5)
        self.ben.settle()

    def x(self):
        return float(self.server.ask("data get entity Ben Pos[0]", "entity data: ").rsplit(" ", 1)[1].rstrip("d"))

    def arrives(self, x, seconds=5):
        """Whether Ben gets there and stays."""
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            if abs(self.x() - x) < 0.5:
                time.sleep(0.4)
                return abs(self.x() - x) < 0.5
        return False

    def says(self, do, *words):
        """How often the log has each of these after something was done."""
        start = len(self.server.lines)
        do()
        # Commands run in the next ticks.
        self.server.ask("tick query", "[Pp]ercentiles")
        time.sleep(0.3)
        lines = self.server.lines[start:]
        return [sum(word in line for line in lines) for word in words]

    def commands(self):
        # The UUID of a player in offline mode comes from the name.
        words = ("* Ben comes in", "[Server] Ben is in", "[Server] e2d7ad0d-1e98-3cb0-a453-a103a2496232 as well", "* Ben goes out", "[Server] Ben is out")
        goes = lambda x: self.says(lambda: self.out(x + 0.5), *words)
        done = [goes(x) for x in (SHOP + 1, SHOP + 2, SHOP + 5, SHOP + 1, OPEN)]
        nothing = [0] * 5
        expected = [[1, 1, 1, 0, 0], nothing, nothing, nothing, [0, 0, 0, 1, 1]]
        self.check(done == expected, f"commands run on entering and leaving, each list once: {done}")
        self.server.ask("op Ben", "operator")
        done = goes(SHOP + 1), goes(OPEN)
        self.check(done == (nothing, nothing), f"but not with bypass: {done}")
        self.server.ask("deop Ben", "operator")

    def rides(self):
        # Without a vehicle the server would answer nothing.
        self.server.say("tag @e remove ridden")
        self.server.say("execute as Ben on vehicle run tag @s add ridden")
        return self.is_so("if entity @e[tag=ridden]")

    def circle(self):
        start = len(self.ben.heard)
        self.out(HERE + 1.5)
        is_there = self.arrives(HERE + 5.5)
        greeted = [text for text in self.ben.heard[start:] if text in ("chat Here", "chat There")]
        self.check(is_there and greeted == ["chat Here", "chat There", "chat Here"], f"a circle of teleport-on-entry ends: {self.x()}, {greeted}")
        self.out(HERE - 3.5)
        boat = self.summon(f"oak_boat {HERE - 1.5} {Y} 5.5")
        self.ben.do(f"touch main {boat}")
        did_ride = self.rides()
        for step in range(1, 8):
            self.ben.do(f"drive {HERE - 1.5 + step * 0.4} {Y} 5.5")
        is_there = self.arrives(HERE + 5.5)
        self.check(did_ride and is_there and not self.rides(), f"riders get off first: {did_ride}, {self.x()}")
        self.server.say("kill @e[type=oak_boat]")

    def jail(self):
        self.out(JAIL + 8.6)
        self.ben.do("walk 0.3 0 5")
        self.check(self.arrives(JAIL + 5.5), f"teleport-on-exit brings back who walks out: {self.x()}")
        self.out()
        self.check(self.arrives(OPEN + 5.5), "but not who is teleported")
        self.reload("extra-flags.teleport-on-exit-ignores-teleports = false\n")
        self.out(JAIL + 5.5)
        self.out()
        self.check(self.arrives(JAIL + 5.5), "unless a setting says so")
        self.reload()
        self.out()

    def shut(self):
        start = len(self.ben.heard)
        self.out(HOP + 1.5)
        is_there = self.arrives(HOP + 1.5)
        told = [text for text in self.ben.heard[start:] if "Protected!" in text]
        self.check(is_there and len(told) == 1, f"who may not enter the target stays and is told: {self.x()}, {told}")

    def lost(self):
        def twice():
            self.out(LOST + 5.5)
            self.out()
            self.out(LOST + 5.5)

        done = self.says(twice, "leads to the world gone")
        self.check(done == [1] and self.arrives(LOST + 5.5), f"a world that is gone is named once: {done}")

    def sounds(self):
        self.out()
        start = len(self.ben.heard)
        self.out(MUSIC + 5.5)
        time.sleep(1.8)
        heard = self.ben.heard[start:]
        bells, gongs = heard.count("sound trial:bell"), heard.count("sound trial:gong")
        self.check(bells >= 3 and gongs == 1, f"play-sounds: {bells} bells, {gongs} gong")
        start = len(self.ben.heard)
        self.out()
        self.ben.wait_for("hush", start)
        start = len(self.ben.heard)
        time.sleep(1)
        rest = [text for text in self.ben.heard[start:] if text.startswith("sound trial")]
        self.check(not rest, f"and nothing outside: {rest}")
        self.server.ask("rg flag -w world music play-sounds -g members", "is now")

    def clock(self):
        stays = lambda: (self.out(CLOCK + 5.5), time.sleep(3.6))
        words = ("[Server] repeat Ben", "[Server] timer Ben")
        done = self.says(stays, *words)
        self.check(done == [0, 0], f"repeated commands are switched off by default: {done}")
        self.out()
        self.reload("extra-flags.switched-off = []\n")
        repeats, timers = self.says(stays, *words)
        self.check(repeats >= 2 and timers >= 1 and repeats > timers, f"commands repeat inside: {repeats}, {timers}")
        self.out()
        done = self.says(lambda: time.sleep(2.2), *words)
        self.check(done == [0, 0], f"and not outside: {done}")
        # The second one would come every two seconds, but begins afresh each time.
        self.out(CLOCK + 5.5)
        time.sleep(1)
        self.out()
        done = self.says(lambda: (self.out(CLOCK + 5.5), time.sleep(0.5)), *words)
        self.check(done[1] == 0, f"console-command-timer begins afresh: {done}")
        self.out()
        self.reload()

    def dies(self):
        self.out(PIT + 5.5)
        self.server.ask("kill Ben", "Killed")
        time.sleep(0.3)
        self.ben.do("respawn")

    def respawns(self):
        self.dies()
        self.check(self.arrives(OPEN + 5.5), f"respawn-location: {self.x()}")
        self.server.ask(f"rg flag -w world pit spawn -g all {SAFE + 5.5},{Y},5.5", "is now")
        self.dies()
        self.check(self.arrives(SAFE + 5.5), f"spawn comes first: {self.x()}")

    def joins(self):
        def again():
            self.out(LOBBY + 5.5)
            self.ben.leave()
            self.server.wait_for("Ben lost connection", 10)
            self.ben = self.new_player(self.server, "Ben")

        done = self.says(again, "welcome")
        self.check(self.arrives(WELCOME + 5.5) and done == [0], f"join-location, without the commands there: {self.x()}, {done}")
