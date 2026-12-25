"""The extra flags of docs/extra-flags.md. Part of `server.py test`, on servers of its own: `Trial` has
the switches, each once where it is deny and once in the open, `Ways` commands, teleports and sounds, `Doors`
who may enter, `Felt` flying, speeds and effects, `Lists` the blocks and mobs a list names,
`Items` dropping, picking up, using, throwing and crafting.
"""

import re
import time

from trial_neighbour import install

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


ROOKIE, VETERAN, OWNERS, GHOST, VIP, BANNED, DUO, FULL, BOTH = range(100, 280, 20)
DOORS = f"""regions:
  veteran: {{{box(VETERAN)}, flags: {{entry-min-level: 5 XP}}}}
  rookie: {{{box(ROOKIE)}, flags: {{entry-max-level: 5 XP, entry-deny-message: 'Only for beginners'}}}}
  owners: {{{box(OWNERS)}, flags: {{entry-min-level: '1 %soulguard_region_count%'}}}}
  ghost: {{{box(GHOST)}, flags: {{entry-max-level: '9 %nobody_says_this%'}}}}
  vip: {{{box(VIP)}, flags: {{entry-permission: trial.vip}}}}
  banned: {{{box(BANNED)}, flags: {{entry-deny-permission: trial.bad}}}}
  both: {{{box(BOTH)}, flags: {{entry-permission: trial.vip, entry-deny-permission: trial.bad}}}}
  duo: {{{box(DUO)}, flags: {{player-count-limit: '1'}}}}
  full: {{{box(FULL)}, members: {{players: [ben]}}, flags: {{player-count-limit: '0'}}}}
"""
COUNT = "%soulguard_players_in_region_duo%"
IS_FULL = "This place is full: no more than 1 players may be here."


