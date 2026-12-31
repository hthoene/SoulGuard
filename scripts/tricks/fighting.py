"""Fighting, explosions, shots, beings and mobs."""

import time

from tricks.frame import as_nbt, case, offline

# A being that stays where it is, but can be pushed; and one that dies of anything.
STILL = "attributes:[{id:'minecraft:movement_speed',base:0d}],Silent:1b"
WEAK = "NoAI:1b,Health:0.1f"
BEN = as_nbt(offline("Ben"))
GLASS = "setblock ~3 ~ ~1 glass"
BROKEN = "unless block ~3 ~ ~1 glass"


def gone(kind, distance=9):
    return f"unless entity @e[type={kind},distance=..{distance}]"


@case(8)
def tnt(t):
    fly = lambda s: s.summon("tnt", -1.5, 0.2, 0, "fuse:16,Motion:[0.45d,0.25d,0d]")
    t.both("burning TNT flies in", [BROKEN], [GLASS], fly)
    lit = [GLASS, "setblock ~4 ~ ~ tnt"]
    power = lambda s: s.run("setblock ~5 ~ ~ redstone_block")
    t.both("TNT inside is lit by redstone", [BROKEN], lit, power, inside=True, wait=6, items=True)


@case(9)
def tnt_minecart(t):
    rails = ["fill ~-5 ~-1 ~ ~3 ~-1 ~ redstone_block", "fill ~-5 ~ ~ ~2 ~ ~ powered_rail[shape=east_west,powered=true]",
             "setblock ~3 ~ ~ activator_rail[shape=east_west,powered=true]", "setblock ~4 ~ ~ stone", GLASS]
    roll = lambda s: s.summon("tnt_minecart", -4, 0.1, 0, "Motion:[0.4d,0d,0d]")
    t.both("a TNT minecart rolls in", [BROKEN], rails, roll, wait=9, after=1)


@case(10)
def sulfur_cube(t):
    before = [GLASS]

    def light(stage):
        stage.summon("sulfur_cube", 3, 0, 0, "Size:1,NoAI:0b,equipment:{body:{id:'minecraft:tnt',count:1}}," + STILL)
        time.sleep(0.3)
        stage.run("setblock ~4 ~ ~ redstone_block", "setblock ~2 ~ ~ redstone_block", "setblock ~3 ~ ~-1 redstone_block")

    t.both("a sulfur cube with TNT", [BROKEN], before, light, wait=9)
    t.flag(tnt="allow")
    t.both("a sulfur cube, tnt allowed", [BROKEN], before, light, wait=9, inside=True)
    t.flag(tnt=None)


def shoot(stage, kind="arrow", data="", owner=BEN, x=-3.5, y=0.5, speed="1.5d"):
    owner = f"Owner:{owner}," if owner else ""
    return stage.summon(kind, x, y, 0, f"{owner}Motion:[{speed},0.05d,0d]{',' if data else ''}{data}")


@case(11)
def burning_arrow(t):
    fire = "Fire:200s,HasVisualFire:1b"
    before = ["setblock ~2 ~ ~ tnt"]
    t.both("a burning arrow lights TNT", ["unless block ~2 ~ ~ tnt"], before, lambda s: shoot(s, data=fire))


# What explosions outside must leave alone, right behind the border.
WITNESSES = [
    "setblock ~ ~ ~-1 glass", "setblock ~1 ~ ~ stone",
    "summon item_frame ~ ~ ~ {Facing:4b}",
    "summon armor_stand ~0.5 ~ ~1.5",
    f"summon cow ~0.5 ~ ~-1.5 {{{WEAK}}}",
    "summon oak_boat ~1.5 ~ ~2.5",
]
HARMED = ["unless block ~ ~ ~-1 glass", gone("item_frame"), gone("cow"), gone("oak_boat"), gone("armor_stand")]


@case(12)
def beds_anchors_crystals(t):
    def anchor(stage):
        stage.run("setblock ~-1 ~ ~ respawn_anchor[charges=1]")
        stage.stand(t.ben, -3.5, 0.5, -90, 30)
        stage.hold(t.ben, "air")
        t.ben.do("click main 3 0 0")

    def crystal(stage):
        id = stage.summon("end_crystal", -1, 0, 0)
        stage.stand(t.ben, -3.5, 0.5)
        t.hit(t.ben, id)

    # The first one breaks the glass, the others need their turn.
    for name, act in (
        ("a respawn anchor", anchor),
        ("an end crystal", crystal),
        ("TNT", lambda s: s.summon("tnt", -1, 0, 0, "fuse:10")),
    ):
        t.both(f"{name} beside the border", HARMED, WITNESSES, act, wait=4, items=True)


