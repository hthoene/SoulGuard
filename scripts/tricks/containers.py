"""Containers, hoppers and items."""

import time

from tricks.frame import case

DIAMONDS = "{Items:[{Slot:0b,id:'minecraft:diamond',count:3}]}"


def opens(t, player=None):
    """Whether something opens when the player does this."""
    player = player or t.ben

    def of(stage, act):
        start = len(player.heard)
        act(stage)
        return "screen" in player.heard[start:]

    return of


@case(18)
def hoppers(t):
    # Under a chest of the attic, whose floor is at y 4.
    before = [f"setblock ~-17 ~4 ~ chest{DIAMONDS}"]
    hopper = lambda s: s.run("setblock ~-17 ~3 ~ hopper")
    t.both("a hopper below a chest", ["unless block ~-17 ~4 ~ chest" + DIAMONDS], before, hopper)
    t.both("the refused hopper stays", ["if block ~-17 ~3 ~ hopper"], before, hopper, after=1)
    joined = [
        "setblock ~-1 ~1 ~ chest[type=left,facing=north]",
        f"setblock ~ ~1 ~ chest[type=right,facing=north]{DIAMONDS}",
    ]
    under = lambda s: s.run("setblock ~-1 ~ ~ hopper")
    # The refused hopper drops, and can roll over the border.
    t.both("a hopper below the outer half", ["unless block ~ ~1 ~ chest" + DIAMONDS], joined, under, items=True)
    for name, block in (("dropper", f"dropper[facing=east]{DIAMONDS}"), ("crafter", "crafter[orientation=east_up]{Items:[{Slot:0b,id:'minecraft:oak_log',count:4}]}")):
        chest = [f"setblock ~-1 ~ ~ {block}", "setblock ~ ~ ~ chest"]
        full = "if data block ~ ~ ~ Items[0]"
        t.both(f"a {name} into a chest", [full], chest, lambda s: s.run("setblock ~-1 ~1 ~ redstone_block"))


@case(19)
def hopper_minecarts(t):
    chest = [f"setblock ~1 ~1 ~ chest{DIAMONDS}", "fill ~-4 ~-1 ~ ~1 ~-1 ~ redstone_block",
             "fill ~-4 ~ ~ ~ ~ ~ powered_rail[shape=east_west,powered=true]", "setblock ~1 ~ ~ rail[shape=east_west]", "setblock ~2 ~ ~ stone"]
    taken = "unless block ~1 ~1 ~ chest" + DIAMONDS
    roll = lambda s: s.summon("hopper_minecart", -3, 0, 0, "Motion:[0.3d,0d,0d]")
    t.both("a hopper minecart rolls under a chest", [taken], chest, roll, wait=5, after=1)

    def place(stage):
        stage.stand(t.anna, -1.5, 0.5, -90, 30)
        stage.hold(t.anna, "hopper_minecart")
        t.anna.do("click main 3 0 0")

    here = [f"setblock ~1 ~1 ~ chest{DIAMONDS}", "setblock ~1 ~ ~ rail[shape=east_west]"]
    t.both("a hopper minecart of a member", [taken], here, place, after=1)


@case(21)
def opening(t):
    opened = opens(t)

    def click(stage, item="air", how="click main 3 0 0"):
        stage.stand(t.ben, -1.5, 0.5, -90, 30)
        stage.hold(t.ben, item)
        t.ben.do(how)

    def being(stage, kind, data=""):
        id = stage.summon(kind, 1, 0, 0, data)
        stage.stand(t.ben, -1.5, 0.5, -90, 30)
        stage.hold(t.ben, "air")
        t.ben.do("sneak on")
        t.touch(t.ben, id)
        t.ben.do("sneak off")

    for kind in ("chest_minecart", "oak_chest_boat"):
        t.both(f"opening a {kind}", None, act=lambda s: opened(s, lambda s: being(s, kind)))
    t.both("opening a shulker box", None, ["setblock ~1 ~ ~ shulker_box"], lambda s: opened(s, click))
    pot = "if data block ~1 ~ ~ item"
    t.both("a stone into a pot", [pot], ["setblock ~1 ~ ~ decorated_pot"], lambda s: click(s, "stone"))
    face = "against main 3 0 0 4"
    shelf = "if data block ~1 ~ ~ Items[0]"
    t.both("a stone onto a shelf", [shelf], ["setblock ~1 ~ ~ oak_shelf[facing=west]"], lambda s: click(s, "stone", face))
    books = ["setblock ~1 ~ ~ chiseled_bookshelf[facing=west]"]
    t.both("a book into a bookshelf", [shelf], books, lambda s: click(s, "book", face))
    lectern = ["setblock ~1 ~ ~ lectern"]
    t.both("a book onto a lectern", ["if block ~1 ~ ~ lectern[has_book=true]"], lectern, lambda s: click(s, "writable_book"))
    t.both("a flower into a pot", ["unless block ~1 ~ ~ flower_pot"], ["setblock ~1 ~ ~ flower_pot"], lambda s: click(s, "poppy"))
    put = "if block ~1 ~ ~ shulker_box"
    t.both("a shulker box by hand", [put], act=lambda s: click(s, "shulker_box", "click main 3 -1 0"))
    dispenser = ["setblock ~-1 ~ ~ dispenser[facing=east]{Items:[{Slot:0b,id:'minecraft:shulker_box',count:1}]}"]
    t.both("a shulker box by a dispenser", ["if block ~ ~ ~ shulker_box"], dispenser, lambda s: s.run("setblock ~-1 ~1 ~ redstone_block"))


