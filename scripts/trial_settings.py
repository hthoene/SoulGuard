"""What the settings for whole worlds do. Part of `server.py test`, on a server of its own."""

import json
import re
import subprocess
import time

from project import ID, TARGET
from tricks.frame import as_nbt, offline

# Everything at once: none of them gets in the way of the others.
SETTINGS = """op-permissions = false
regions.disable-bypass-by-default = true
protection.item-durability = false
protection.disable-xp-orb-drops = true
security.deop-everyone-on-join = true
security.block-in-game-op-command = true
gameplay.block-potions = ["speed", "instant_damage", "no_such_effect"]
gameplay.disable-conduit-effects = true
default.pumpkin-scuba = true
default.disable-health-regain = true
crops.disable-creature-trampling = true
crops.disable-player-trampling = true
turtle-egg.disable-player-trampling = true
weather.prevent-lightning-strike-blocks = ["oak_log"]
weather.disable-lightning-strike-fire = true
weather.disable-thunderstorm = true
weather.always-raining = true
weather.disable-pig-zombification = true
weather.disable-villager-witchification = true
weather.disable-powered-creepers = true

[host-keys]
Kim = "secret.example.com"
"""
# To see that the same things happen without them.
OTHERWISE = """regions.disable-bypass-by-default = true
event-handling.break-hoppers-on-denied-move = false
"""
Y = -60
HOME = f"""regions:
  home: {{type: cuboid, min: {{x: 40, y: -64, z: 0}}, max: {{x: 49, y: 99, z: 9}}}}
"""
# Rain and thunder come and go within 100 ticks.
SKY_TICKS = 120
SKIES = {"clear": (False, False), "rain": (True, False), "thunder": (True, True)}
# Rain begins or ends, or it or thunder becomes stronger or weaker.
SKY_EVENTS = ("event 1 ", "event 2 ", "event 7 ", "event 8 ")