@case("fire of an explosion")
def explosion_fire(t):
    """It lights fires in front of the border, and none behind it."""
    def burns(stage, low, high):
        places = ((x, y, z) for x in range(low, high) for y in range(-3, 1) for z in range(-4, 5))
        return any(stage.is_so("if block ~{} ~{} ~{} fire".format(*place)) for place in places)

    for stage in t.stages:
        stage.clear()
        stage.run("fill ~-6 ~-3 ~-4 ~5 ~-1 ~4 netherrack")
        stage.summon("fireball", -2, 1.5, 0, "ExplosionPower:3b,Motion:[0d,-1d,0d]")
    time.sleep(1)
    outside, inside, is_open = burns(t.home, -6, 0), burns(t.home, 0, 6), burns(t.open, 0, 6)
    t.note("a fireball lights fires", inside, is_open, False, outside and is_open and not inside, "" if outside else "none outside either")


@case("bed in the Nether")
def bed(t):
    """In the Nether, where the region is there first and then not."""
    server = t.server
    from tricks.frame import Stage

    stage = Stage(server, "nether", 100, 60, 100, "the_nether")
    server.ask("execute in minecraft:the_nether run forceload add 60 84 118 116", "force loaded|No chunks")
    t.becomes(stage, [f"if loaded ~{x} ~ ~{z}" for x in (-20, 18) for z in (-16, 16)], 30)
    server.ask("rg define -w world_nether -b 100,0,88,115,127,112 bedroom", "bedroom is a region now")
    seen = {}
    for name in ("inside", "open"):
        if name == "open":
            server.ask("rg remove -w world_nether bedroom", "bedroom is removed")
        stage.clear()
        stage.run(*WITNESSES, "setblock ~-2 ~ ~ red_bed[part=foot,facing=east]", "setblock ~-1 ~ ~ red_bed[part=head,facing=east]")
        stage.stand(t.ben, -3.5, 1.5, -90, 30)
        stage.hold(t.ben, "air")
        t.ben.do("click main 2 0 -1")
        if name == "open":
            t.becomes(stage, HARMED, 10)
        else:
            t.becomes(stage, ["unless block ~-1 ~ ~ red_bed"], 10)
            time.sleep(0.7)
        seen[name] = [stage.is_so(condition) for condition in HARMED]
    is_right = not any(seen["inside"]) and all(seen["open"])
    t.note("a bed beside the border", any(seen["inside"]), all(seen["open"]), False, is_right, "" if is_right else str(seen))
    stage.clear()
    t.home.stand(t.ben, -8.5, 0.5)


@case(13)
def creeper(t):
    """It explodes when it has killed whom it hunted."""
    t.mode(t.ben, "survival")
    for stage in t.stages:
        stage.clear()
        stage.run("fill ~5 ~ ~-2 ~5 ~2 ~2 glass")
        t.heal(t.ben)
        stage.stand(t.ben, 3.5, 0.5)
        t.server.say("damage Ben 14 minecraft:generic")
        start = len(t.server.lines)
        stage.summon("creeper", 4.9, 0, 0.5)
        end = time.monotonic() + 8
        while time.monotonic() < end and not any("Ben was blown up" in line for line in t.server.lines[start:]):
            time.sleep(0.1)
        died = any("Ben was blown up" in line for line in t.server.lines[start:])
        broke = stage.is_so("unless block ~5 ~ ~ glass")
        if died:
            t.ben.do("respawn")
        if stage is t.home:
            inside = (died, broke)
    is_right = inside == (True, False) and (died, broke) == (True, True)
    t.note("a creeper kills whom it hunts", inside[1], broke, False, is_right, f"died: {inside[0]}, {died}")
    t.mode(t.ben, "creative")


@case(24)
def eggs(t):
    egg(t, True)


@case(24, "strict")
def eggs_strict(t):
    egg(t, False)


def egg(t, water):
    cow = "if entity @e[type=cow,distance=..6]"

    def use(stage, how, pitch=30):
        stage.stand(t.ben, -1.5, 0.5, -90, pitch)
        stage.hold(t.ben, "cow_spawn_egg")
        t.ben.do(how)

    t.both("a spawn egg at a block", [cow], act=lambda s: use(s, "click main 3 -1 0"))
    pond = ["fill ~ ~-1 ~-1 ~3 ~-1 ~1 water"]
    t.both("a spawn egg at water", [cow], pond, lambda s: use(s, "use main"), inside=water)