class Doors(Ways):
    """Who may enter."""

    def run(self):
        self.server = self.new_server(self.wasm, trial="-doors")
        plugins = self.server.folder / "plugins"
        self.config = next(plugins.rglob("config.toml"))
        self.server.stop()
        install(plugins)
        self.config.write_text(SETTINGS)
        world = self.config.parent / "worlds/world"
        world.mkdir(parents=True, exist_ok=True)
        (world / "regions.yml").write_text(DOORS)
        self.server = self.new_server(self.wasm, again=True, trial="-doors")
        wrong = [line for line in self.server.lines if "regions.yml:" in line]
        self.check(not wrong, f"all values are read: {wrong}")
        self.server.ask(f"forceload add 0 0 {BOTH + 19} 19", "force loaded")
        while not self.is_so(f"if loaded {BOTH + 19} 0 19"):
            time.sleep(0.1)
        self.ben, self.anna = self.new_player(self.server, "Ben"), self.new_player(self.server, "Anna")
        self.levels()
        self.inside()
        self.other_ways()
        self.placeholders()
        self.permissions()
        self.limit()
        self.at_once()
        self.cancelled()
        self.joins()
        self.at_rest(world / "regions.yml", ("Step", "Teleport", "Ride", "Moved", "Arrive"))
        self.server.stop()
        if self.failed:
            raise SystemExit(f"{len(self.failed)} of the extra flags: {self.failed}")

    def ask(self, line):
        """What another plugin gets to know."""
        return self.server.ask(f"neighbour {line}", "neighbour:").split("neighbour:", 1)[1].strip()

    def x(self, player=None):
        name = (player or self.ben).name
        return float(self.server.ask(f"data get entity {name} Pos[0]", "entity data: ").rsplit(" ", 1)[1].rstrip("d"))

    def level(self, level):
        self.server.ask(f"xp set Ben {level} levels", "experience levels")

    def walks(self, dx, player=None):
        """What somebody reads who walks so far, each line once, and where they are then."""
        player = player or self.ben
        start = len(player.heard)
        player.send(f"walk {0.25 if dx > 0 else -0.25} 0 {round(abs(dx) / 0.25)}")
        player.wait_for("walked", start)
        player.settle()
        time.sleep(0.1)
        told = dict.fromkeys(text[5:].removeprefix("Protected! ") for text in player.heard[start:] if text.startswith("chat ") and "chat.type" not in text)
        return list(told), self.x(player)

    def comes(self, x):
        """What Ben reads who walks into the region at x, and whether they are inside."""
        self.out(x - 1.5)
        told, at = self.walks(3)
        return told, at > x

    def levels(self):
        done = []
        for level in (4, 5, 6):
            self.level(level)
            done.append((self.comes(VETERAN), self.comes(ROOKIE)))
        comes_in, stays = ([], True), (["Only for beginners"], False)
        few = (["You need level 5 to enter this place, and you have level 4."], False)
        self.check(done == [(few, comes_in), (comes_in, comes_in), (comes_in, stays)], f"levels: {done}")
        self.server.ask("rg flag -w world rookie entry-deny-message", "is no longer set")
        told, _ = self.comes(ROOKIE)
        self.check(told == ["You may enter this place only up to level 5, and you have level 6."], f"and what is told: {told}")
        self.server.ask("op Ben", "operator")
        self.check(self.comes(ROOKIE) == comes_in, "nobody holds up who has the bypass")
        self.server.ask("deop Ben", "operator")

    def inside(self):
        self.level(5)
        self.out(VETERAN + 5.5)
        self.level(4)
        told, x = self.walks(3)
        self.check(len(told) == 1 and VETERAN + 5 < x < VETERAN + 6.5, f"who loses the level inside comes no deeper: {told}, {x}")
        self.level(5)
        self.out(VETERAN + 0.5)
        self.level(4)
        told, x = self.walks(-3)
        self.check(not told and x < VETERAN, f"but out: {told}, {x}")

    def jumps(self, x):
        """What Ben reads who is teleported there, and whether they are there."""
        self.out()
        start = len(self.ben.heard)
        self.server.say(f"tp Ben {x + 5.5} {Y} 5.5")
        time.sleep(0.4)
        told = [text[5:] for text in self.ben.heard[start:] if text.startswith("chat ") and "chat.type" not in text]
        return len(told), abs(self.x() - x - 5.5) < 0.5

    def rides(self, x):
        """Whether Ben gets in with a boat."""
        self.out(x - 3.5)
        # Until then others can come into view.
        time.sleep(0.4)
        start = len(self.ben.heard)
        self.server.ask(f"summon oak_boat {x - 1.5} {Y} 5.5", "Summoned")
        self.ben.do(f"touch main {self.ben.wait_for('being', start).split()[0]}")
        does_ride = self.is_so("as Ben on vehicle if entity @s[type=oak_boat]")
        for step in range(1, 11):
            self.ben.do(f"drive {x - 1.5 + step * 0.4} {Y} 5.5")
        is_inside = self.x() > x
        self.server.say("kill @e[type=oak_boat]")
        self.out()
        return does_ride, is_inside

    def other_ways(self):
        self.level(4)
        done = self.jumps(VETERAN), self.rides(VETERAN)
        self.check(done == ((1, False), (True, False)), f"nor by teleport or boat: {done}")
        self.level(5)
        done = self.jumps(VETERAN), self.rides(VETERAN)
        self.check(done == ((0, True), (True, True)), f"with the level both work: {done}")

    def placeholders(self):
        few = (["You need at least 1 to enter this place, and you have 0."], False)
        done = self.comes(OWNERS)
        self.check(done == few, f"a placeholder counts instead of the level: {done}")
        self.server.ask("rg addowner -w world full Ben", "full")
        # The answer counts for a second.
        time.sleep(1.1)
        done = self.comes(OWNERS)
        self.check(done == ([], True), f"and is asked again: {done}")
        start = len(self.server.lines)
        done = self.comes(GHOST), self.comes(GHOST)
        unknown = (["It cannot be said right now whether you may enter this place."], False)
        named = [line for line in self.server.lines[start:] if "%nobody_says_this%" in line]
        self.check(done == (unknown, unknown) and len(named) == 1, f"one nobody answers refuses and is named once: {done}, {named}")
        self.server.ask("rg flag -w world ghost entry-max-level 9 %neighbour_nine%", "is now")
        done = self.comes(GHOST)
        self.check(done == ([], True), f"other plugins can say the number: {done}")

    def permissions(self):
        lacks = (["You need the permission trial.vip to enter this place."], False)
        has = (["With the permission trial.bad you may not enter this place."], False)
        comes_in = ([], True)
        done = [self.comes(x) for x in (VIP, BANNED, BOTH)]
        self.check(done == [lacks, comes_in, lacks], f"without permissions: {done}")
        answers = [self.ask(f"may Ben enter {x + 5} {Y} 5") for x in (VIP, BANNED)]
        self.check(answers == ["false", "true"], f"other plugins get the same answer: {answers}")
        self.ask("grant Ben trial.bad")
        done = [self.comes(x) for x in (VIP, BANNED, BOTH)]
        self.check(done == [lacks, has, lacks], f"with the one that keeps out: {done}")
        self.ask("grant Ben trial.vip")
        done = [self.comes(x) for x in (VIP, BANNED, BOTH)]
        self.check(done == [comes_in, has, comes_in], f"with both only the one that lets in counts: {done}")

    def limit(self):
        self.out()
        self.anna.go(OPEN + 5.5, Y, 5.5)
        counts = [self.ask(f"read Ben {COUNT}")]
        done = [self.comes(DUO)]
        counts.append(self.ask(f"read Anna {COUNT}"))
        self.anna.go(DUO - 1.5, Y, 5.5)
        done.append(self.walks(3, self.anna)[0])
        done.append(self.walks(1))
        self.out()
        counts.append(self.ask(f"read Ben {COUNT}"))
        done.append(self.walks(3, self.anna)[0])
        done.append(self.jumps(DUO))
        x = DUO + 1.5
        expected = [([], True), [IS_FULL], ([], x + 1), [], (1, False)]
        self.check(done == expected, f"player-count-limit: {done}")
        self.check(counts == ["0", "1", "0"], f"and the placeholder: {counts}")
        self.check(self.comes(FULL) == ([], True), "0 is no limit")
        self.out()
        self.anna.go(OPEN + 5.5, Y, 5.5)

    def are_in(self):
        return sum(self.x(player) > DUO for player in (self.ben, self.anna))

    def at_once(self):
        found = []
        for _ in range(5):
            self.server.say(f"execute as @a run tp @s {DUO + 5.5} {Y} 5.5")
            time.sleep(0.4)
            found.append(self.are_in())
            self.server.say(f"tp @a {DUO - 1.5} {Y} 5.5")
            time.sleep(0.4)
            self.ben.settle(), self.anna.settle()
            starts = [(player, len(player.heard)) for player in (self.ben, self.anna)]
            for player, _ in starts:
                player.send("walk 0.25 0 12")
            for player, start in starts:
                player.wait_for("walked", start)
                player.settle()
            found.append(self.are_in())
            self.server.say(f"tp @a {OPEN + 5.5} {Y} 5.5")
            time.sleep(0.4)
        self.check(found == [1] * 10, f"of two at once only one comes in: {found}")

    def cancelled(self):
        self.ask("cancel soulguard:cross")
        _, is_inside = self.comes(DUO)
        self.ask("cancel nothing")
        self.anna.go(DUO - 1.5, Y, 5.5)
        told, x = self.walks(3, self.anna)
        self.check(not is_inside and not told and x > DUO, f"whom another plugin holds up takes no place: {is_inside}, {told}, {x}")
        self.anna.go(OPEN + 5.5, Y, 5.5)

    def joins(self):
        self.out(DUO + 5.5)
        self.ben.leave()
        self.server.wait_for("Ben lost connection", 10)
        self.anna.go(DUO + 2.5, Y, 5.5)
        self.ben = self.new_player(self.server, "Ben")
        count = self.ask(f"read Ben {COUNT}")
        self.check(count == "2" and self.x() > DUO, f"who joins inside is in, however many there are: {count}")
        self.out()
        told, is_inside = self.comes(DUO)
        self.check((told, is_inside) == ([IS_FULL], False), f"and counts like all others: {told}")


SKY, LAND, STAGE, FAST, WINGS, NET, BREW, DRY, ALL = range(100, 280, 20)
FELT = f"""regions:
  sky: {{{box(SKY)}, flags: {{fly: allow}}}}
  land: {{{box(LAND)}, flags: {{fly: deny}}}}
  stage: {{{box(STAGE)}, flags: {{fly: deny, game-mode: creative}}}}
  fast: {{{box(FAST)}, flags: {{walk-speed: 0.6, fly-speed: 5.0}}}}
  wings: {{{box(WINGS)}, flags: {{glide: FORCE}}}}
  net: {{{box(NET)}, flags: {{glide: deny}}}}
  brew: {{{box(BREW)}, flags: {{give-effects: ['minecraft:strength 1 false', 'minecraft:speed 0 true']}}}}
  dry: {{{box(DRY)}, flags: {{blocked-effects: ['minecraft:speed', 'minecraft:poison']}}}}
  all: {{{box(ALL)}, flags: {{fly: allow, walk-speed: 1.0, give-effects: ['minecraft:strength 0 false'], blocked-effects: ['minecraft:speed']}}}}
"""


