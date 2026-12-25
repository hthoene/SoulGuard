"""Blocks: buckets, placing, breaking, using."""

import time

from tricks.frame import case

DRY = "waterlogged=false"


def pour(stage, player, item, x=-1.5, yaw=-90, pitch=43):
    """A click with the item in the hand at what lies two blocks ahead."""
    stage.stand(player, x, 0.5, yaw, pitch)
    stage.hold(player, item)
    player.do("use main")


@case(2)
def waterlogging(t):
    for block, state in (("oak_fence", DRY), ("oak_slab", DRY), ("oak_stairs", DRY)):
        wet = f"if block ~ ~ ~ {block}[waterlogged=true]"
        for item in ("water_bucket", "cod_bucket"):
            t.both(f"{item} into {block}", [wet], [f"setblock ~ ~ ~ {block}[{state}]"], lambda s: pour(s, t.ben, item))


@case(3)
def buckets_beside_the_border(t):
    beside = ["setblock ~-1 ~ ~ stone"]
    water = "if block ~ ~ ~ water"
    t.both("water beside an outer block", [water], beside, lambda s: pour(s, t.ben, "water_bucket", 1.5, 90))
    t.both("lava beside an outer block", ["if block ~ ~ ~ lava"], beside, lambda s: pour(s, t.ben, "lava_bucket", 1.5, 90))
    t.both("taking water away", ["if block ~ ~ ~ air"], ["setblock ~ ~ ~ water"], lambda s: pour(s, t.ben, "bucket"))
    for block, pitch in (("rail", 38), ("skeleton_skull", 29)):
        gone = "if block ~ ~ ~ rail[waterlogged=true]" if block == "rail" else f"unless block ~ ~ ~ {block}"
        # The look meets its upper side; on any other one the water would land outside and flow in.
        t.both(f"water over a {block}", [gone], [f"setblock ~ ~ ~ {block}"], lambda s: pour(s, t.ben, "water_bucket", -1.5, -90, pitch))


@case(5)
def around_a_table(t):
    t.flag(use="allow")
    t.ben.do("sneak on")
    table = ["setblock ~ ~ ~ crafting_table"]

    def click(stage, item, how):
        # Sneaking, the eyes are lower.
        stage.stand(t.ben, -1.5, 0.5, -90, 8)
        stage.hold(t.ben, item)
        t.ben.do(how)

    on_top = "click main 2 0 0"
    t.both("a stone on a table", ["if block ~ ~1 ~ stone"], table, lambda s: click(s, "stone", on_top))
    t.both("water on a table", ["if block ~ ~1 ~ water"], table, lambda s: click(s, "water_bucket", "use main"))
    t.both("a fish on a table", ["if block ~ ~1 ~ water"], table, lambda s: click(s, "cod_bucket", "use main"))
    t.ben.do("sneak off")
    t.flag(use=None)


@case(6)
def burning(t):
    t.server.say("effect give Ben fire_resistance 60")

    def burn(stage):
        stage.stand(t.ben, -8.5, -6.5)
        while "data: -" in t.server.ask("data get entity Ben Fire", "entity data"):
            time.sleep(0.05)
        stage.stand(t.ben, 2.5, 0.5, y=0.3)
        time.sleep(0.4)

    fire = ["setblock ~-9 ~-1 ~-7 netherrack", "setblock ~-9 ~ ~-7 fire"]
    t.mode(t.ben, "survival")
    full = "setblock ~2 ~ ~ water_cauldron[level=3]"
    t.both("burning into a cauldron", ["unless block ~2 ~ ~ water_cauldron[level=3]"], [*fire, full], burn)
    snow = "setblock ~2 ~ ~ powder_snow"
    t.both("burning into powder snow", ["unless block ~2 ~ ~ powder_snow"], [*fire, snow], burn)
    t.mode(t.ben, "creative")


def sponge(t, inside):
    def place(stage):
        stage.stand(t.ben, -3.5, 0.5, -90, 45)
        stage.hold(t.ben, "sponge")
        t.ben.do("click main 3 -1 0")

    pool = ["fill ~-2 ~ ~-1 ~2 ~ ~1 stone", "setblock ~-1 ~ ~ air", "fill ~ ~ ~ ~1 ~ ~ water"]
    # The water runs into the hole first; the sponge takes its place.
    t.both("a sponge outside", ["if block ~1 ~ ~ air"], pool, place, inside=inside)


@case(7)
def sponge_open(t):
    sponge(t, True)


@case(7, "strict")
def sponge_strict(t):
    sponge(t, False)


@case(20)
def chest_beside_chest(t):
    place_chest(t, True)

    def look(stage):
        stage.stand(t.ben, -0.5, 2.5, 180, 40)
        stage.hold(t.ben, "air")
        start = len(t.ben.heard)
        t.ben.do("click main 0 0 -2")
        return "screen" in t.ben.heard[start:]

    joined = ["setblock ~-1 ~ ~ chest[facing=south,type=right]", "setblock ~ ~ ~ chest[facing=south,type=left]"]
    t.both("opening the outer half", None, joined, look)


def place_chest(t, inside):
    def place(stage):
        stage.stand(t.ben, -0.5, 2.5, 180, 40)
        stage.hold(t.ben, "chest")
        t.ben.do("click main 0 -1 -2")

    joins = ["if block ~-1 ~ ~ chest", "unless block ~ ~ ~ chest[type=single]"]
    t.both("a chest beside an inner one", joins, ["setblock ~ ~ ~ chest[facing=south]"], place, inside=inside)