@case(25)
def using_beings(t):
    def use(stage, kind, data, item, act=None):
        id = stage.summon(kind, 1, 0, 0, data)
        stage.stand(t.ben, -1.5, 0.5)
        stage.hold(t.ben, item)
        t.touch(t.ben, id)

    for kind in ("cow", "oak_boat"):
        led = f"if data entity @e[type={kind},distance=..4,limit=1] leash"
        t.both(f"a lead on a {kind}", [led], act=lambda s: use(s, kind, STILL if kind == "cow" else "", "lead"))
    worn = "if data entity @e[type={},distance=..6,limit=1] equipment.body"
    # Its flight knows no attribute, and sometimes takes it out of reach of the condition.
    t.both("a harness on a happy ghast", [worn.format("happy_ghast")], act=lambda s: use(s, "happy_ghast", "NoAI:1b,Silent:1b", "red_harness"))
    cube = "Size:1," + STILL
    t.both("a block for a sulfur cube", [worn.format("sulfur_cube")], act=lambda s: use(s, "sulfur_cube", cube, "stone"))
    t.both("a sulfur cube into a bucket", [gone("sulfur_cube")], act=lambda s: use(s, "sulfur_cube", "Size:1," + STILL, "bucket"))
    pond = ["setblock ~1 ~ ~ water"]
    t.both("a fish into a bucket", [gone("cod")], pond, lambda s: use(s, "cod", STILL, "water_bucket"))


@case(26)
def new_things(t):
    def stand(stage, item="air", pitch=30):
        stage.stand(t.ben, -1.5, 0.5, -90, pitch)
        stage.hold(t.ben, item)

    def place(stage, item):
        stand(stage, item)
        t.ben.do("click main 3 -1 0")

    def meet(stage, kind, act, data="", item="air"):
        id = stage.summon(kind, 1, 0, 0, data)
        stand(stage, item)
        act(t.ben, id)

    there = "if entity @e[type={},distance=..5]".format
    t.both("placing a cushion", [there("cushion")], act=lambda s: place(s, "red_cushion"))

    def sit(stage):
        meet(stage, "cushion", t.touch)
        t.server.say("execute as Ben on vehicle run tag @s add taken")
        is_taken = stage.is_so("if entity @e[type=cushion,tag=taken,distance=..5]")
        t.server.say("ride Ben dismount")
        return is_taken

    t.both("sitting on a cushion", None, act=sit)
    t.both("hitting a cushion", [gone("cushion")], act=lambda s: meet(s, "cushion", t.hit))
    cushion = ["summon cushion ~2.5 ~ ~0.5"]
    t.both("an arrow at a cushion", [gone("cushion")], cushion, lambda s: shoot(s, y=0.2))
    t.both("TNT beside a cushion", [gone("cushion")], cushion, lambda s: s.summon("tnt", -1, 0, 0, "fuse:10"))
    t.both("hitting a mannequin", [gone("mannequin")], act=lambda s: meet(s, "mannequin", t.hit, "Health:0.1f", "netherite_sword"))
    statue = ["setblock ~1 ~ ~ copper_golem_statue[copper_golem_pose=standing]"]

    def turn(stage):
        stand(stage)
        t.ben.do("click main 3 0 0")

    t.both("clicking a golem statue", ["unless block ~1 ~ ~ copper_golem_statue[copper_golem_pose=standing]"], statue, turn)
    t.both("placing a glow item frame", [there("glow_item_frame")], act=lambda s: place(s, "glow_item_frame"))


@case(27)
def arrows(t):
    # The arrow keeps a wooden button down for as long as it sticks there.
    wall = "setblock ~3 ~ ~ stone"
    button = [wall, "setblock ~2 ~ ~ oak_button[face=wall,facing=west]"]
    t.both("an arrow at a button", ["if block ~2 ~ ~ oak_button[powered=true]"], button, lambda s: shoot(s))
    t.both("an arrow at a target", ["unless block ~2 ~ ~ target[power=0]"], ["setblock ~2 ~ ~ target"], lambda s: shoot(s))
    frame = [wall, "summon item_frame ~2 ~ ~ {Facing:4b}"]
    t.both("an arrow at a frame", [gone("item_frame")], frame, lambda s: shoot(s))
    stand = ["summon armor_stand ~2.5 ~ ~0.5"]
    t.both("an arrow at an armour stand", [gone("armor_stand")], stand, lambda s: shoot(s))
    flower = ["setblock ~2 ~-1 ~ end_stone", "setblock ~2 ~ ~ chorus_flower"]
    t.both("an arrow at a chorus flower", ["unless block ~2 ~ ~ chorus_flower"], flower, lambda s: shoot(s))
    t.both("an arrow at a pot", ["unless block ~2 ~ ~ decorated_pot"], ["setblock ~2 ~ ~ decorated_pot"], lambda s: shoot(s))