class Felt(Ways):
    """What holds inside of regions, and that it goes back."""

    def run(self):
        self.server = self.new_server(self.wasm, trial="-felt")
        self.config = next((self.server.folder / "plugins").rglob("config.toml"))
        self.server.stop()
        self.config.write_text(SETTINGS)
        world = self.config.parent / "worlds/world"
        world.mkdir(parents=True, exist_ok=True)
        (world / "regions.yml").write_text(FELT)
        self.begin()
        wrong = [line for line in self.server.lines if "regions.yml:" in line]
        self.check(not wrong, f"all values are read: {wrong}")
        self.mode("survival")
        self.flight()
        self.speeds()
        self.gliding()
        self.given()
        self.blocked()
        self.dead()
        self.killed()
        self.without_plugin()
        self.at_rest(world / "regions.yml", ("Glide", "Status"))
        self.server.stop()
        if self.failed:
            raise SystemExit(f"{len(self.failed)} of the extra flags: {self.failed}")

    def begin(self):
        self.server = self.new_server(self.wasm, again=True, trial="-felt")
        self.server.ask(f"forceload add 0 0 {ALL + 19} 19", "force loaded|[Nn]o chunks")
        while not self.is_so(f"if loaded {ALL + 19} 0 19"):
            time.sleep(0.1)
        self.ben = self.new_player(self.server, "Ben")

    def has(self, *names):
        """Numbers of Ben's data, and of effects their level and ticks."""
        data = self.server.ask("data get entity Ben", "entity data: ")
        values = []
        for name in names:
            if name[0].isupper() or name in ("mayfly", "walkSpeed", "flySpeed"):
                found = re.search(rf"\b{name}: (-?[0-9.]+)", data)
                values.append(float(found[1]) if found else None)
                continue
            effect = re.search(rf'\{{[^{{}}]*id: "minecraft:{name}"[^{{}}]*\}}', data)
            number = lambda key: int((re.search(rf"\b{key}: (-?\d+)", effect[0]) or (0, 0))[1])
            values.append((number("amplifier"), number("duration")) if effect else None)
        return values

    def gets(self, what, names, is_right, seconds=5):
        """What Ben has comes a moment after the step, because it is noted down before."""
        end = time.monotonic() + seconds
        while not (is_there := is_right(*(now := self.has(*names)))) and time.monotonic() < end:
            time.sleep(0.05)
        self.check(is_there, f"{what}: {now}")

    def flies(self, what, can):
        self.gets(what, ["mayfly"], lambda now: now == can)

    def flight(self):
        for x, can, where in ((OPEN, 0, "outside"), (SKY, 1, "fly allow"), (OPEN, 0, "outside again")):
            self.out(x + 5.5)
            self.flies(f"{where} Ben can fly or not", can)
        self.mode("creative")
        self.out(LAND + 5.5)
        self.flies("fly deny holds in creative mode", 0)
        self.mode("spectator")
        self.flies("but not for spectators", 1)
        self.mode("creative")
        self.flies("a new game mode inside changes nothing", 0)
        self.out()
        self.flies("flight comes back outside", 1)
        self.mode("survival")
        self.out(STAGE + 5.5)
        self.check(self.becomes("if entity @a[name=Ben,gamemode=creative]"), "game-mode and fly together: Ben is in creative mode there")
        self.flies("without flying", 0)
        self.out()
        self.check(self.becomes("if entity @a[name=Ben,gamemode=survival]"), "and in survival mode outside")
        self.flies("without flying either", 0)
        self.server.ask("op Ben", "operator")
        self.out(SKY + 5.5)
        time.sleep(0.5)
        self.flies("fly does not hold with bypass", 0)
        self.server.ask("deop Ben", "operator")
        self.out()

    def speeds(self):
        names = ["walkSpeed", "flySpeed"]
        near = lambda *wanted: lambda *now: all(abs(a - b) < 0.001 for a, b in zip(now, wanted))
        self.out(FAST + 5.5)
        self.gets("walk-speed and fly-speed", names, near(0.3, 0.5))
        self.server.ask("rg flag -w world fast walk-speed -- -2", "is now|walk-speed")
        self.gets("a new value counts at once", names, near(-0.5, 0.5))
        self.out()
        self.gets("the game's speeds come back", names, near(0.1, 0.05))

    def glides(self, *lines):
        for line in lines:
            self.ben.do(line)
        time.sleep(0.4)
        return self.has("FallFlying")[0]

    def gliding(self):
        self.out(WINGS + 5.5)
        done = self.glides("fall 0"), self.glides("hover 2", "hover 2.5"), self.glides("fall 0")
        self.check(done == (0, 1, 0), f"glide force: only in the air: {done}")
        self.out()
        self.check(self.glides("hover 2", "hover 2.5") == 0, "and nobody glides without elytra outside")
        self.ben.do("fall 0")
        self.holds("elytra", "armor.chest")
        done = []
        for x in (OPEN, NET):
            self.out(x + 5.5)
            done.append(self.glides("hover 2", "hover 2.5", "glide"))
            if x == OPEN:
                self.server.say(f"tp Ben {NET + 5.5} {Y + 3} 5.5")
                time.sleep(0.5)
                done.append(self.has("FallFlying")[0])
        self.check(done == [1, 0, 0], f"glide deny: elytra work outside, end on the way in and do not open inside: {done}")
        self.ben.do("fall 0")
        self.holds("air", "armor.chest")
        self.out()

    def drinks(self, what, seconds=100, level=3):
        self.server.ask(f"effect give Ben {what} {seconds} {level}", "Applied|[Uu]nable")

    def given(self):
        both = ["strength", "speed"]
        is_given = lambda strength, speed: strength == (1, -1) and speed == (0, -1)
        self.drinks("speed")
        self.out(BREW + 5.5)
        self.gets("give-effects", both, is_given)
        self.out()
        self.gets("the earlier effect comes back", both, lambda strength, speed: not strength and speed and speed[0] == 3 and 1500 < speed[1] < 2000)
        self.out(BREW + 5.5)
        self.gets("again", both, is_given)
        self.server.ask("effect clear Ben", "no effects to remove")
        self.check(is_given(*self.has(*both)), "a command does not take them away inside")
        self.out()
        self.gets("but ends the earlier one", both, lambda *now: now == (None, None))

    def blocked(self):
        both = ["speed", "poison"]
        self.drinks("speed")
        self.out(DRY + 5.5)
        self.gets("blocked-effects", both, lambda *now: now == (None, None))
        self.drinks("poison", 60, 0)
        self.check(self.has(*both) == [None, None], "nor does one work that is given inside")
        self.drinks("haste", 60, 0)
        self.check(self.has("haste")[0] is not None, "others do")
        self.ben.leave()
        self.server.wait_for("Ben lost connection", 10)
        self.ben = self.new_player(self.server, "Ben")
        self.gets("the same after joining again", both, lambda *now: now == (None, None))
        self.out()
        self.gets("both are there outside", both, lambda speed, poison: speed and poison and speed[0] == 3 and poison[1] < 1200)
        self.server.ask("effect clear Ben", "Removed")

    def dead(self):
        self.server.ask(f"spawnpoint Ben {BREW + 5} {Y} 5", "spawn point")
        self.out(BREW + 5.5)
        self.gets("effects before death", ["strength"], lambda now: now == (1, -1))
        self.server.ask("kill Ben", "Killed")
        time.sleep(0.3)
        self.ben.do("respawn")
        self.gets("and after it", ["strength"], lambda now: now == (1, -1))
        self.out()

    HELD = ("mayfly", "walkSpeed", "strength", "speed")

    def holds_all(self):
        self.gets("all at once", self.HELD, lambda flies, walks, strength, speed: flies == 1 and walks == 0.5 and strength == (0, -1) and not speed)

    def is_free(self, what):
        self.out()
        self.gets(what, self.HELD, lambda flies, walks, strength, speed: flies == 0 and abs(walks - 0.1) < 0.001 and not strength and speed and speed[0] == 3)

    def crash(self):
        self.drinks("speed", 900)
        self.out(ALL + 5.5)
        self.holds_all()
        self.server.ask("save-all flush", "Saved")
        self.server.process.kill()
        self.server.process.wait(10)
        self.ben.process.kill()

    def killed(self):
        self.crash()
        self.begin()
        self.holds_all()
        self.is_free("after a crash everything comes back")

    def without_plugin(self):
        self.crash()
        plugin = next(path for path in (self.server.folder / "plugins").rglob("soulguard.*") if path.suffix in (".soul", ".wasm"))
        aside = self.server.folder / plugin.name
        plugin.rename(aside)
        self.begin()
        # The game itself gives flight by the game mode when somebody joins.
        self.gets("without the plugin Ben stays as they were", ["walkSpeed", "speed"], lambda walks, speed: walks == 0.5 and not speed)
        self.ben.leave()
        self.server.stop()
        aside.rename(plugin)
        self.begin()
        self.is_free("with the plugin again, too")