def weather_pack(folder):
    """A data pack with a predicate for each weather. Soulshale ignores true and false in those
    that stand in a command."""
    predicates = folder / "data/trial/predicate"
    predicates.mkdir(parents=True)
    meta = {"description": "Trial", "min_format": 100, "max_format": 9999}
    (folder / "pack.mcmeta").write_text(json.dumps({"pack": meta}))
    for sky, (rains, thunders) in SKIES.items():
        predicate = {"type": "minecraft:weather_check", "raining": rains, "thundering": thunders}
        (predicates / f"{sky}.json").write_text(json.dumps(predicate))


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
        self.server = self.new_server(self.wasm, trial="-settings")
        plugins = self.server.folder / "plugins"
        config = next(plugins.rglob("config.toml"))
        self.server.stop()
        weather_pack(self.server.folder / "world/datapacks/weather")

        nether = config.parent / "worlds/world_nether"
        for name in ("world", "world_nether"):
            folder = config.parent / "worlds" / name
            folder.mkdir(parents=True, exist_ok=True)
            (folder / "regions.yml").write_text(HOME)
        (nether / "config.toml").write_text("regions.enable = false\n")
        config.write_text(SETTINGS)
        if self.wasm:
            (plugins / "wasm/permissions.toml").write_text("")
        self.start()
        self.saw(r"config\.toml: This server has no effect minecraft:no_such_effect")
        self.saw(r"gameplay\.disable-conduit-effects does nothing yet")
        if self.wasm:
            self.saw(r"security\.deop-everyone-on-join needs the grant server\.access")
            self.saw(r"security\.block-in-game-op-command needs the grant commands\.watch")
            self.saw(r"other plugins that ask what is protected.*get no answer")
            self.server.stop()
            grants = f'[grants]\n{ID} = ["commands.watch", "server.access", "services.provide"]\n'
            (plugins / "wasm/permissions.toml").write_text(grants)
            self.start()
        self.without_regions(nether)
        self.access()
        self.life(True)
        self.experience(True)
        self.weather(True)
        self.server.stop()
        self.check((nether / "regions.yml").read_text() == HOME, "a file of regions that are off stays as it is")

        config.write_text(OTHERWISE)
        self.start()
        self.bypass()
        self.hopper()
        self.life(False)
        self.experience(False)
        self.weather(False)
        self.server.stop()
        if self.failed:
            raise SystemExit(f"{len(self.failed)} of the settings: {self.failed}")

    def start(self):
        self.server = self.new_server(self.wasm, again=True, trial="-settings")
        self.server.ask("forceload add 0 0 49 49", "force loaded|No chunks")
        while "failed" in self.server.ask("execute if loaded 49 0 49", r"Test (passed|failed)"):
            time.sleep(0.1)

    def saw(self, pattern):
        self.report("ok ", self.build, self.server.wait_for(pattern, 10))

    def is_so(self, condition):
        return "passed" in self.server.ask(f"execute {condition}", r"Test (passed|failed)")

    def data(self, what):
        return self.server.ask(f"data get {what}", "data:|Found no|No entity")

    def comes(self, condition, seconds=3):
        """Whether it becomes so within this time."""
        return self.until(lambda: self.is_so(condition), seconds)

    def until(self, holds, seconds=10):
        """Whether it holds within this time. Drinking alone takes 1.6 s, and longer on a busy machine."""
        until = time.monotonic() + seconds
        while time.monotonic() < until:
            if holds():
                return True
            time.sleep(0.1)
        return False

    def ops(self):
        path = self.server.folder / "ops.json"
        return [one["name"] for one in json.loads(path.read_text())] if path.exists() else []

    def gives(self, player, item, slot="hotbar.0"):
        self.server.ask(f"item replace entity {player.name} {slot} with {item}", "Replaced")

    def without_regions(self, nether):
        for line in ("load", "save", "define -g inn", "list"):
            answer = self.server.ask(f"rg {line} -w world_nether", "world_nether")
            self.check("regions.enable is off" in answer, f"/rg {line} without regions")
        self.saw(r"world is loaded\. Regions: 1\.")

    def access(self):
        # Told by the login, so there is no player yet.
        tester = [TARGET / "tester/debug/player", str(self.server.port), "Kim", "play.example.com"]
        refused = subprocess.run(tester, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=20)
        said = refused.stdout + refused.stderr
        self.check("You cannot join with this address." in said, f"Kim needs the right address: {said[-300:]!r}")
        self.saw(r"Kim was not let in")
        self.new_player(self.server, "Kim", "secret.example.com").leave()
        self.check(True, "Kim joins with it")

        self.server.ask("op Ben", "operator")
        ben = self.ben = self.new_player(self.server, "Ben")
        time.sleep(0.5)
        self.check("Ben" not in self.ops(), "Ben is no operator after joining")
        self.server.ask("op Ben", "operator")
        for line in ("/op Kim", "/minecraft:op Kim", "/execute run op Kim"):
            told = ben.told(line, answers=True)
            is_told = told == ["SoulGuard » Operators can only be made in the console here."]
            self.check(is_told and "Kim" not in self.ops(), f"nobody is made an operator by {line}: {told}")
        told = ben.told("/rg define -g inn", answers=True)
        self.check(len(told) >= 1 and "inn is a" not in told[0], f"an operator has no permissions of ours: {told}")
        told = ben.told("/rg remove home", answers=True)
        self.check(self.is_there("home"), f"nor those for a single region: {told}")
        self.breaks("an operator without permissions is held up", False)

    def is_there(self, region):
        return "Region " in self.server.ask(f"rg info -w world {region}", "Region |no region")

    def breaks(self, what, may):
        self.server.ask("setblock 42 -60 2 stone", "Changed|Could not")
        self.ben.go(40.5, Y, 2.5)
        self.ben.do("break 2 0 0")
        self.check(self.is_so("if block 42 -60 2 air") == may, what)

    def bypass(self):
        """What `disable-bypass-by-default` leaves to an operator."""
        self.server.ask("op Ben", "operator|already")
        self.ben = self.new_player(self.server, "Ben")
        self.check("Ben" in self.ops(), "Ben is an operator after joining")
        self.breaks("the bypass is off at first", False)
        self.ben.do("/rg bypass on")
        self.breaks("and can be switched on", True)

    def hopper(self):
        """One that is refused and stays waits as long as after an item it has moved."""
        self.server.ask("setblock 40 -60 5 chest", "Changed")
        self.server.ask(f"setblock 39 -60 5 hopper[facing=east]{{Items:[{{Slot:0b,id:'minecraft:stone',count:3}}]}}", "Changed")
        time.sleep(1)
        waits = [int(self.data("block 39 -60 5 TransferCooldown").rsplit(" ", 1)[1]) for _ in range(20)]
        kept = self.is_so("if data block 39 -60 5 Items[{count:3}]")
        self.check(kept and sum(wait > 0 for wait in waits) > 5, f"a refused hopper that stays keeps its items and waits: {waits}")

    def life(self, is_on):
        """Each time the same is done, and `is_on` says whether the settings are there."""
        server, ben = self.server, self.ben
        no = "" if is_on else "without settings: "
        server.ask("difficulty hard", "difficulty")
        server.say("effect clear Ben")
        ben.go(10.5, Y, 10.5)
        ben.do("look 0 45")
        server.ask("gamemode survival Ben", "game mode")
        has = lambda effect: effect in self.data("entity Ben active_effects")

        def told(line):
            heard = [text for text in ben.told(line) if "SoulGuard »" in text]
            wanted = ["SoulGuard » You are not allowed to use this potion in this world."] if is_on else []
            self.check(heard == wanted, f"{no}Ben is told: {heard}")

        potion = '{}[potion_contents={{potion:"{}"}}]'.format
        self.gives(ben, potion("potion", "night_vision"))
        ben.do("use main")
        self.check(self.until(lambda: has("night_vision")), f"{no}other potions work")
        self.gives(ben, potion("potion", "swiftness"))
        start = len(ben.heard)
        ben.do("use main")
        told_so = lambda: [text for text in ben.heard[start:] if "use this potion" in text]
        self.until(lambda: told_so() or has("speed"))
        said = told_so()
        self.check(has("speed") != is_on and bool(said) == is_on, f"{no}swiftness cannot be drunk: {said}")
        time.sleep(0.6)
        self.gives(ben, potion("splash_potion", "long_swiftness"))
        told("use main")
        left = "splash_potion" in self.data("entity Ben SelectedItem")
        self.check(left == is_on, f"{no}nor thrown")
        time.sleep(0.6)
        arrow = '{id:"tipped_arrow",components:{potion_contents:{potion:"harming"}}}'
        self.gives(ben, f"crossbow[charged_projectiles=[{arrow}]]")
        told("use main")
        self.check(self.comes("if entity @e[type=arrow]", 1 if is_on else 5) != is_on, f"{no}nor shot")
        time.sleep(0.6)
        items = '{Items:[{Slot:0b,id:"splash_potion",count:1,components:{potion_contents:{potion:"harming"}}}]}'
        server.say("setblock 20 -60 20 air")
        server.say(f"setblock 20 -60 20 dispenser[facing=up]{items}")
        server.say("setblock 21 -60 20 redstone_block")
        time.sleep(0.6)
        left = "splash_potion" in self.data("block 20 -60 20 Items")
        self.check(left == is_on, f"{no}nor put out by a dispenser")
        server.say("fill 20 -60 20 21 -60 20 air")

        # A ring of prismarine wakes a conduit. Ben stands in water beside it.
        server.say("effect clear Ben")
        server.say("fill 8 -60 28 12 -60 32 prismarine outline")
        server.say("fill 9 -61 29 11 -59 31 water")
        server.say("setblock 10 -60 30 conduit[waterlogged=true]")
        ben.go(10.5, -59, 31.5)
        time.sleep(5)
        # Soulshale says that a beacon gives this effect, so the setting does nothing yet.
        self.report("   ", self.build, f"{no}a conduit has {'an' if has('conduit_power') else 'no'} effect")
        ben.go(10.5, Y, 10.5)
        server.say("fill 8 -60 28 12 -59 32 air")
        server.say("fill 9 -61 29 11 -61 31 grass_block")

        # Under water with a pumpkin on the head.
        server.say("effect clear Ben")
        server.say("fill 9 -60 14 11 -57 16 glass")
        server.say("fill 10 -60 15 10 -58 15 water")
        self.gives(ben, "carved_pumpkin", "armor.head")
        ben.go(10.5, Y, 15.5)
        time.sleep(1.5)
        air = int(re.search(r"(-?\d+)s", self.data("entity Ben Air"))[1])
        self.check((air >= 299) == is_on, f"{no}a pumpkin lets breathe: {air}")
        self.gives(ben, "air", "armor.head")
        if is_on:
            time.sleep(1)
            air = int(re.search(r"(-?\d+)s", self.data("entity Ben Air"))[1])
            self.check(air < 295, f"but only while it is worn: {air}")
        ben.go(10.5, Y, 10.5)
        server.say("fill 9 -60 14 11 -57 16 air")

        server.say("effect give Ben saturation 1 20")
        time.sleep(1.2)
        server.say("damage Ben 6")
        time.sleep(0.2)
        health = lambda: float(re.search(r"([\d.]+)f", self.data("entity Ben Health"))[1])
        before = health()
        time.sleep(2)
        after = health()
        self.check((after == before) == is_on, f"{no}nobody heals by themselves: {before}, {after}")

        self.gives(ben, "iron_hoe")
        server.ask("setblock 10 -61 12 grass_block", "Changed|Could not")
        ben.do("click main 0 -1 2")
        worn = "damage" in self.data("entity Ben SelectedItem")
        self.check(self.is_so("if block 10 -61 12 farmland") and worn != is_on, f"{no}a hoe does not wear out")

        # Water keeps the ground from drying.
        server.say("setblock 9 -61 10 water")
        server.ask("setblock 10 -61 10 farmland[moisture=7]", "Changed|Could not")
        ben.go(10.5, Y + 0.0, 10.5)
        ben.do("fall 3")
        self.check(self.is_so("if block 10 -61 10 farmland") == is_on, f"{no}Ben does no harm to a field")
        ben.go(5.5, Y, 5.5)
        server.ask("setblock 10 -61 10 farmland[moisture=7]", "Changed|Could not")
        server.say("summon cow 10.5 -56 10.5")
        time.sleep(1.5)
        self.check(self.is_so("if block 10 -61 10 farmland") == is_on, f"{no}nor does a cow")
        server.say("setblock 9 -61 10 grass_block")
        server.say("kill @e[type=!player]")
        ben.go(10.5, Y, 20.5)
        server.ask("setblock 10 -60 20 turtle_egg[eggs=4]", "Changed")
        ben.go(10.5, Y + 0.4375, 20.5)
        # Not every fall breaks one.
        for _ in range(20):
            ben.do("fall 3")
            if not (is_whole := self.is_so("if block 10 -60 20 turtle_egg[eggs=4]")):
                break
        self.check(is_whole == is_on, f"{no}turtle eggs break under feet")
        server.say("setblock 10 -60 20 air")
        server.ask("gamemode creative Ben", "game mode")

    def experience(self, is_on):
        self.server.say("kill @e[type=!player]")
        for x in (20, 21):
            self.server.say(f"summon cow {x}.5 -60 40.5 {{InLove:600,Tags:[old]}}")
        # Cows come by themselves too, but only these two are no longer in love once they have a calf.
        calf = "if entity @e[type=cow,tag=!old,x=21,y=-60,z=40.5,distance=..5]"
        is_born = self.comes("if entity @e[tag=old,nbt={InLove:0}]", 20) and self.is_so(calf)
        has_orb = self.is_so("if entity @e[type=experience_orb]")
        no = "" if is_on else "without settings: "
        self.check(is_born and has_orb != is_on, f"{no}breeding gives no experience: {is_born}, {has_orb}")
        self.server.say("kill @e[type=!player]")

        # What nobody takes: Ben is too far away for the orbs.
        self.server.say("fill 31 -60 44 31 -60 46 diamond_ore")
        self.server.say("summon tnt 30.5 -60 45.5 {fuse:10,owner:%s}" % as_nbt(offline("Ben")))
        is_gone = self.comes("if block 31 -60 45 air", 5)
        has_orb = self.is_so("if entity @e[type=experience_orb]")
        self.check(is_gone and has_orb != is_on, f"{no}nor does ore in an explosion: {is_gone}, {has_orb}")
        self.server.say("kill @e[type=!player]")

        ben = self.ben
        ben.go(20.5, Y, 40.5)
        points = lambda: int(self.data("entity Ben XpTotal").rsplit(" ", 1)[1])
        sword = "diamond_sword[enchantments={sharpness:5}]"
        furnace = (
            "furnace{Items:[{Slot:2b,id:'minecraft:iron_ingot',count:1}],"
            "RecipesUsed:{'minecraft:iron_ingot_from_smelting_iron_ore':40}}"
        )
        for what, block, held, steps in (
            ("a grindstone", "grindstone[face=floor]", sword, ("click main 2 0 0", "take 30", "take 2", "close")),
            ("the result of a furnace", furnace, "air", ("click main 2 0 0", "swap 2 4", "close")),
            ("a broken furnace", furnace, "air", ("break 2 0 0",)),
        ):
            self.server.say(f"setblock 22 -60 40 {block}")
            self.gives(ben, held)
            before = points()
            for step in steps:
                ben.do(step)
            time.sleep(1.5)
            after = points()
            self.check((before == after) == is_on, f"{no}nor does {what}: {before}, {after}")
            self.server.say("setblock 22 -60 40 air")
        self.server.say("clear Ben")

    def sprint(self, ticks):
        start = len(self.server.lines)
        self.server.say(f"tick sprint {ticks}")
        self.server.wait_for("Sprint completed", 60, start)

    def skies(self):
        """Which weather it is: one, unless the question itself is wrong."""
        return [sky for sky in SKIES if self.is_so(f"if predicate trial:{sky}")]

    def weather(self, is_on):
        server, no = self.server, "" if is_on else "without settings: "
        if is_on:
            self.check(self.until(lambda: self.skies() == ["rain"]), "it rains from the start on")
            self.sprint(SKY_TICKS)
        for line in ("clear", "thunder", "rain"):
            start = len(self.ben.heard)
            server.ask(f"weather {line}", "[Ww]eather")
            self.sprint(SKY_TICKS)
            self.ben.settle()
            skies, wanted = self.skies(), "rain" if is_on else line
            self.check(skies == [wanted], f"{no}{wanted} after /weather {line}: {skies}")
            changes = [text for text in self.ben.heard[start:] if text.startswith(SKY_EVENTS)]
            self.check(bool(changes) != is_on, f"{no}and players see {'no ' if is_on else 'the '}change: {changes[:3]}")
        server.say("weather clear")
        self.ben.go(30.5, Y, 20.5)
        for being, other in (("pig", "zombified_piglin"), ("villager", "witch")):
            server.say("kill @e[type=!player]")
            server.say(f"summon {being} 30.5 -60 30.5 {{NoAI:1b}}")
            server.say("summon lightning_bolt 30.5 -60 30.5")
            time.sleep(0.8)
            self.check(self.is_so(f"if entity @e[type={other}]") != is_on, f"{no}lightning leaves a {being} as it is")
        server.say("kill @e[type=!player]")
        server.say("summon creeper 30.5 -60 30.5 {NoAI:1b,Health:20f}")
        server.say("summon lightning_bolt 30.5 -60 30.5")
        time.sleep(0.8)
        self.check(self.is_so("if entity @e[type=creeper,nbt={powered:1b}]") != is_on, f"{no}and creepers uncharged")
        fires = 'if blocks 25 -60 25 35 -58 35 25 -40 25 all'
        self.check(self.is_so(fires) == is_on, f"{no}and lights no fire")
        server.say("fill 25 -60 25 35 -58 35 air")
        # A bolt that does not come hurts nobody.
        server.say("kill @e[type=!player]")
        server.say("setblock 30 -61 30 oak_log")
        server.say("summon cow 31.5 -60 30.5 {NoAI:1b}")
        server.say("summon lightning_bolt 30.5 -60 30.5")
        time.sleep(0.8)
        cow = "data get entity @e[type=cow,limit=1,sort=nearest,distance=..2]"
        hurt = "Health: 10.0f" not in server.ask(f"execute positioned 31.5 -60 30.5 run {cow}", "data:|No entity")
        self.check(hurt != is_on, f"{no}lightning does not strike a log")
        server.say("setblock 30 -61 30 grass_block")
        server.say("fill 25 -60 25 35 -58 35 air")
        server.say("kill @e[type=!player]")