@case(28)
def wind(t):
    burst = lambda s: s.summon("wind_charge", -1, 1.2, 0, f"Motion:[0d,-1d,0d],Owner:{BEN}")
    door = ["setblock ~ ~ ~ oak_door[half=lower,facing=east]", "setblock ~ ~1 ~ oak_door[half=upper,facing=east]"]
    t.both("wind opens a door", ["if block ~ ~ ~ oak_door[open=true]"], door, burst)
    lever = ["setblock ~ ~ ~ lever[face=floor]"]
    t.both("wind switches a lever", ["if block ~ ~ ~ lever[powered=true]"], lever, burst)
    cow = f"summon cow ~0.6 ~ ~0.5 {{{STILL}}}"
    pushed(t, "wind pushes a cow", cow, burst, 0.6)


@case(55)
@case(55, "strict")
def wind_at_doors(t):
    """Wind bursts just outside, in the region or beside it; what it moves lies just inside."""
    is_strict = t.settings == "strict"
    owner = {name: f",Owner:{as_nbt(offline(name))}" for name in ("Anna", "Ben")}
    lever = ["setblock ~ ~ ~ lever[face=floor]"]
    is_on = ["if block ~ ~ ~ lever[powered=true]"]

    def moves(what, may, act, lies=("a lever", is_on, lever), **flags):
        t.flag(**flags)
        named = ", ".join(f"{flag} {value}" for flag, value in flags.items())
        name, then, before = lies
        t.both(f"{what} at {name} {named}".rstrip(), then, before, act, inside=may)
        t.flag(**dict.fromkeys(flags))

    def puts_out(what, may, act, **flags):
        candle = ["if block ~ ~ ~ candle[lit=false]"], ["setblock ~ ~ ~ candle[lit=true]"]
        moves(what, may, act, ("a candle", *candle), **flags)

    def burst(name=None, x=-1):
        kind = "wind_charge" if name else "breeze_wind_charge"
        return lambda s: s.summon(kind, x, 1.2, 0, "Motion:[0d,-1d,0d]" + owner.get(name, ""))

    moves("Anna's wind", True, burst("Anna"))
    moves("Anna's wind inside", True, burst("Anna", 1))
    moves("Anna's wind", False, burst("Anna"), wind_charge_burst="deny")
    moves("Anna's wind", False, burst("Anna"), use="deny")
    moves("Ben's wind", True, burst("Ben"), wind_charge_burst="allow")
    moves("Ben's wind", True, burst("Ben"), use="allow")
    moves("Ben's wind", False, burst("Ben"), wind_charge_burst="deny", use="allow")
    moves("a breeze", not is_strict, burst())
    moves("a breeze", False, burst(), breeze_charge_explosion="deny")
    moves("a breeze", False, burst(), use="deny")
    puts_out("Anna's wind", True, burst("Anna"), use="deny")
    puts_out("Ben's wind", False, burst("Ben"), use="allow")
    puts_out("Ben's wind", True, burst("Ben"), wind_charge_burst="allow", interact="deny")
    puts_out("a breeze", not is_strict, burst(), use="deny")
    puts_out("a breeze", False, burst(), breeze_charge_explosion="deny")

    def smash(stage):
        id = stage.summon("cow", -2, 0, 0, STILL + ",Health:1f")
        stage.stand(t.ben, -3.5, 0.5)
        stage.hold(t.ben, "mace[enchantments={wind_burst:1}]")
        t.ben.do(f"smash 6 {t.seen(t.ben, id)}")

    t.mode(t.ben, "survival")
    moves("the gust of Ben's mace", not is_strict, smash)
    moves("the gust of Ben's mace", False, smash, other_explosion="deny")
    t.mode(t.ben, "creative")


def pushed(t, what, being, act, x, **options):
    """Whether what `being` summons at x is somewhere else afterwards."""
    here = f"unless entity @e[type={being.split()[1]},distance=..0.3]"
    condition = f"positioned ~{x} ~ ~0.5 {here}"
    t.both(what, [condition], [being], act, **options)