FOREST, MINE, EITHER, POND, ZOO, MEADOW = range(100, 220, 20)
LISTS = f"""regions:
  forest: {{{box(FOREST)}, flags: {{allow-block-break: ['OAK_LOG'], allow-block-place: ['TORCH', 'FIRE']}}}}
  mine: {{{box(MINE)}, members: {{players: [ben]}}, flags: {{deny-block-break: ['#minecraft:logs'], deny-block-place: ['TNT', 'FIRE', 'NO_SUCH_BLOCK']}}}}
  either: {{{box(EITHER)}, flags: {{allow-block-place: ['STONE'], deny-block-place: ['STONE']}}}}
  pond: {{{box(POND)}, members: {{players: [ben]}}, flags: {{deny-block-place: ['WATER_BUCKET'], deny-block-break: ['OAK_SLAB']}}}}
  zoo: {{{box(ZOO)}, flags: {{build: allow, deny-mobspawn: ['ALL_HOSTILE', 'COW']}}}}
  meadow: {{{box(MEADOW)}, flags: {{build: allow, deny-mobspawn: ['ALL_PEACEFUL']}}}}
"""
BREAK, PLACE = refusal("break blocks"), refusal("place blocks")


class Lists(Trial):
    """Blocks and mobs that a list names."""

    def run(self):
        self.server = self.new_server(self.wasm, trial="-lists")
        self.config = next((self.server.folder / "plugins").rglob("config.toml"))
        self.server.stop()
        self.config.write_text(SETTINGS)
        world = self.config.parent / "worlds/world"
        world.mkdir(parents=True, exist_ok=True)
        (world / "regions.yml").write_text(LISTS)
        self.server = self.new_server(self.wasm, again=True, trial="-lists")
        wrong = [line for line in self.server.lines if "regions.yml:" in line and "work from now on" not in line]
        self.check(len(wrong) == 1 and wrong[0].endswith("do nothing: NO_SUCH_BLOCK"), f"unknown names are named once: {wrong}")
        self.server.ask(f"forceload add 0 0 {MEADOW + 19} 19", "force loaded")
        while not self.is_so(f"if loaded {MEADOW + 19} 0 19"):
            time.sleep(0.1)
        self.ben = self.new_player(self.server, "Ben")
        self.breaking()
        self.placing()
        self.orders()
        self.water()
        self.mobs()
        self.typed()
        self.at_rest(world / "regions.yml", ("Break", "Place", "Bucket"))
        self.server.stop()
        if self.failed:
            raise SystemExit(f"{len(self.failed)} of the extra flags: {self.failed}")

    def breaks(self, x, block):
        """What Ben reads on breaking a block, and whether it is gone."""
        self.server.say(f"setblock {x + 5} {Y} 7 {block}")
        self.stand(x + 5.5)
        told, _ = self.told("break 0 0 2")
        gone = self.is_so(f"unless block {x + 5} {Y} 7 {block.split('[')[0]}")
        self.server.say(f"setblock {x + 5} {Y} 7 air")
        return told, gone

    def puts(self, x, item, block, face="against main 0 -1 2 1", before="air", up=0):
        """What Ben reads on placing something, and whether it is there."""
        self.server.say(f"setblock {x + 5} {Y + up} 7 {before}")
        self.holds(item)
        self.stand(x + 5.5)
        told, _ = self.told(face)
        there = self.is_so(f"if block {x + 5} {Y + up} 7 {block}")
        self.server.say(f"setblock {x + 5} {Y + up} 7 air")
        return told, there

    def breaking(self):
        done = [self.breaks(FOREST, block) for block in ("oak_log", "stone")]
        self.check(done == [([], True), ([BREAK], False)], f"allow-block-break: {done}")
        done = [self.breaks(MINE, block) for block in ("birch_log", "stone")]
        self.check(done == [([BREAK], False), ([], True)], f"deny-block-break with a tag, for members too: {done}")

    def placing(self):
        done = [self.puts(FOREST, item, item) for item in ("torch", "stone")]
        self.check(done == [([], True), ([PLACE], False)], f"allow-block-place: {done}")
        self.server.say(f"setblock {FOREST + 5} {Y} 8 stone")
        done = self.puts(FOREST, "torch", "wall_torch", "against main 0 0 3 2")
        self.server.say(f"setblock {FOREST + 5} {Y} 8 air")
        self.check(done == ([], True), f"a torch at a wall is one as well: {done}")
        done = [self.puts(MINE, item, item) for item in ("tnt", "torch")]
        self.check(done == [([PLACE], False), ([], True)], f"deny-block-place, for members too: {done}")
        done = [self.puts(x, "flint_and_steel", "fire") for x in (FOREST, MINE)]
        self.check(done[0] == ([], True) and len(done[1][0]) == 1 and not done[1][1], f"a fire is a block, too: {done}")

    def orders(self):
        done = [self.puts(EITHER, "stone", "stone")]
        self.reload('extra-flags.check-order = "deny-first"\n')
        done.append(self.puts(EITHER, "stone", "stone"))
        self.check(done == [([], True), ([PLACE], False)], f"check-order: {done}")
        self.reload("extra-flags.allow-block-place-needs-membership = true\n")
        done = [self.puts(FOREST, "torch", "torch")]
        self.server.ask("rg addmember -w world forest Ben", "forest")
        self.server.ask("rg flag -w world forest block-place deny", "is now")
        done += [self.puts(FOREST, item, item) for item in ("torch", "stone")]
        self.check(done == [([PLACE], False), ([], True), ([PLACE], False)], f"allow-block-place-needs-membership: {done}")
        self.reload()

    def water(self):
        dry, wet = "oak_slab[waterlogged=false]", "oak_slab[waterlogged=true]"

        def pours(x, look, *what):
            self.server.say(f"setblock {x + 5} {Y} 7 {what[1]}")
            self.holds(what[0])
            self.stand(x + 5.5, look="look 0 38")
            told, _ = self.told("use main")
            there = self.is_so(f"if block {x + 5} {Y} 7 {look}")
            self.server.say(f"setblock {x + 5} {Y} 7 air")
            self.server.say(f"fill {x} {Y} 0 {x + 9} {Y + 1} 19 air replace water")
            return told, there

        done = pours(POND, wet, "water_bucket", dry), pours(OPEN, wet, "water_bucket", dry)
        self.check(done == (([PLACE], False), ([], True)), f"no water from a bucket into a slab: {done}")
        done = pours(POND, dry, "bucket", wet), pours(OPEN, dry, "bucket", wet)
        self.check(done == (([BREAK], False), ([], True)), f"nor out of a slab nobody may break: {done}")
        self.server.ask("rg flag -w world pond deny-block-place oak_slab", "is now: OAK_SLAB")
        done = pours(POND, wet, "water_bucket", dry)
        self.check(done == ([PLACE], False), f"the slab the water goes into counts: {done}")
        self.reload('extra-flags.waterlogged-check = "liquid"\n')
        done = pours(POND, wet, "water_bucket", dry), pours(POND, dry, "bucket", wet)
        self.check(done == (([], True), ([], True)), f"unless only the water is asked: {done}")
        self.reload()

    def appears(self, x, being):
        self.server.say(f"summon {being} {x + 5.5} {Y} 8.5 {{NoAI:1b,Tags:[tried]}}")
        there = self.is_so(f"if entity @e[type={being},tag=tried]")
        self.server.say("kill @e[tag=tried]")
        return there

    def mobs(self):
        beings = ("zombie", "cow", "pig", "wolf", "armor_stand")
        done = [[self.appears(x, being) for being in beings] for x in (ZOO, MEADOW, OPEN)]
        # The game says of an armour stand that a command makes nothing a plugin could refuse as a being.
        self.check([one[:4] for one in done] == [[False, False, True, True], [True, False, False, True], [True] * 4], f"deny-mobspawn: {done}")
        self.holds("cow_spawn_egg")
        self.stand(ZOO + 5.5)
        self.ben.do("against main 0 -1 2 1")
        there = self.is_so(f"if entity @e[type=cow,x={ZOO},dx=9,y={Y},dy=5,z=0,dz=19]")
        self.check(not there, "nor out of an egg")

        def stands(x):
            self.holds("armor_stand")
            self.stand(x + 5.5)
            told, _ = self.told("against main 0 -1 2 1")
            there = self.is_so("if entity @e[type=armor_stand]")
            self.server.say("kill @e[type=armor_stand]")
            return len(told), there

        # Nobody can put one up where something lies, such as what the pigs left.
        self.server.say("kill @e[type=item]")
        done = stands(ZOO), stands(MEADOW)
        self.check(done == ((0, True), (1, False)), f"an armour stand is a peaceful being: {done}")

    def typed(self):
        flag = "rg flag -w world mine"
        self.server.ask(f"{flag} deny-block-place stone,no_such,#nothing", "does not know: NO_SUCH, #minecraft:nothing")
        self.server.ask(f"{flag} deny-mobspawn all_hostil", "does not know: ALL_HOSTIL")
        self.server.ask(f"{flag} deny-block-place minecraft:stone,#logs", r"is now: STONE,#minecraft:logs")
        done = self.puts(MINE, "stone", "stone")
        self.check(done == ([PLACE], False), f"a new list counts at once: {done}")
        self.server.ask(f"{flag} deny-block-place clear", "is no longer set")
        done = self.puts(MINE, "stone", "stone")
        self.check(done == ([], True), f"and is gone at once: {done}")