@case(20, "strict")
def chest_beside_chest_strict(t):
    place_chest(t, False)


@case(36)
def on_plants(t):
    """Crops themselves give way to nothing any more, but grass does."""
    grass = "fill ~1 ~ ~ ~2 ~ ~ short_grass"

    def place(stage, item):
        stage.stand(t.ben, -1.5, 0.5, -90, 30)
        stage.hold(t.ben, item)
        t.ben.do("click main 3 0 0")

    for item in ("red_bed", "oak_door", "sunflower"):
        t.both(f"a {item} on plants", ["unless block ~1 ~ ~ short_grass"], [grass], lambda s: place(s, item))


@case(37)
def breaking_what_drops(t):
    box = "shulker_box{Items:[{Slot:0b,id:'minecraft:stone',count:1}]}"
    t.mode(t.ben, "survival")

    def smash(stage):
        stage.stand(t.ben, -1.5, 0.5)
        # Fast enough for a shulker box to break at the first hit.
        t.ben.do("break 3 0 0")

    t.server.say("effect give Ben haste 60 200 true")
    roots = ["setblock ~1 ~1 ~ dirt", "setblock ~1 ~ ~ hanging_roots"]
    for name, before in (("skeleton_skull", ["setblock ~1 ~ ~ skeleton_skull"]), ("hanging_roots", roots), ("shulker_box", [f"setblock ~1 ~ ~ {box}"])):
        t.server.say("item replace entity Ben hotbar.0 with netherite_pickaxe[enchantments={efficiency:5}]")
        t.both(f"breaking a {name}", [f"unless block ~1 ~ ~ {name}"], before, smash)
    t.server.say("effect clear Ben")
    t.mode(t.ben, "creative")


@case(38)
def last_eye(t):
    ring = [
        "fill ~2 ~ ~-1 ~2 ~ ~1 end_portal_frame[facing=east,eye=true]",
        "fill ~6 ~ ~-1 ~6 ~ ~1 end_portal_frame[facing=west,eye=true]",
        "fill ~3 ~ ~-2 ~5 ~ ~-2 end_portal_frame[facing=south,eye=true]",
        "fill ~3 ~ ~2 ~5 ~ ~2 end_portal_frame[facing=north,eye=true]",
        "setblock ~2 ~ ~ end_portal_frame[facing=east,eye=false]",
    ]
    t.mode(t.ben, "survival")

    def eye(stage):
        stage.stand(t.ben, -0.5, 0.5, -90, 30)
        stage.hold(t.ben, "ender_eye")
        t.ben.do("click main 3 0 0")
        return not t.server.ask("data get entity Ben SelectedItem", "entity data|Found no elements").count("ender_eye")

    t.both("the last eye of a portal", ["if block ~4 ~ ~ end_portal"], ring, eye)
    t.both("the last eye is used up", None, ring, eye)
    t.mode(t.ben, "creative")


@case(42)
def vehicles_over_the_border(t):
    def place(stage, item, how):
        stage.stand(t.ben, -2.5, 0.5, -90, 28)
        stage.hold(t.ben, item)
        t.ben.do(how)

    # A boat goes where the player looks, a minecart onto rails.
    boat = "if entity @e[type=oak_boat,distance=..5]"
    t.both("placing a boat inside", [boat], act=lambda s: place(s, "oak_boat", "use main"))
    cart = "if entity @e[type=minecart,distance=..5]"
    t.both("placing a minecart inside", [cart], ["setblock ~1 ~ ~ rail"], lambda s: place(s, "minecart", "click main 4 0 0"))


@case(32)
def bone_meal_outside(t):
    # `borders.py` does the same with a dispenser, far from others.
    def grow(stage):
        stage.stand(t.ben, -2.5, 0.5, -90, 50)
        stage.hold(t.ben, "bone_meal 64")
        for _ in range(12):
            t.ben.do("click main 2 -1 0")

    ground = ["fill ~-3 ~-1 ~-5 ~6 ~-1 ~5 {0}", "setblock ~-1 ~-1 ~ {0}"]
    for block in ("grass_block", "moss_block"):
        ground = [f"fill ~-3 ~-1 ~-6 ~6 ~-1 ~6 {'stone' if block == 'moss_block' else block}", f"setblock ~-1 ~-1 ~ {block}"]
        # As the plain ground and the air above it before.
        inside = "unless blocks ~ ~-1 ~-6 ~6 ~3 ~6 ~ ~5 ~-6 all"
        copy = [*ground, "clone ~ ~-1 ~-6 ~6 ~1 ~6 ~ ~5 ~-6"]
        t.both(f"bone meal on {block} outside", [inside.replace("~6 ~3 ~6", "~6 ~1 ~6")], copy, grow)
    sapling = ["setblock ~-1 ~ ~ oak_sapling", "clone ~ ~ ~-6 ~6 ~9 ~6 ~ ~ ~-6"]

    def tree(stage):
        stage.stand(t.ben, -2.5, 0.5, -90, 30)
        stage.hold(t.ben, "bone_meal 64")
        # Not every one works: of 12, one in a hundred times too few did.
        for _ in range(24):
            t.ben.do("click main 2 0 0")

    t.both("a sapling outside", ["unless blocks ~ ~2 ~-3 ~2 ~8 ~3 ~8 ~2 ~-3 all"], sapling[:1], tree)