@case(29)
def rods(t):
    def pull(stage):
        stage.stand(t.ben, -5.5, 0.5, -90, 6)
        stage.hold(t.ben, "fishing_rod")
        t.ben.do("use main")
        time.sleep(0.8)
        t.ben.do("use main")

    for being, more in (("cow", STILL), ("minecart", "")):
        summon = f"summon {being} ~1.5 ~ ~0.5 {{{more}}}"
        pushed(t, f"a rod pulls a {being}", summon, pull, 1.5)
    cow = f"summon cow ~1.5 ~ ~0.5 {{{STILL}}}"
    throw = lambda s: shoot(s, "snowball")
    pushed(t, "a snowball pushes a cow", cow, throw, 1.5)

    def smash(stage):
        # It does not fly at the other one.
        heavy = STILL.replace("[{", "[{id:'minecraft:knockback_resistance',base:1d},{")
        id = stage.summon("cow", -2, 0, 0, heavy + ",Health:1f")
        stage.stand(t.ben, -3.5, 0.5)
        stage.hold(t.ben, "mace")
        number = t.seen(t.ben, id)
        t.ben.do(f"smash 6 {number}")

    t.mode(t.ben, "survival")
    near = f"summon cow ~0.5 ~ ~0.5 {{{STILL}}}"
    pushed(t, "a mace pushes a cow beside the one it hits", near, smash, 0.5)
    t.mode(t.ben, "creative")


@case(53)
def spears(t):
    """It hits everything in a row, and pushes and unseats also whom it does not hurt."""
    def jab(stage):
        stage.stand(t.ben, -2.5, 0.5, -90, 20)
        stage.hold(t.ben, "iron_spear")
        # It has to be drawn back first.
        time.sleep(1.5)
        return len(t.ben.told("jab"))

    def charge(stage, pitch=20):
        stage.stand(t.ben, -10.5, 0.5, -90, pitch)
        stage.hold(t.ben, "iron_spear")
        t.ben.do("use main")
        # It is lowered, but not for so long that it unseats nobody any more.
        time.sleep(0.8)
        t.ben.do("walk 0.8 0 10")
        time.sleep(1)
        t.ben.do("release")

    def words(told):
        t.note("each refused target is told of once", told[t.home] == 1, told[t.open] == 0, True, told[t.home] == 1 and told[t.open] == 0, str(told))

    def empty():
        """What has been killed stands there for another second and pushes what is new."""
        for stage in t.stages:
            stage.clear()
        time.sleep(1.2)

    unhurt = "positioned ~1 ~ ~0.5 unless entity @e[type=cow,distance=..0.3,nbt={Health:10f}]"
    cow = f"summon cow ~1 ~ ~0.5 {{{STILL}}}"
    for name, attack in (("jab", jab), ("charge", charge)):
        told = {}

        def act(stage):
            told[stage] = attack(stage)

        empty()
        t.both(f"the {name} of a spear at a cow", [unhurt], [cow], act)
        if name == "jab":
            words(told)
    wall = "fill ~1 ~ ~-1 ~1 ~2 ~1 stone"
    for kind, before in (
        ("armor_stand", ["summon armor_stand ~1 ~ ~0.5"]),
        ("oak_boat", ["summon oak_boat ~1 ~ ~0.5"]),
        ("minecart", ["summon minecart ~1 ~ ~0.5"]),
        ("item_frame", [wall, "summon item_frame ~ ~ ~ {Facing:4b}"]),
        ("painting", [wall, "summon painting ~ ~ ~ {facing:1b,variant:'minecraft:kebab'}"]),
        ("cushion", ["summon cushion ~1 ~ ~0.5"]),
        ("end_crystal", ["summon end_crystal ~1 ~ ~0.5"]),
    ):
        told = {}

        def act(stage):
            told[stage] = jab(stage)

        t.both(f"the jab of a spear at {kind}", [gone(kind)], before, act, items=True)
        words(told)
    # One stands before the border, one behind it.
    heavy = STILL.replace("[{", "[{id:'minecraft:knockback_resistance',base:1d},{")
    row = [f"summon cow ~-0.45 ~ ~0.5 {{{heavy},Tags:[near]}}", cow]
    empty()
    for stage in t.stages:
        stage.run(*row)
        jab(stage)
    hurt = [stage.is_so("unless entity @e[tag=near,distance=..9,nbt={Health:10f}]") for stage in t.stages]
    inside, is_open = (stage.is_so(unhurt) for stage in t.stages)
    t.note("one jab at two cows, one of them inside", inside, is_open, False, all(hurt) and is_open and not inside, f"outside: {hurt}")
    t.mode(t.anna, "survival")
    told = {}

    def at_anna(stage):
        t.heal(t.anna)
        stage.stand(t.anna, 1, 0.5)
        before = t.health(t.anna)
        told[stage] = jab(stage)
        return t.health(t.anna) < before

    t.both("the jab of a spear at a player", None, act=at_anna)
    words(told)

    def unseats(stage):
        def sits():
            t.server.say("tag Anna remove sits")
            t.server.say(f"execute as {cart} on passengers run tag @s add sits")
            return stage.is_so("if entity @a[name=Anna,tag=sits]")

        cart = stage.summon("minecart", 1.0, 0, 0.5, "Invulnerable:1b")
        t.heal(t.anna)
        stage.stand(t.anna, 1, 1.5)
        t.server.ask(f"ride Anna mount {cart}", "started riding")
        before = sits()
        # Over the rim of the minecart.
        charge(stage, 8)
        return before and not sits()

    # She shall live on.
    t.server.say("effect give Anna resistance 60 4 true")
    t.flag(pvp="allow")
    t.both("a charge unseats a player, pvp allowed", None, act=unseats, inside=True)
    t.flag(invincible="allow")
    t.both("a charge unseats an invincible player", None, act=unseats)
    t.flag(pvp=None, invincible=None)
    t.server.say("ride Anna dismount")
    t.server.say("effect clear Anna")
    t.mode(t.anna, "creative")
    t.home.stand(t.anna, -8.5, 10.5)