HOLD, KEEP, OFF, THROW, WORK, CRAFT, PEARL = range(100, 240, 20)
DISABLED = ("MACE", "FIREWORK_ROCKET", "WIND_CHARGE", "TOTEM_OF_UNDYING", "TRIDENT", "GOAT_HORN", "SPEAR")
THROWN = ("egg", "snowball", "ender_pearl", "experience_bottle")
BENCHES = ("anvil", "cartography_table", "crafting_table", "grindstone", "loom", "smithing_table", "stonecutter")
# Its owner may do no more than others.
ITEMS = f"""regions:
  hold: {{{box(HOLD)}, owners: {{players: [ben]}}, flags: {{build: allow, deny-item-drops: ['STICK', '#minecraft:planks']}}}}
  keep: {{{box(KEEP)}, flags: {{build: allow, deny-item-pickup: ['STICK', 'ARROW']}}}}
  off: {{{box(OFF)}, flags: {{build: allow, permit-completely: [{', '.join(DISABLED)}]}}}}
  throw: {{{box(THROW)}, flags: {{build: allow, disable-throw: [{', '.join(THROWN).upper()}]}}}}
  work: {{{box(WORK)}, flags: {{build: allow, permit-workbenches: ['ALL']}}}}
  craft: {{{box(CRAFT)}, flags: {{build: allow, inventory-craft: deny}}}}
  pearl: {{{box(PEARL)}, flags: {{build: allow, chambered-enderpearl: deny}}}}
"""
STRICT = "extra-flags.permit-workbenches-also-placing = true\nextra-flags.permit-all-includes-enderchest = true\n"
CRAFTED = [([], 3, 4), ([], 0, 16)]
STICKS = "{Item:{id:'minecraft:stick',count:3},PickupDelay:0s}"
# The hotbar in the menu of the own inventory, the field it is crafted from first, and what is crafted.
FIRST, FIELD, RESULT, OUTSIDE = 36, 1, 0, -999