def items_above(t, inside):
    before = ["setblock ~-17 ~3 ~ hopper", "setblock ~-17 ~4 ~ white_carpet"]
    item = "{Item:{id:'minecraft:diamond',count:1}}"
    drop = lambda s: s.run(f"summon item ~-16.5 ~4.2 ~0.5 {item}")
    taken = "if data block ~-17 ~3 ~ Items[0]"
    t.both("a hopper takes up an item from above", [taken], before, drop, inside=inside, after=1)


@case(22)
def items_open(t):
    items_above(t, True)


@case(22, "strict")
def items_strict(t):
    items_above(t, False)


@case(23)
def golems(t):
    held = "NoAI:1b,Health:1f,equipment:{mainhand:{id:'minecraft:diamond',count:1}}"
    golem = "@e[type=copper_golem,distance=..6,limit=1]"

    def meet(stage, act):
        id = stage.summon("copper_golem", 1, 0, 0, held)
        stage.stand(t.ben, -1.5, 0.5)
        stage.hold(t.ben, "air")
        act(t.ben, id)

    t.both("clicking a golem", [f"unless data entity {golem} equipment.mainhand"], act=lambda s: meet(s, t.touch), items=True)

    def smash(player, id):
        t.server.ask("item replace entity Ben hotbar.0 with netherite_sword", "Replaced")
        # Right after the change of the weapon a hit is too weak.
        time.sleep(1)
        t.hit(player, id)

    t.both("hitting a golem", [f"unless entity {golem}"], act=lambda s: meet(s, smash), items=True)


def carrying(t, inside):
    """A golem that was built outside empties a copper chest inside."""
    before = ["setblock ~2 ~ ~ copper_chest{Items:[{Slot:0b,id:'minecraft:diamond',count:1}]}", "setblock ~-4 ~ ~ chest"]

    def golem(stage):
        stage.summon("copper_golem", -2, 0, 2)
        # It takes its time between two chests.
        t.sprint(stage, 2400, out)

    out = "if data block ~-4 ~ ~ Items[0]"
    t.both("a copper golem carries a diamond out", [out], before, golem, inside=inside)


@case(36)
def carrying_open(t):
    carrying(t, True)


@case(36, "strict")
def carrying_strict(t):
    carrying(t, False)


def discs(t, inside):
    """A jukebox outside below a chest inside, empty and with a disc whose song ends."""
    disc = "{{id:'minecraft:music_disc_{}',count:1}}".format
    chest = f"setblock ~-17 ~4 ~ chest{{Items:[{{Slot:0b,{disc('cat')[1:]}]}}"
    has = "if data block ~-17 ~3 ~ RecordItem{{id:'minecraft:music_disc_{}'}}".format
    before = ["setblock ~-17 ~3 ~ jukebox"]
    t.both("a jukebox takes a disc", [has("cat")], before, lambda s: s.run(chest), inside=inside, after=1)

    def end(stage):
        # Only now, since time passes for the other stage as well. The shortest song: 71 seconds.
        stage.run(playing, chest)
        t.sprint(stage, 2400, has("cat"))
        # Later it swaps again.
        return stage.is_so(has("cat"))

    playing = f"setblock ~-17 ~3 ~ jukebox{{RecordItem:{disc('11')},ticks_since_song_started:1L}}"
    t.both("a jukebox swaps its disc", None, act=end, inside=inside)


@case(38)
def playing_open(t):
    discs(t, True)


@case(38, "strict")
def playing_strict(t):
    discs(t, False)


@case(4, "strict")
def flowing_strict(t):
    flowing(t, False)


@case(4)
def flowing_open(t):
    flowing(t, True)


def flowing(t, inside):
    for fluid in ("water", "lava"):
        ditch = ["fill ~-3 ~ ~-1 ~4 ~ ~1 stone", "fill ~-2 ~ ~ ~3 ~ ~ air"]
        flow = lambda s: s.run(f"setblock ~-1 ~ ~ {fluid}")
        t.both(f"{fluid} flows in", [f"if block ~ ~ ~ {fluid}"], ditch, flow, inside=inside, wait=4)
        time.sleep(0.1)