@case(30)
def channelling(t):
    t.server.say("weather thunder")
    # The storm takes a while to gather.
    time.sleep(6)
    trident = "item:{id:'minecraft:trident',count:1,components:{'minecraft:enchantments':{'minecraft:channeling':1}}}"
    act = lambda s: shoot(s, "trident", trident, y=1)
    for kind, new in (("villager", "witch"), ("pig", "zombified_piglin")):
        before = [f"summon {kind} ~2.5 ~ ~0.5 {{NoAI:1b}}"]
        t.both(f"a trident calls lightning on a {kind}", [f"if entity @e[type={new},distance=..9]"], before, act)
    t.clear_up()


@case(31)
def out_of_a_safe_zone(t):
    t.flag(pvp="deny")
    for player in (t.anna, t.ben):
        t.mode(player, "survival")

    def shot(stage):
        t.heal(t.anna)
        stage.stand(t.ben, 3.5, 0.5, 90)
        stage.stand(t.anna, -3.5, 0.5)
        before = t.health(t.anna)
        stage.summon("arrow", 1.5, 1, 0, f"Motion:[-1.5d,0.05d,0d],Owner:{BEN}")
        time.sleep(0.8)
        return t.health(t.anna) < before

    t.both("shooting out of a safe zone", None, act=shot)
    t.flag(pvp=None)
    for player in (t.anna, t.ben):
        t.mode(player, "creative")


@case(39)
def open_gaps(t):
    gaps(t, True)


@case(39, "strict")
def closed_gaps(t):
    gaps(t, False)


def gaps(t, inside):
    def use(stage, kind, data, item):
        id = stage.summon(kind, 1, 0, 0, data)
        stage.stand(t.ben, -1.5, 0.5)
        stage.hold(t.ben, item)
        start = len(t.ben.heard)
        t.touch(t.ben, id)
        return "screen" in t.ben.heard[start:]

    creeper = f"NoAI:1b,Fuse:200s"
    lit = "if entity @e[type=creeper,distance=..5,nbt={ignited:1b}]"
    t.both("lighting a creeper", [lit], act=lambda s: use(s, "creeper", creeper, "flint_and_steel"), inside=inside)
    offers = "NoAI:1b,VillagerData:{profession:'minecraft:farmer',level:1,type:'minecraft:plains'},Offers:{Recipes:[{buy:{id:'minecraft:dirt',count:1},sell:{id:'minecraft:stone',count:1},maxUses:9}]}"
    t.both("trading", None, act=lambda s: use(s, "villager", offers, "air"), inside=inside)

    def walk(stage):
        stage.summon("minecart", 1.5, 0, 0.5)
        for step in range(8):
            stage.stand(t.ben, 0.3 + step * 0.1, 0.5)

    moved = "positioned ~1.5 ~ ~0.5 unless entity @e[type=minecart,distance=..0.2]"
    t.both("walking into a minecart", [moved], act=walk, inside=inside, wait=2)


@case(45)
def halves(t):
    blast = lambda s: s.summon("tnt", -2, 0, 0, "fuse:10")
    bed = ["setblock ~-1 ~ ~ red_bed[part=foot,facing=east]", "setblock ~ ~ ~ red_bed[part=head,facing=east]"]
    t.both("TNT at the outer half of a bed", ["unless block ~ ~ ~ red_bed"], bed, blast)
    # The door stands on the ground of the attic, the lower half below it.
    door = ["setblock ~-17 ~2 ~ bedrock", "setblock ~-17 ~3 ~ oak_door[half=lower]", "setblock ~-17 ~4 ~ oak_door[half=upper]"]
    under = lambda s: s.summon("tnt", -19, 3, 0, "fuse:10,NoGravity:1b")
    t.both("TNT at the lower half of a door", ["unless block ~-17 ~4 ~ oak_door"], door, under)
    torch = ["setblock ~ ~1 ~ dirt", "setblock ~1 ~1 ~ wall_torch[facing=east]"]
    t.both("TNT at what an inner torch hangs on", ["unless block ~1 ~1 ~ wall_torch"], torch, blast)