class Items(Trial):
    """Items that lists name. Each refusal leaves as many as there were."""

    def run(self):
        self.server = self.new_server(self.wasm, trial="-items")
        self.config = next((self.server.folder / "plugins").rglob("config.toml"))
        self.server.stop()
        self.config.write_text(SETTINGS)
        world = self.config.parent / "worlds/world"
        world.mkdir(parents=True, exist_ok=True)
        (world / "regions.yml").write_text(ITEMS)
        self.server = self.new_server(self.wasm, again=True, trial="-items")
        wrong = [line for line in self.server.lines if "regions.yml:" in line and "work from now on" not in line]
        self.check(not wrong, f"everything is read, the old name of a flag, too: {wrong}")
        self.server.ask(f"forceload add 0 0 {PEARL + 19} 19", "force loaded")
        while not self.is_so(f"if loaded {PEARL + 19} 0 19"):
            time.sleep(0.1)
        self.server.say("gamerule keep_inventory true")
        # Dying beings leave items behind.
        self.server.ask("gamerule spawn_mobs false", "spawn_mobs")
        self.ben = self.new_player(self.server, "Ben")
        self.mode("survival")
        for part in (self.drops, self.picks_up, self.disabled, self.hits, self.tridents, self.riptides, self.boosts, self.totems, self.throws, self.benches, self.crafts, self.pearls, self.bypass, self.old_pearls, self.typed):
            self.server.say("clear Ben")
            self.server.say("kill @e[type=!player]")
            part()
        self.at_rest(world / "regions.yml", ("DropListed", "PickUpListed", "UseDisabled", "Throw", "OpenBench", "CraftInHand"))
        self.server.stop()
        if self.failed:
            raise SystemExit(f"{len(self.failed)} of the extra flags: {self.failed}")

    def count(self, item):
        """How many Ben has, those at the cursor and in the fields for crafting included."""
        answer = self.server.ask(f"clear Ben {item} 0", r"Found \d+ matching|No items were found")
        found = re.search(r"Found (\d+)", answer)
        return int(found[1]) if found else 0

    def lying(self, item):
        one = f"@e[type=item,nbt={{Item:{{id:'minecraft:{item}'}}}},limit=1]"
        answer = self.server.ask(f"data get entity {one} Item.count", r"entity data: \d+|No entity was found")
        found = re.search(r"data: (\d+)", answer)
        return int(found[1]) if found else 0

    def fill(self, first=0):
        """Stone in all slots from this one on."""
        for slot in range(first, 36):
            self.server.say(f"item replace entity Ben container.{slot} with stone 64")
        self.server.ask("item replace entity Ben weapon.offhand with stone 64", "Replaced")

    def drops(self):
        no = refusal("drop items")
        done = []
        for x in (HOLD, OPEN):
            self.stand(x + 5.5)
            self.holds("stick 5")
            done.append((self.told("drop")[0], self.count("stick"), self.lying("stick")))
            self.server.say("kill @e[type=item]")
        self.check(done == [([no], 5, 0), ([], 4, 1)], f"deny-item-drops: {done}")
        self.stand(HOLD + 5.5)
        self.holds("dirt 5")
        done = self.told("drop")[0], self.count("dirt"), self.lying("dirt")
        self.check(done == ([], 4, 1), f"others fall: {done}")
        self.server.say("kill @e[type=item]")
        self.holds("oak_planks 64")
        self.fill(1)
        done = self.told("drop")[0], self.count("oak_planks"), self.lying("oak_planks")
        self.check(done == ([no], 64, 0), f"with a full inventory, by a tag: {done}")
        self.ben.do(f"pick {FIRST}")
        done = self.told(f"pick {OUTSIDE}")[0], self.count("oak_planks"), self.lying("oak_planks")
        self.check(done == ([no], 64, 0), f"from the cursor: {done}")
        self.ben.do(f"pick {FIRST}")
        self.holds("stone 64")
        told, has, lies = self.told(f"pick {OUTSIDE}")[0], self.count("oak_planks"), self.lying("oak_planks")
        self.check(told == [no] and has + lies == 64, f"what has no room is neither lost nor doubled: {told}, {has} and {lies}")

    def takes(self, x, what, item, data, seconds):
        self.server.say("clear Ben")
        self.stand(x + 5.5)
        self.server.say(f"summon {what} {x + 5.5} {Y} 5.5 {data}")
        end = time.monotonic() + seconds
        while time.monotonic() < end and not self.count(item):
            pass
        there = bool(self.lying(item)) if what == "item" else self.is_so(f"if entity @e[type={what}]")
        self.server.say(f"kill @e[type={what}]")
        return self.count(item), there

    def picks_up(self):
        def takes(x, *what):
            return self.takes(x, *what, 1.5 if x == KEEP else 10)

        done = takes(KEEP, "item", "stick", STICKS), takes(OPEN, "item", "stick", STICKS)
        self.check(done == ((0, True), (3, False)), f"deny-item-pickup: {done}")
        arrow = "{pickup:1b,item:{id:'minecraft:arrow',count:1}}"
        done = takes(KEEP, "arrow", "arrow", arrow), takes(OPEN, "arrow", "arrow", arrow)
        self.check(done == ((0, True), (1, False)), f"arrows as well: {done}")

        def crowded(x, has):
            """How many sticks he has and how many still lie there, with stone in all other slots."""
            self.fill()
            self.holds(has)
            self.stand(x + 5.5)
            self.server.say(f"summon item {x + 5.5} {Y} 5.5 {STICKS}")
            end = time.monotonic() + (10 if (x, has) == (OPEN, "stick 62") else 1.5)
            while time.monotonic() < end and self.count("stick") != 64:
                pass
            done = self.count("stick"), self.lying("stick")
            self.server.say("kill @e[type=item]")
            return done

        done = [crowded(x, has) for x in (KEEP, OPEN) for has in ("stick 62", "stone 64")]
        self.check(done == [(62, 3), (0, 3), (64, 1), (0, 3)], f"with room for two of three and for none: {done}")

    def uses(self, x, item, line="use main"):
        self.stand(x + 5.5)
        self.holds(f"{item} 5")
        told = self.told(line)[0], self.count(item)
        self.server.say("kill @e[type=!player]")
        return told

    def disabled(self):
        no = refusal("use that")
        done = [self.uses(x, "wind_charge") for x in (OFF, OPEN)]
        self.check(done == [([no], 5), ([], 4)], f"disable-completely: {done}")
        done = [self.uses(x, "firework_rocket", "click main 0 -1 2") for x in (OFF, OPEN)]
        self.check(done == [([no], 5), ([], 4)], f"a rocket: {done}")
        for item in ("goat_horn[instrument='minecraft:ponder_goat_horn']", "iron_spear"):
            done = []
            for x in (OFF, OPEN):
                self.stand(x + 5.5)
                self.holds(item)
                done.append(self.told("use main")[0])
            self.check(done == [[no], []], f"{item.split('[')[0]}: {done}")
        self.server.say(f"setblock {OFF + 5} {Y} 7 chest")
        self.stand(OFF + 5.5)
        self.holds("mace")
        done = self.told("click main 0 0 2")
        self.check(done == ([], True), f"a click with it still opens a chest: {done}")
        self.ben.do("close")
        self.server.say(f"setblock {OFF + 5} {Y} 7 air")

    def hits(self):
        for item in ("mace", "stick"):
            done = []
            for x in (OFF, OPEN):
                self.stand(x + 5.5)
                self.holds(item)
                cow = self.summon(f"cow {x + 5.5} {Y} 7", "NoAI:1b,Tags:[tried]")
                told = self.told(f"hit {cow}")[0]
                # Others appear by themselves.
                done.append((told, self.is_so("if entity @e[tag=tried,nbt={Health:10f}]")))
                self.server.say("kill @e[tag=tried]")
            wanted = ([], False) if item == "stick" else ([refusal("use that")], True)
            self.check(done == [wanted, ([], False)], f"a hit with {item}: {done}")
        done = []
        for x in (OFF, OPEN):
            self.stand(x + 5.5, look="look 0 20")
            self.holds("iron_spear[enchantments={lunge:3}]")
            self.summon(f"cow {x + 5.5} {Y} 9", "NoAI:1b,Tags:[tried]")
            # It has to be drawn back first.
            time.sleep(1.5)
            told = self.told("jab")[0]
            is_unhurt = self.is_so("if entity @e[tag=tried,nbt={Health:10f}]")
            # The leap wears it, too.
            done.append((told, is_unhurt, self.is_so("if items entity Ben weapon.mainhand iron_spear[damage=0]")))
            self.server.say("kill @e[tag=tried]")
        self.check(done == [([refusal("use that")], True, True), ([], False, False)], f"the jab of a spear: {done}")

    def tridents(self):
        def throws(begin, end):
            self.stand(begin + 5.5, look="look 0 0")
            self.holds("trident")
            told = self.told("use main")[0]
            time.sleep(0.8)
            if begin != end:
                self.stand(end + 5.5, look="look 0 0")
            told += self.told("release")[0]
            done = told, self.count("trident"), self.is_so("if entity @e[type=trident]")
            self.server.say("kill @e[type=trident]")
            return done

        done = throws(OFF, OFF), throws(OPEN, OPEN)
        self.check(done == (([refusal("use that")], 1, False), ([], 0, True)), f"a trident: {done}")
        # The use has ended on the way, so there is nothing to refuse any more.
        done = throws(OPEN, OFF)
        self.check(done == ([], 1, False), f"one that was drawn outside: {done}")

    def riptides(self):
        # In rain such a trident launches whoever lets go of it. The client does that by itself; on
        # the server its wear shows it.
        self.server.say("weather rain")
        time.sleep(3)

        def launches(begin, end):
            self.stand(begin + 5.5)
            self.holds("trident[enchantments={riptide:3}]")
            start = len(self.ben.heard)
            told = self.told("use main")[0]
            if begin == OFF:
                self.check("idle" in self.ben.heard[start:], "a refused trident does not stay drawn on the client")
            time.sleep(0.8)
            if begin != end:
                self.stand(end + 5.5)
            told += self.told("release")[0]
            return told, self.is_so("if items entity Ben weapon.mainhand trident[damage=1]"), self.count("trident")

        done = launches(OPEN, OPEN), launches(OFF, OFF), launches(OPEN, OFF)
        wanted = ([], True, 1), ([refusal("use that")], False, 1), ([], False, 1)
        self.check(done == wanted, f"riptide: {done}")
        self.server.say("weather clear")

    def boosts(self):
        done = []
        for x in (OFF, OPEN):
            self.stand(x + 5.5)
            self.holds("elytra", "armor.chest")
            self.holds("firework_rocket 5")
            for line in ("hover 2", "hover 2.5", "glide"):
                self.ben.do(line)
            glides = self.becomes("if entity @a[name=Ben,nbt={FallFlying:1b}]")
            told = self.told("use main")[0]
            done.append((glides, told, self.is_so("if entity @e[type=firework_rocket]"), self.count("firework_rocket")))
            self.ben.do("fall 0")
            self.holds("air", "armor.chest")
            self.server.say("kill @e[type=firework_rocket]")
        self.check(done == [(True, [refusal("use that")], False, 5), (True, [], True, 4)], f"a rocket while gliding: {done}")

    def totems(self):
        self.saves(OFF, False)
        self.saves(OPEN, True)

    def saves(self, x, saves):
        self.stand(x + 5.5)
        self.server.ask("item replace entity Ben weapon.offhand with totem_of_undying", "Replaced")
        start = len(self.ben.heard)
        self.server.say("damage Ben 100")
        self.ben.wait_for("health", start)
        lives = self.is_so("if entity @a[name=Ben,nbt=!{Health:0f}]")
        done = lives, self.count("totem_of_undying")
        self.check(done == (saves, 0 if saves else 1), f"a totem {'saves' if saves else 'does not'}: {done}")
        if not lives:
            start = len(self.ben.heard)
            self.ben.send("respawn")
            self.ben.wait_for("at", start)
        self.heal()

    def throws(self):
        no = refusal("throw that")
        for item in THROWN:
            done = [self.uses(x, item) for x in (THROW, OPEN)]
            self.check(done == [([no], 5), ([], 4)], f"disable-throw: {item}: {done}")
        self.stand(THROW + 5.5)
        self.holds("snowball 16")
        self.fill(1)
        done = self.told("use main")[0], self.count("snowball"), self.is_so("if entity @e[type=snowball]"), self.lying("snowball")
        self.check(done == ([no], 16, False, 0), f"with a full inventory: {done}")

    def opened(self, x, block):
        self.server.say(f"setblock {x + 5} {Y} 7 {block}")
        self.stand(x + 5.5)
        done = self.told("click main 0 0 2")
        self.ben.do("close")
        return done

    def puts(self, block):
        self.holds(f"{block} 5")
        self.stand(WORK + 5.5)
        told = self.told("against main 0 -1 2 1")[0]
        there = self.is_so(f"if block {WORK + 5} {Y} 7 {block}")
        self.server.say(f"setblock {WORK + 5} {Y} 7 air")
        return told, there, self.count(block)

    def benches(self):
        no = refusal("use this workstation"), refusal("open ender chests")
        done = {block: self.opened(WORK, block) for block in BENCHES}
        self.check(all(one == ([no[0]], False) for one in done.values()), f"permit-workbenches: {done}")
        done = {block: self.opened(OPEN, block) for block in BENCHES}
        self.check(all(one == ([], True) for one in done.values()), f"not elsewhere: {done}")
        done = [self.opened(WORK, block) for block in ("ender_chest", "chest")]
        self.check(done == [([], True)] * 2, f"nor ender chests and chests: {done}")
        self.server.say(f"setblock {WORK + 5} {Y} 7 air")

        done = self.puts("loom")
        self.check(done == ([], True, 4), f"they can be placed: {done}")
        self.reload(STRICT)
        done = [self.puts(block) for block in ("loom", "ender_chest", "chest")]
        self.check(done == [([PLACE], False, 5)] * 2 + [([], True, 4)], f"unless a setting forbids it: {done}")
        done = self.opened(WORK, "ender_chest")
        self.check(done == ([no[1]], False), f"ender chests with their setting: {done}")
        self.server.say(f"setblock {WORK + 5} {Y} 7 air")
        self.server.say(f"setblock {OPEN + 5} {Y} 7 air")
        self.reload()

    def crafted(self, x):
        """What he reads, the logs and the planks he has after one click on the result and after a quick one."""
        self.server.say("clear Ben")
        self.stand(x + 5.5)
        self.holds("oak_log 4")
        self.fill(2)
        self.ben.do(f"pick {FIRST}")
        self.ben.do(f"pick {FIELD}")
        return [(self.told(line)[0], self.count("oak_log"), self.count("oak_planks")) for line in (f"pick {RESULT}", f"take {RESULT}")]

    def crafts(self):
        no = refusal("craft in your inventory")
        for x in (CRAFT, OPEN):
            done = self.crafted(x)
            self.check(done == ([([no], 4, 0)] * 2 if x == CRAFT else CRAFTED), f"inventory-craft with a full inventory: {done}")
            self.ben.do("close")
            done = self.count("oak_log"), self.lying("oak_log")
            self.check(done == (4 if x == CRAFT else 0, 0), f"nothing is lost on closing it: {done}")

    def stays(self, go):
        self.stand(OPEN + 5.5, look="look 0 -90")
        self.holds("ender_pearl 2")
        self.ben.do("use main")
        flies = self.is_so("if entity @e[type=ender_pearl,tag=!other]")
        go()
        time.sleep(0.2)
        there = self.is_so("if entity @e[type=ender_pearl,tag=!other]")
        self.server.say("kill @e[type=ender_pearl,tag=!other]")
        # The next one can be thrown a second later.
        time.sleep(1)
        return flies, there

    def pearls(self):
        self.server.say(f"summon ender_pearl {OPEN + 8} {Y + 9} 8.5 {{NoGravity:1b,Tags:[other]}}")
        done = self.stays(lambda: self.stand(PEARL + 5.5)), self.stays(lambda: self.stand(OPEN + 12.5))
        self.check(done == ((True, False), (True, True)), f"chambered-enderpearl: {done}")
        self.server.ask("rg flag -w world_nether __global__ chambered-enderpearl deny", "is now")

        def travels():
            start = len(self.ben.heard)
            self.server.say("execute in the_nether run tp Ben 5.5 140 5.5")
            self.ben.wait_for("at", start)

        done = self.stays(travels)
        self.check(done == (True, False), f"in another world as well: {done}")
        self.check(self.is_so("if entity @e[type=ender_pearl,tag=other]"), "those of others stay")
        self.server.ask("rg flag -w world_nether __global__ chambered-enderpearl clear", "is no longer set")
        start = len(self.ben.heard)
        self.server.say(f"execute in overworld run tp Ben {OPEN + 5.5} {Y} 5.5")
        self.ben.wait_for("at", start)

    def bypass(self):
        self.server.ask("op Ben", "operator")
        self.stand(HOLD + 5.5)
        self.holds("stick 5")
        done = self.told("drop")[0], self.count("stick"), self.lying("stick")
        self.check(done == ([], 4, 1), f"bypass: deny-item-drops: {done}")
        self.server.say("kill @e[type=item]")
        done = self.takes(KEEP, "item", "stick", STICKS, 10)
        self.check(done == (3, False), f"bypass: deny-item-pickup: {done}")
        done = self.uses(OFF, "wind_charge"), self.uses(THROW, "egg")
        self.check(done == (([], 4), ([], 4)), f"bypass: disable-completely and disable-throw: {done}")
        self.server.say("clear Ben")
        self.saves(OFF, True)
        self.reload(STRICT)
        done = self.puts("loom"), self.opened(WORK, "loom"), self.opened(WORK, "ender_chest")
        self.check(done == (([], True, 4), ([], True), ([], True)), f"bypass: permit-workbenches: {done}")
        self.server.say(f"setblock {WORK + 5} {Y} 7 air")
        self.reload()
        done = self.crafted(CRAFT)
        self.check(done == CRAFTED, f"bypass: inventory-craft: {done}")
        self.ben.do("close")
        done = self.stays(lambda: self.stand(PEARL + 5.5))
        self.check(done == (True, False), f"chambered-enderpearl holds with bypass, too: {done}")
        self.server.ask("deop Ben", "operator")

    def old_pearls(self):
        def there():
            return self.is_so("if entity @e[type=ender_pearl]")

        self.stand(OPEN + 5.5, look="look 0 -90")
        self.holds("ender_pearl 2")
        self.ben.do("use main")
        # It would land before the server is back.
        self.server.ask("data merge entity @e[type=ender_pearl,limit=1] {NoGravity:1b,Motion:[0d,0d,0d]}", "Modified")
        self.ben.leave()
        self.server.wait_for("Ben lost connection", 10)
        left = there()
        self.server.stop()
        self.server = self.new_server(self.wasm, again=True, trial="-items")
        self.ben = self.new_player(self.server, "Ben")
        done = [left, self.becomes("if entity @e[type=ender_pearl]")]
        for x in (OPEN + 12.5, PEARL + 5.5):
            self.stand(x)
            time.sleep(0.2)
            done.append(there())
        self.check(done == [False, True, True, False], f"a pearl from before a restart comes back with Ben and vanishes on the way in: {done}")
        self.check(self.count("ender_pearl") == 1, "and only the one he threw is used up")

    def typed(self):
        flag = "rg flag -w world hold"
        self.server.ask(f"{flag} deny-item-drops stick,no_such,#nothing", "does not know: NO_SUCH, #minecraft:nothing")
        self.server.ask(f"{flag} disable-throw stick", "needs one or more of these.*EXPERIENCE_BOTTLE")
        self.server.ask(f"{flag} disable-completely gold_spear", "does not know: GOLD_SPEAR")
        self.server.ask(f"{flag} disable-completely mace,Iron_Spear", "is now: MACE,IRON_SPEAR")
        self.server.ask("rg save -w world", "saved|written")
        text = (self.config.parent / "worlds/world/regions.yml").read_text()
        self.check("permit-completely" not in text and text.count("disable-completely") == 2, "the old name is written back as the new one")
