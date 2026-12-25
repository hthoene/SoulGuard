"""What regions do to items, experience, health, food and the game mode."""

import time

from tricks.frame import as_nbt, case, offline

STONE = "minecraft:stone"
# One trade is enough for the next level.
SELLER = (
    "NoAI:1b,Silent:1b,VillagerData:{profession:'minecraft:farmer',level:1,type:'minecraft:plains'},"
    "Offers:{Recipes:[{buy:{id:'minecraft:dirt',count:1},sell:{id:'minecraft:stone',count:1},maxUses:9,rewardExp:1b,xp:10}]}"
)
FURNACE = (
    "furnace{Items:[{Slot:2b,id:'minecraft:iron_ingot',count:1}],"
    "RecipesUsed:{'minecraft:iron_ingot_from_smelting_iron_ore':40}}"
)


@case("items")
def items(t):
    t.server.say("clear Ben")
    t.flag(item_pickup="deny")

    def take(stage):
        t.server.say("clear Ben")
        stage.stand(t.ben, 4.5, 0.5)
        stage.run("summon item ~4.5 ~ ~0.5 {Item:{id:'minecraft:diamond',count:1},PickupDelay:0s}")
        time.sleep(1)
        return stage.is_so("if items entity Ben container.* diamond")

    t.both("item-pickup: taking an item", None, act=take, items=True)
    t.flag(item_pickup=None, item_drop="deny")

    def drop(stage):
        stage.stand(t.ben, 4.5, 0.5, -90, 60)
        stage.hold(t.ben, "diamond")
        t.ben.do("slot 0")
        t.ben.do("drop")

    t.both("item-drop: throwing an item", ["if entity @e[type=item,distance=..12]"], act=drop)
    t.flag(item_drop=None)
    t.server.say("clear Ben")


@case("experience")
def experience(t):
    t.flag(exp_drops="deny")
    orbs = ["if entity @e[type=experience_orb,distance=..14]"]

    def kill(stage):
        cow = stage.summon("cow", 9, 0, 0, "NoAI:1b,Silent:1b")
        t.server.say(f"damage {cow} 99 minecraft:player_attack by Anna")

    t.both("exp-drops: a dead cow", orbs, act=kill, items=True)
    bottle = lambda s: s.run("summon experience_bottle ~9.5 ~2 ~0.5")
    t.both("exp-drops: a bottle", orbs, act=bottle)
    t.both("exp-drops: breeding cows", None, act=lambda s: breed(t, s))
    t.both("exp-drops: trading", None, act=lambda s: trade(t, s)[0])
    t.both("exp-drops: the villager learns all the same", None, act=lambda s: trade(t, s)[1], inside=True)
    others = {
        "a grindstone": lambda s: grind(t, s),
        "the result of a furnace, clicked": lambda s: smelt(t, s, "take 2"),
        "the result of a furnace, by number key": lambda s: smelt(t, s, "swap 2 4"),
        "a furnace somebody breaks": lambda s: smash(t, s),
        "ore in an explosion": lambda s: blast(t, s),
    }
    for what, act in others.items():
        t.both(f"exp-drops: {what}", None, act=act, items=True)
    t.flag(exp_drops=None)
    t.both("without the flag: breeding cows", None, act=lambda s: breed(t, s), inside=True)
    t.both("without the flag: trading", None, act=lambda s: trade(t, s)[0], inside=True)
    for what, act in others.items():
        t.both(f"without the flag: {what}", None, act=act, inside=True)
    t.home.stand(t.anna, -8.5, 10.5)


def breed(t, stage):
    """Whether two cows and their calf leave experience."""
    for z in (0, 1):
        stage.summon("cow", 9, 0, z, "InLove:600,Silent:1b,Tags:[old]")
    if not t.becomes(stage, ["if entity @e[type=cow,tag=!old,distance=..16]"], 20):
        raise ValueError("no calf")
    return stage.is_so("if entity @e[type=experience_orb,distance=..20]")


def points(t, player):
    return int(t.server.ask(f"data get entity {player.name} XpTotal", "entity data:").rsplit(" ", 1)[1])


def grind(t, stage):
    """Whether Ben gets experience for an enchantment. It is gone in any case."""
    stage.stand(t.ben, 1.5, 0.5)
    stage.run("setblock ~3 ~ ~ grindstone[face=floor]")
    t.server.say("clear Ben")
    stage.hold(t.ben, "diamond_sword[enchantments={sharpness:5}]")
    before = points(t, t.ben)
    t.ben.do("click main 2 0 0")
    for click in ("take 30", "take 2", "close"):
        t.ben.do(click)
    sword = "items entity Ben container.* diamond_sword"
    if not t.becomes(stage, [f"if {sword}", f"unless {sword}[enchantments~[{{levels:{{min:1}}}}]]"], 5):
        raise ValueError("the sword keeps its enchantment")
    time.sleep(1.5)
    return points(t, t.ben) > before