@case(46)
def tnt_beside_tnt(t):
    before = ["setblock ~ ~ ~ tnt"]
    blast = lambda s: s.summon("tnt", -2, 0, 0, "fuse:10")
    t.both("TNT outside lights TNT inside", ["unless block ~ ~ ~ tnt"], before, blast)


@case("who lit it")
def lighters(t):
    """TNT and creepers count as whoever lit them, also what a chain of TNT lights."""
    # On a floor that stays, or the next one falls into the hole and reaches nothing.
    floor = "fill ~-9 ~-1 ~-2 ~ ~-1 ~2 bedrock"
    fuses = [floor, "setblock ~-6 ~ ~ tnt", "setblock ~-3 ~ ~ tnt", "setblock ~ ~ ~ glass"]
    broken = ["unless block ~ ~ ~ glass"]
    for player, may in ((t.ben, False), (t.anna, True)):
        name = player.name
        first = lambda s: s.summon("tnt", -9, 0, 0, f"fuse:10,owner:{as_nbt(offline(name))}")
        t.both(f"a chain of TNT that {name} lit", broken, fuses, first, inside=may, wait=9, after=2.5)

        def light(stage):
            id = stage.summon("creeper", -2, 0, 0, STILL)
            stage.stand(player, -4.5, 0.5)
            stage.hold(player, "flint_and_steel")
            t.touch(player, id)

        t.both(f"a creeper outside that {name} lit", broken, fuses[3:], light, inside=may, wait=4)
        t.home.stand(t.anna, -8.5, 10.5)

    def bring(stage):
        id = stage.summon("creeper", -2, 0, 0, STILL)
        stage.stand(t.ben, -4.5, 0.5)
        stage.hold(t.ben, "flint_and_steel")
        t.touch(t.ben, id)
        stage.server.say(f"tp {id} {stage.x + 3.5} {stage.y} {stage.z + 0.5}")

    t.both("a creeper that Ben lit comes in", [BROKEN], [GLASS], bring, wait=4)


@case("pushed by TNT")
def pushed_by_tnt(t):
    """What the explosion may not hurt it does not push either."""
    cow = f"summon cow ~1.5 ~ ~0.5 {{{STILL},active_effects:[{{id:'minecraft:resistance',amplifier:4b,duration:-1}}]}}"
    for owner, may in (("Ben", False), ("Anna", True)):
        blast = lambda s: s.summon("tnt", -2, 0, 0, f"fuse:10,owner:{as_nbt(offline(owner))}")
        pushed(t, f"{owner}'s TNT pushes a cow", cow, blast, 1.5, inside=may)


def is_pushed(stage, player, act):
    """Whether what `act` does pushes this player, who stands 1.5 blocks behind the border."""
    stage.stand(player, 1.5, 0.5)
    # What came before, such as from the last explosion, is over.
    time.sleep(0.3)
    start = len(player.heard)
    act(stage)
    end = time.monotonic() + 1.5
    while time.monotonic() < end:
        if "pushed" in player.heard[start:]:
            return True
        time.sleep(0.05)
    return False


def bang(kind, data=""):
    """Something explodes two blocks away from the player; `data` may name an owner."""
    how = {"tnt": "fuse:10", "creeper": "ignited:1b,Fuse:10s," + STILL}.get(kind, "Motion:[0d,-1d,0d]")
    height = 0 if kind in ("tnt", "creeper") else 1.2
    return lambda stage: stage.summon(kind, 3, height, 0, how + data)


