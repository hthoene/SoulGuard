"""What build permissions refuse and permit. Part of `server.py test`, on a server of its own.

The other plugin of scripts/tester gives and takes permissions.
"""

import re
import time

from fights import offline
from trial_neighbour import install

KEEP_SECONDS = 1.0
OFF = "refusals.repeat-after-ms = 0\n"
ON = f"""{OFF}build-permission-nodes.enable = true
build-permission-nodes.keep-answers-ms = {int(KEEP_SECONDS * 1000)}
"""
X, Y, Z = 5, -60, 5
THERE = f"{X} {Y} {Z + 2}"
CLICK, GROUND = "click main 0 0 2", "click main 0 -1 2"
AXE = "netherite_axe[enchantments={efficiency:255}]"
BEINGS = "@e[distance=..9,type=!player]"


def lacks(what, thing):
    return f"Protected! You have no permission to {what} this: {thing}."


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
        self.server = self.new_server(self.wasm, trial="-permits")
        plugins = self.server.folder / "plugins"
        self.config = next(plugins.rglob("config.toml"))
        self.server.stop()
        install(plugins)
        self.config.write_text(OFF)
        self.server = self.new_server(self.wasm, again=True, trial="-permits")
        self.server.ask("forceload add 0 0 15 15", "force loaded|No chunks")
        self.server.ask("op Anna", "operator")
        self.anna, self.ben = self.new_player(self.server, "Anna"), self.new_player(self.server, "Ben")
        for player, x in ((self.anna, X + 7), (self.ben, X)):
            self.server.ask(f"gamemode survival {player.name}", "game mode")
            player.go(x + 0.5, Y, Z + 0.5)
            player.do("look 0 45")
        self.switched_off()
        self.reload(ON)
        self.each_kind()
        self.kept()
        self.others()
        self.reload(ON + 'build-permission-nodes.deny-message = "&eNo, %name%: %what%"\n')
        self.holds("bricks")
        self.refused(GROUND, "No, Ben: Bricks")
        start = len(self.server.lines)
        self.reload(OFF)
        rest = self.server.wait_for(r"handlers that rest: \[.*Items", 10, start)
        self.check("Shared(Break)" in rest and "Shared(Hurt)" in rest, "switched off again all handlers rest")
        self.switched_off()
        self.server.stop()
        if self.failed:
            raise SystemExit(f"{len(self.failed)} of the build permissions: {self.failed}")

    def reload(self, settings):
        self.config.write_text(settings)
        self.server.ask("soulguard reload", r"Settings and texts are up to date")

    def is_so(self, condition):
        return "passed" in self.server.ask(f"execute positioned {THERE} {condition}", r"Test (passed|failed)")

    def around(self, *commands):
        for command in commands:
            self.server.say(f"execute positioned {THERE} run {command}")

    def holds(self, item, player="Ben"):
        self.server.ask(f"item replace entity {player} hotbar.0 with {item}", "Replaced")

    def grant(self, node, word="grant"):
        self.server.ask(f"neighbour {word} Ben {node}", f"neighbour: {re.escape(node)}")

    def told(self, line, player=None):
        # The game congratulates on the first bucket of lava and the like.
        return [text for text in (player or self.ben).told(line) if "advancement" not in text]

    def refused(self, line, wanted):
        told = self.told(line)
        self.check(told == [wanted], f"{line}: {told}")

    def switched_off(self):
        self.around("setblock ~ ~ ~ air")
        self.holds("stone")
        told = self.told(GROUND)
        self.check(told == [] and self.is_so("if block ~ ~ ~ stone"), f"switched off nobody needs one: {told}")
        self.around("setblock ~ ~ ~ air")

    def tries(self, name, before, item, line, after, needs):
        """`needs` are the permissions with what is said without them, in the order they are asked for."""
        self.around(f"kill {BEINGS}", "fill ~-2 ~ ~ ~2 ~2 ~2 air", *before)
        self.holds(item)
        if "being" in line:
            time.sleep(0.2)
            seen = [text for text in self.ben.heard if text.startswith("being ")]
            line = line.replace("being", seen[-1].split()[1])
        for node, wanted in needs:
            told = self.told(line)
            is_refused = wanted in told and not self.is_so(after)
            self.check(is_refused and len(set(told)) == 1, f"not {name} without {node}: {told}")
            self.grant(f"soulguard.build.{node}")
            # As long as the answer from before is kept.
            time.sleep(KEEP_SECONDS + 0.1)
        told = self.told(line)
        self.check(not told and self.is_so(after), f"{name} with it: {told}")

    def each_kind(self):
        place, remove, use, hurt = "place", "break", "use", "hurt"
        self.tries("place stone", [], "stone", GROUND, "if block ~ ~ ~ stone", [("block.place.stone", lacks(place, "Stone"))])
        # The other order of the words.
        self.tries("place dirt", [], "dirt", GROUND, "if block ~ ~ ~ dirt", [("block.dirt.place", lacks(place, "Dirt"))])
        log = ["setblock ~ ~ ~ oak_log[axis=x]"]
        self.tries("break a log", log, AXE, "break 0 0 2", "if block ~ ~ ~ air", [("block.remove.oak_log", lacks(remove, "Oak Log"))])
        lever = ["setblock ~ ~ ~ lever[face=floor]"]
        node = [("block.interact.lever", lacks(use, "Lever"))]
        self.tries("switch a lever", lever, "ender_pearl", CLICK, "if block ~ ~ ~ lever[powered=true]", node)
        pearl = [("item.use.ender_pearl", lacks(use, "Ender Pearl"))]
        self.tries("throw a pearl", [], "ender_pearl", "use main", "unless items entity Ben hotbar.0 *", pearl)
        self.ben.go(X + 0.5, Y, Z + 0.5)
        self.ben.do("look 0 45")
        lava = [("item.use.lava_bucket", lacks(use, "Lava Bucket")), ("block.place.lava", lacks(place, "Lava"))]
        self.tries("pour lava", [], "lava_bucket", "use main", "if block ~ ~ ~ lava", lava)
        fire = [("item.use.flint_and_steel", lacks(use, "Flint and Steel")), ("block.place.fire", lacks(place, "Fire"))]
        self.tries("light a fire", ["setblock ~ ~-1 ~ netherrack"], "flint_and_steel", GROUND, "if block ~ ~ ~ fire", fire)
        self.around("setblock ~ ~-1 ~ grass_block")
        camp = ["setblock ~ ~ ~ campfire[lit=false]"]
        needs = [("block.interact.campfire", lacks(use, "Campfire"))]
        self.tries("light a campfire", camp, "flint_and_steel", CLICK, "if block ~ ~ ~ campfire[lit=true]", needs)
        cow = "entity @e[type=cow,distance=..4]"
        egg = [("item.use.cow_spawn_egg", lacks(use, "Cow Spawn Egg")), ("entity.place.cow", lacks(place, "Cow"))]
        self.tries("let a cow out", [], "cow_spawn_egg", GROUND, f"if {cow}", egg)
        wounded = "unless entity @e[type=cow,distance=..4,nbt={Health:10f}]"
        summon = ["summon cow ~ ~ ~ {NoAI:1b,Silent:1b}"]
        self.tries("hit a cow", summon, "air", "hit being", wounded, [("entity.damage.cow", lacks(hurt, "Cow"))])
        milk = "if items entity Ben container.* milk_bucket"
        self.tries("milk a cow", summon, "bucket", "touch main being", milk, [("entity.interact.cow", lacks(use, "Cow"))])
        frame = "entity @e[type=item_frame,distance=..4]"
        needs = [("item.use.item_frame", lacks(use, "Item Frame")), ("entity.place.item_frame", lacks(place, "Item Frame"))]
        self.tries("hang a frame", [], "item_frame", GROUND, f"if {frame}", needs)
        hung = ["summon item_frame ~ ~ ~ {Facing:1b}"]
        needs = [("entity.remove.item_frame", lacks(remove, "Item Frame"))]
        self.tries("break a frame", hung, "air", "hit being", f"unless {frame}", needs)
        self.around(f"kill {BEINGS}", "setblock ~ ~ ~ air")

        # Hitting each other: the victim needs nothing.
        self.anna.go(X + 0.5, Y, Z + 2)
        time.sleep(0.2)
        self.holds("air")
        seen = [text.split()[1] for text in self.ben.heard if text.endswith(offline("Anna").hex)]
        self.refused(f"hit {seen[-1]}", lacks(hurt, "Player"))
        self.anna.go(X + 7.5, Y, Z + 0.5)
        self.anna.do("look 0 45")
        # An operator has all of them.
        self.holds("cobblestone", "Anna")
        told = self.told(GROUND, self.anna)
        self.check(told == [] and self.is_so("if block ~7 ~ ~ cobblestone"), f"Anna may do everything: {told}")
        self.server.say(f"setblock {X + 7} {Y} {Z + 2} air")

    def kept(self):
        """An answer counts for a while, but no longer, and `flushstates` forgets it."""
        self.around("setblock ~ ~ ~ air")
        self.holds("stone 64")
        self.told(GROUND)
        self.around("setblock ~ ~ ~ air")
        self.grant("soulguard.build.block.place.stone", "deny")
        time.sleep(KEEP_SECONDS + 0.1)
        self.refused(GROUND, lacks("place", "Stone"))
        self.grant("soulguard.build.block.place.stone")
        start = time.monotonic()
        told = self.told(GROUND)
        if time.monotonic() - start < KEEP_SECONDS / 2:
            self.check(told == [lacks("place", "Stone")], f"the answer is kept: {told}")
        self.server.ask("soulguard flushstates Ben", r"Ben")
        told = self.told(GROUND)
        self.check(told == [] and self.is_so("if block ~ ~ ~ stone"), f"until it is forgotten: {told}")

    def others(self):
        """Regions and the blacklist are asked before, and one refusal is enough."""
        self.around("setblock ~ ~ ~ air")
        self.holds("gold_block")
        blacklist = self.config.parent / "worlds/world/blacklist.txt"
        blacklist.parent.mkdir(parents=True, exist_ok=True)
        blacklist.write_text("[gold_block]\non-place=deny,tell\n")
        self.server.ask("soulguard reload", r"Settings and texts are up to date")
        self.refused(GROUND, "Protected! You may not place this here: Gold Block.")
        self.server.ask(f"rg define -w world -b {X - 2},{Y - 4},{Z},{X + 2},{Y + 4},{Z + 4} home", "home is a region now")
        self.refused(GROUND, "Protected! You are not allowed to place blocks here.")
        blacklist.unlink()
        self.server.ask("soulguard reload", r"Settings and texts are up to date")
        self.server.ask("rg addmember -w world home Ben", "Members added")
        self.refused(GROUND, lacks("place", "Gold Block"))
        self.around("setblock ~ ~ ~ gold_block")
        lines = self.server.ask("soulguard why -t Ben break", r"But Ben lacks the permission")
        self.check("soulguard.build.block.remove.gold_block" in lines, lines)
        self.around("setblock ~ ~ ~ air")
        self.server.ask("rg remove -w world home", "home is removed")