def smelt(t, stage, click):
    """Whether Anna, who may open it, gets experience for what a furnace has made."""
    stage.stand(t.anna, 1.5, 0.5)
    stage.run(f"setblock ~3 ~ ~ {FURNACE}")
    t.server.say("clear Anna")
    before = points(t, t.anna)
    t.anna.do("click main 2 0 0")
    for step in (click, "close"):
        t.anna.do(step)
    if not t.becomes(stage, ["if items entity Anna container.* iron_ingot"], 5):
        raise ValueError("nothing is taken")
    time.sleep(1.5)
    return points(t, t.anna) > before


def smash(t, stage):
    stage.stand(t.anna, 1.5, 0.5)
    stage.run(f"setblock ~3 ~ ~ {FURNACE}")
    before = points(t, t.anna)
    t.anna.do("break 2 0 0")
    if not t.becomes(stage, ["if block ~3 ~ ~ air"], 5):
        raise ValueError("the furnace stays")
    time.sleep(1.5)
    return points(t, t.anna) > before


def blast(t, stage):
    """Whether ore leaves experience. It does only if a player is behind the explosion."""
    t.home.stand(t.anna, -8.5, 10.5)
    t.flag(tnt="allow")
    stage.run("fill ~9 ~ ~-1 ~9 ~ ~1 diamond_ore")
    stage.summon("tnt", 8, 0, 0, f"fuse:10,owner:{as_nbt(offline('Anna'))}")
    is_gone = t.becomes(stage, ["if block ~9 ~ ~ air"], 5)
    has_orb = stage.is_so("if entity @e[type=experience_orb,distance=..16]")
    t.flag(tnt=None)
    if not is_gone:
        raise ValueError("the ore stays")
    return has_orb


def trade(t, stage):
    """Whether Ben gets experience for a trade, and whether the villager reaches its second level."""
    id = stage.summon("villager", 1, 0, 0, SELLER)
    stage.stand(t.ben, -1.5, 0.5)
    t.server.say("clear Ben")
    stage.hold(t.ben, "dirt")
    before = points(t, t.ben)
    t.touch(t.ben, id)
    # The first place of the hotbar, what is paid, and what is sold.
    for click in ("pick 30", "pick 0", "take 2", "close"):
        t.ben.do(click)
    if not t.becomes(stage, ["if items entity Ben container.* stone"], 5):
        raise ValueError("nothing is sold")
    # The orbs fly to Ben, on a busy server for a while.
    end = time.monotonic() + 4
    while not (has_more := points(t, t.ben) > before) and time.monotonic() < end:
        time.sleep(0.1)
    return has_more, t.becomes(stage, ["if entity @e[type=villager,distance=..9,nbt={VillagerData:{level:2}}]"], 4)


@case("health and food")
def health(t):
    ben = t.ben
    t.mode(ben, "survival")
    t.flag(natural_health_regen="deny", natural_hunger_drain="deny")
    food = lambda: int(t.server.ask("data get entity Ben foodLevel", "entity data:").rsplit(" ", 1)[1])

    def heals(stage):
        stage.stand(ben, 4.5, 0.5)
        t.heal(ben)
        t.server.say("effect give Ben saturation 1 20 true")
        time.sleep(0.3)
        t.server.say("damage Ben 8 minecraft:generic")
        time.sleep(0.2)
        before = t.health(ben)
        time.sleep(2.5)
        return t.health(ben) > before

    t.both("natural-health-regen: Ben heals", None, act=heals)

    def hungers(stage):
        stage.stand(ben, 4.5, 0.5)
        t.server.say("effect give Ben saturation 1 20 true")
        time.sleep(1.2)
        before = food()
        t.server.say("effect give Ben hunger 6 250 true")
        time.sleep(5)
        after = food()
        t.server.say("effect clear Ben")
        return after < before

    t.both("natural-hunger-drain: Ben gets hungry", None, act=hungers)
    t.server.say("effect give Ben saturation 1 20 true")
    t.flag(natural_health_regen=None, natural_hunger_drain=None)
    t.mode(ben, "creative")


@case("two plugins and one game mode")
def handover(t):
    """The other plugin does as regions do. Whichever is left first, the earlier mode comes back."""
    ben, stage = t.ben, t.home
    names = ("survival", "creative", "adventure", "spectator")

    def mode():
        time.sleep(0.4)
        return names[int(t.server.ask("data get entity Ben playerGameType", "entity data:").split()[-1])]

    steps = {
        "enter": lambda: stage.stand(ben, 4.5, 0.5),
        "leave": lambda: stage.stand(ben, -4.5, 0.5),
        "hold": lambda: t.neighbour("hold Ben survival"),
        "release": lambda: t.neighbour("release Ben"),
    }
    stage.clear()
    t.flag(game_mode="adventure")
    for plan, wanted in (
        ("enter hold leave release", "adventure survival survival creative"),
        ("enter hold release leave", "adventure survival adventure creative"),
        ("hold enter leave release", "survival adventure survival creative"),
        ("hold enter release leave", "survival adventure adventure creative"),
    ):
        stage.stand(ben, -4.5, 0.5)
        t.mode(ben, "creative")
        time.sleep(0.2)
        found = []
        for step in plan.split():
            steps[step]()
            found.append(mode())
        t.note(f"{plan}: {' '.join(found)}", None, None, None, found == wanted.split())
    t.flag(game_mode=None)
    t.mode(ben, "creative")