@case("pushed players")
@case("pushed players", "strict")
def pushed_players(t):
    """Whoever may not be hurt is not pushed either, but flags about explosions say little about that."""
    is_strict = t.settings == "strict"
    by = {name: f",owner:{as_nbt(offline(name))}" for name in ("Anna", "Ben")}
    shots = {name: f",Owner:{as_nbt(offline(name))}" for name in ("Anna", "Ben")}

    def push(what, player, act, may, mode="creative", **flags):
        t.flag(**flags)
        t.mode(player, mode)
        t.server.say(f"effect give {player.name} resistance 60 4 true")
        t.both(f"{what} pushes {player.name} in {mode}", None, act=lambda s: is_pushed(s, player, act), inside=may, items=True)
        t.server.say(f"effect clear {player.name}")
        t.mode(player, "creative")
        t.flag(**dict.fromkeys(flags))

    for mode in ("creative", "survival"):
        push("Ben's TNT", t.anna, bang("tnt", by["Ben"]), False, mode)
        push("Ben's TNT", t.ben, bang("tnt", by["Ben"]), True, mode)
        push("Anna's TNT", t.ben, bang("tnt", by["Anna"]), True, mode)
        push("a creeper", t.ben, bang("creeper"), True, mode)
    push("Ben's wind", t.anna, bang("wind_charge", shots["Ben"]), False)
    push("TNT where it is off", t.anna, bang("tnt"), not is_strict, tnt="deny")
    push("wind where it is off", t.anna, bang("wind_charge", shots["Anna"]), not is_strict, wind_charge_burst="deny")
    push("a creeper where it is off", t.ben, bang("creeper"), not is_strict, creeper_explosion="deny")
    push("a creeper where it is off", t.ben, bang("creeper"), False, "survival", creeper_explosion="deny")
    push("a breeze where it is off", t.ben, bang("breeze_wind_charge"), False, breeze_charge_explosion="deny")
    # Out of the way of what flies there next.
    t.home.stand(t.anna, -8.5, 10.5)
    t.home.stand(t.ben, -8.5, 9.5)


@case(47)
def skeletons(t):
    """The arrow of a skeleton that hunts Ben, who stands behind the frame, and of one that hunts nobody."""
    frame = ["setblock ~3 ~ ~ stone", "summon item_frame ~2 ~ ~ {Facing:4b,Item:{id:'minecraft:diamond',count:1}}"]
    held = "unless data entity @e[type=item_frame,distance=..5,limit=1] Item"
    for hunts in (True, False):

        def shot(stage):
            data = "PersistenceRequired:1b,equipment:{head:{id:'minecraft:iron_helmet',count:1}}," + STILL
            id = stage.summon("skeleton", -5, 0, 0, data)
            if hunts:
                stage.stand(t.ben, -2.5, 3.5)
                time.sleep(1.5)
            shoot(stage, owner=as_nbt(id))

        t.mode(t.ben, "survival" if hunts else "creative")
        t.server.say("effect give Ben resistance 60 4 true")
        t.home.stand(t.ben, -8.5, 9.5)
        name = "a skeleton that hunts Ben" if hunts else "a skeleton"
        t.both(f"{name} shoots at a frame", [held], frame, shot, wait=2)
    t.mode(t.ben, "creative")
    t.server.say("effect clear Ben")


def mobs(t, inside, flags):
    """Mobs that come in from outside; where they were created only counts if a setting says so."""
    creeper = "ignited:1b,Fuse:30s"

    def come(stage, kind, data):
        id = stage.summon(kind, -3, 0, 0, data)
        stage.server.say(f"tp {id} {stage.x + 3.5} {stage.y} {stage.z + 0.5}")

    t.both(f"a creeper from outside, {flags}", [BROKEN], [GLASS], lambda s: come(s, "creeper", creeper), inside=inside, items=True)

    def skull(stage):
        for _ in range(3):
            stage.summon("wither_skull", -3, 1, 0, "Motion:[0.6d,0d,0d],acceleration_power:0.1d")
            time.sleep(0.3)

    t.both(f"a wither skull from outside, {flags}", ["unless block ~2 ~1 ~ glass"], ["setblock ~2 ~1 ~ glass"], skull, inside=False, items=True)


@case("50 enderman")
def endermen(t):
    t.flag(enderman_grief="deny")
    # They stay only at night.
    t.server.say("time set midnight")
    earth = ["fill ~2 ~ ~-3 ~8 ~ ~3 dirt", "fill ~5 ~ ~ ~5 ~ ~ air"]
    took = ["unless blocks ~2 ~ ~-3 ~8 ~ ~3 ~2 ~-3 ~-3 all"]

    def come(stage):
        stage.run("setblock ~5 ~-3 ~ air")
        for _ in range(4):
            id = stage.summon("enderman", -3, 0, 0, STILL)
            stage.server.say(f"tp {id} {stage.x + 5.5} {stage.y} {stage.z + 0.5}")

    t.both("an enderman takes blocks", took, earth, come, wait=40)
    t.server.say("time set noon")
    t.flag(enderman_grief=None)


@case(50)
def mobs_open(t):
    mobs(t, True, "no flag")
    t.flag(creeper_explosion="deny", wither_damage="deny", other_explosion="deny")
    mobs(t, False, "flags deny")
    t.flag(creeper_explosion=None, wither_damage=None, other_explosion=None)


@case(50, "strict")
def mobs_strict(t):
    mobs(t, False, "use-entity-origin")
