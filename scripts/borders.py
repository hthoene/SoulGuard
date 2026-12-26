"""What machines and nature may do at the border of a region, tried on a real server.

Everything is set up at once, then there is one wait for all of it. Each case has a twin in the
open, which shows that the server would do it.
"""

import time

# The ground of the flat world. Every case has rows of its own in the direction of z.
GROUND = -61
Y = GROUND + 1
AREA = (376, 200, 447, 359)

SETTINGS = """regions.high-frequency-flags = true
physics.no-physics-gravel = true
physics.disable-water-damage-blocks = ["torch"]
dynamics.disable-coral-block-fade = true
strict.sponges = true
strict.spreading = true
strict.hoppers-taking-items = true
strict.copper-golems = true
strict.jukeboxes = true
"""

DENIED = ("water-flow", "lava-flow", "fire-spread", "lava-fire", "leaf-decay", "crop-growth", "vine-growth",
          "soil-dry", "ice-melt", "snow-melt", "snowman-trails", "grass-growth")


def regions():
    def box(low, high):
        words = ("{{x: {}, y: {}, z: {}}}".format(*corner) for corner in (low, high))
        return "type: cuboid, min: {}, max: {}".format(*words)

    flags = ", ".join(f"{flag}: deny" for flag in DENIED)
    return f"""regions:
  vault: {{{box((410, -64, 200), (419, 99, 359))}}}
  attic: {{{box((400, -40, 200), (409, 99, 359))}}}
  still: {{{box((430, -64, 200), (439, 99, 359))}, flags: {{{flags}}}}}
"""


class Cases:
    """Collects what to set up and what has to be so afterwards."""

    def __init__(self):
        self.commands = []
        # What it is about, and conditions: which ones, and whether all of them together are met.
        self.probes = []
        self.last = []

    def block(self, x, y, z, kind):
        self.commands.append(f"setblock {x} {y} {z} {kind}")

    def at_last(self, command):
        """After everything else stands: what sets a case off."""
        self.last.append(command)

    def expect(self, what, *places):
        """`places` as (x, y, z, block, whether it is there)."""
        self.probes.append((what, [([f"block {x} {y} {z} {kind}"], is_so) for x, y, z, kind, is_so in places]))

    def expect_that(self, what, condition, is_so=True):
        self.probes.append((what, [([condition], is_so)]))

    def power(self, x, y, z):
        self.at_last(f"setblock {x} {y} {z} redstone_block")


def pistons(case, z):
    for x in (407, 390):
        case.block(x, Y, z, "piston[facing=east]")
        case.block(x + 1, Y, z, "stone")
        case.block(x + 2, Y, z, "gold_block")
        case.power(x - 1, Y, z)
    case.expect("a piston does not push into a region", (409, Y, z, "gold_block", True), (410, Y, z, "air", True))
    case.expect("a piston pushes in the open", (393, Y, z, "gold_block", True))
    z += 3
    case.block(412, Y, z, "piston[facing=west]")
    case.block(411, Y, z, "stone")
    case.power(413, Y, z)
    case.expect("a piston in a region pushes", (410, Y, z, "stone", True))
    z += 3
    case.block(409, Y, z, "piston[facing=east]")
    case.block(410, Y, z, "torch")
    case.power(408, Y, z)
    case.expect("a piston breaks nothing in a region", (410, Y, z, "torch", True))


def hoppers(case, z):
    items = "{Items:[{Slot:0b,id:'minecraft:diamond',count:3}]}"
    for x in (409, 390):
        case.block(x + 1, Y, z, "chest")
        case.at_last(f"setblock {x} {Y} {z} hopper[facing=east]{items}")
    case.expect("a hopper pushes nothing into a region and breaks", (410, Y, z, "chest{Items:[]}", True), (409, Y, z, "hopper", False))
    case.expect("a hopper pushes in the open", (391, Y, z, "chest{Items:[{id:'minecraft:diamond',count:3}]}", True))
    z += 3
    # From below: the attic begins at y -40.
    for x, y in ((405, -40), (390, -40)):
        case.block(x, y, z, "chest" + items)
        case.at_last(f"setblock {x} {y - 1} {z} hopper")
    case.expect("a hopper takes nothing out of a region", (405, -40, z, "chest" + items, True), (405, -41, z, "hopper", False))
    case.expect("a hopper takes in the open", (390, -41, z, "hopper" + items, True))
    z += 3
    case.block(412, Y, z, "hopper[facing=east]" + items)
    case.block(413, Y, z, "chest")
    case.expect("a hopper works inside a region", (413, Y, z, "chest" + items, True))
    z += 3
    for x in (409, 390):
        case.block(x, Y, z, "dropper[facing=east]" + items)
        case.block(x + 1, Y, z, "chest")
        case.power(x - 1, Y, z)
    case.expect("a dropper puts nothing into a region and stays", (409, Y, z, "dropper" + items, True))
    case.expect("a dropper works in the open", (391, Y, z, "chest{Items:[{id:'minecraft:diamond',count:1}]}", True))
    z += 3
    planks = "{Items:[{Slot:0b,id:'minecraft:oak_log',count:4}]}"
    for x in (409, 390):
        case.block(x, Y, z, "crafter[orientation=east_up]" + planks)
        case.block(x + 1, Y, z, "chest")
        case.power(x - 1, Y, z)
    case.expect("a crafter puts nothing into a region", (409, Y, z, "crafter" + planks, True), (410, Y, z, "chest{Items:[]}", True))
    case.expect("a crafter works in the open", (391, Y, z, "chest{Items:[{id:'minecraft:oak_planks',count:4}]}", True))


    z += 3
    case.block(409, Y, z, "chest[type=left,facing=north]")
    case.block(410, Y, z, "chest[type=right,facing=north]")
    case.at_last(f"setblock 408 {Y} {z} hopper[facing=east]{items}")
    case.expect("a double chest over a border belongs to both sides", (409, Y, z, "chest{Items:[]}", True), (408, Y, z, "hopper", False))
    z += 3
    for x in (404, 390):
        case.block(x, -41, z, "hopper")
        # Without it the item falls into the hopper, which is outside.
        case.block(x, -40, z, "white_carpet")
        case.at_last(f"summon item {x}.5 -39.8 {z}.5 {{Item:{{id:'minecraft:diamond',count:1}}}}")
    diamond = "hopper{Items:[{id:'minecraft:diamond'}]}"
    case.expect("a hopper takes up no items from a region", (404, -41, z, "hopper{Items:[]}", True))
    case.expect("a hopper takes up items in the open", (390, -41, z, diamond, True))


def is_bare(z, side, up):
    """Whether nothing stands in the region at its edge around this row: as in the air above."""
    low, high = f"410 {Y} {z - side}", f"413 {Y + up} {z + side}"
    return f"blocks {low} {high} 410 {Y + 30} {z - side} all"


def dispensers(case, z):
    def dispenser(x, y, z, facing, item, count=1):
        case.block(x, y, z, f"dispenser[facing={facing}]{{Items:[{{Slot:0b,id:'minecraft:{item}',count:{count}}}]}}")

    for x in (409, 390):
        dispenser(x, Y, z, "east", "powder_snow_bucket")
        case.power(x - 1, Y, z)
    case.expect("a dispenser places nothing in a region", (410, Y, z, "air", True))
    case.expect("a dispenser places in the open", (391, Y, z, "powder_snow", True))
    z += 3
    # Without a twin, which would blow up what is around it.
    dispenser(409, Y, z, "east", "tnt")
    case.power(408, Y, z)
    held = "dispenser{Items:[{id:'minecraft:tnt'}]}"
    case.expect("a dispenser lights no TNT in a region", (409, Y, z, held, True))
    z += 3
    # Bone meal reaches seven blocks.
    for x in (408, 390):
        dispenser(x, GROUND, z, "east", "bone_meal", 4)
        case.power(x, Y, z)
    held = "dispenser{{Items:[{{id:'minecraft:bone_meal',count:{}}}]}}"
    case.expect("bone meal from a dispenser makes grass beside a region", (408, GROUND, z, held.format(3), True))
    case.expect_that("it makes none in the region", is_bare(z, 1, 1))
    case.expect("bone meal from a dispenser makes grass in the open", (390, GROUND, z, held.format(3), True))
    z += 3
    for x in (409, 390):
        dispenser(x, Y, z, "east", "shears")
        case.commands.append(f"summon sheep {x + 1.5} {Y} {z + 0.5} {{NoAI:1b,Tags:[shorn{x}]}}")
        case.power(x - 1, Y, z)
    case.expect_that("a dispenser shears no sheep in a region", "entity @e[tag=shorn409,nbt={Sheared:0b}]")
    case.expect_that("a dispenser shears in the open", "entity @e[tag=shorn390,nbt={Sheared:1b}]")
    z += 3
    for x in (409, 390):
        dispenser(x, Y, z, "east", "flint_and_steel")
        # There it does not go out.
        case.block(x + 1, GROUND, z, "netherrack")
        case.power(x - 1, Y, z)
    case.expect("a dispenser lights no fire in a region", (410, Y, z, "air", True))
    case.expect("a dispenser lights a fire in the open", (391, Y, z, "fire", True))


def falling(case, z):
    # It lands some blocks further east.
    sand = "{BlockState:{Name:'minecraft:sand'},Time:1,Motion:[0.35d,0.0d,0.0d]}"
    for x in (408, 384):
        case.at_last(f"summon falling_block {x}.5 {Y + 12} {z}.5 {sand}")

    def is_empty(x):
        """As the row beside it."""
        return f"blocks {x} {Y} {z} {x + 9} {Y} {z} {x} {Y} {z + 1} all"

    case.expect_that("sand from outside does not land in a region", is_empty(410))
    case.expect_that("it drops instead", f"entity @e[type=item,x=410,y={Y - 1},z={z - 2},dx=9,dy=4,dz=4,nbt={{Item:{{id:'minecraft:sand'}}}}]")
    case.expect_that("sand lands in the open", is_empty(385), False)
    z += 5
    case.at_last(f"setblock 412 {Y + 6} {z} sand")
    case.expect("sand from a region lands in it", (412, Y, z, "sand", True))
    z += 3
    case.at_last(f"setblock 390 {Y + 6} {z} gravel")
    case.expect("gravel hangs in the air, a setting says", (390, Y + 6, z, "gravel", True))


def fluids(case, z):
    for fluid in ("water", "lava"):
        # In a channel, so that no row reaches another.
        for x in (406, 426):
            case.commands.append(f"fill {x} {Y} {z - 1} {x + 9} {Y} {z + 1} stone")
            case.commands.append(f"fill {x + 1} {Y} {z} {x + 8} {Y} {z} air")
            case.at_last(f"setblock {x + 3} {Y} {z} {fluid}")
        case.expect(f"{fluid} flows into a region without a flag", (410, Y, z, fluid, True))
        case.expect(f"{fluid} does not flow where the flag forbids it", (428, Y, z, fluid, True), (430, Y, z, "air", True))
        z += 4
    for x in (406, 384):
        case.commands.append(f"fill {x} {Y} {z - 1} {x + 7} {Y} {z + 1} stone")
        case.commands.append(f"fill {x + 1} {Y} {z} {x + 6} {Y} {z} water")
        case.at_last(f"setblock {x + 2} {Y} {z} sponge")
    case.expect("a sponge leaves the water in a region", (411, Y, z, "water[level=0]", True), (407, Y, z, "water[level=0]", False))
    case.expect("a sponge soaks up water in the open", (389, Y, z, "water", False))
    z += 4
    case.commands.append(f"fill 384 {Y} {z - 1} 392 {Y} {z + 1} stone")
    case.commands.append(f"fill 385 {Y} {z} 391 {Y} {z} air")
    case.block(389, Y, z, "torch")
    case.block(385, Y, z, "redstone_wire")
    case.at_last(f"setblock 387 {Y} {z} water")
    case.expect("water washes no torch away, a setting says", (389, Y, z, "torch", True), (385, Y, z, "redstone_wire", False))


def nature(case, z):
    """Random ticks, in the still region and in the open."""
    for x in (434, 384):
        case.block(x, GROUND, z, "netherrack")
        for step in (-1, 1):
            case.block(x + step, Y, z, "oak_leaves[persistent=true]")
            case.block(x, Y, z + step, "oak_leaves[persistent=true]")
        case.block(x, Y + 1, z, "oak_leaves[persistent=true]")
        case.at_last(f"setblock {x} {Y} {z} fire")
        case.block(x + 1, Y, z + 5, "oak_leaves[persistent=false,distance=7]")
        case.block(x + 1, GROUND, z + 8, "farmland[moisture=7]")
        case.block(x + 1, Y, z + 8, "wheat")
        case.block(x + 1, GROUND, z + 11, "farmland")
        case.block(x + 1, Y, z + 14, "snow")
        case.block(x + 1, Y + 1, z + 14, "glowstone")
        # The water stays where it is.
        case.commands.append(f"fill {x} {Y} {z + 16} {x + 2} {Y} {z + 18} stone")
        case.block(x + 1, Y, z + 17, "ice")
        case.block(x + 1, Y + 1, z + 17, "glowstone")
        case.block(x + 1, GROUND, z + 20, "dirt")
    for x, is_still in ((434, True), (384, False)):
        where = "where flags forbid it" if is_still else "in the open"
        no = " not" if is_still else ""
        # Which ones burn is left to chance.
        leaves = [(x + step, Y, z) for step in (-1, 1)] + [(x, Y, z + step) for step in (-1, 1)] + [(x, Y + 1, z)]
        all_there = ["block {} {} {} oak_leaves".format(*place) for place in leaves]
        case.probes.append((f"leaves do{no} burn {where}", [(all_there, is_still)]))
        case.expect(f"leaves do{no} decay {where}", (x + 1, Y, z + 5, "oak_leaves", is_still))
        case.expect(f"wheat does{no} grow {where}", (x + 1, Y, z + 8, "wheat[age=0]", is_still))
        case.expect(f"farmland does{no} dry {where}", (x + 1, GROUND, z + 11, "farmland", is_still))
        case.expect(f"ice does{no} melt {where}", (x + 1, Y, z + 17, "ice", is_still))
        case.expect(f"snow does{no} melt {where}", (x + 1, Y, z + 14, "snow", is_still))
        case.expect(f"grass does{no} spread {where}", (x + 1, GROUND, z + 20, "dirt", is_still))
    # Leaves reach two blocks at least. This sapling needs no luck twice.
    for x, where in ((409, "beside a region"), (386, "in the open"), (434, "in a region")):
        case.block(x, Y, z + 26, "oak_sapling[stage=1]")
        case.expect(f"a tree grows {where}", (x, Y, z + 26, "oak_log", True))
    case.expect_that("the one beside a region grows only outside", is_bare(z + 26, 3, 12))
    # Grass comes only from the west, for the region from outside.
    for x, is_kept, where in ((410, True, "does not spread into a region"), (390, False, "spreads in the open")):
        case.commands.append(f"fill {x} {GROUND} {z + 46} {x + 1} {GROUND} {z + 48} stone")
        case.block(x, GROUND, z + 47, "dirt")
        case.expect(f"grass {where}", (x, GROUND, z + 47, "dirt", is_kept))
    case.at_last(f"setblock 390 {Y} {z + 30} brain_coral_block")
    case.expect("coral stays without water, a setting says", (390, Y, z + 30, "brain_coral_block", True))


def light(player, server, check):
    """A player with flint and steel."""
    server.ask(f"item replace entity {player.name} hotbar.0 with flint_and_steel", "Replaced")
    for x, may in ((414, False), (388, True)):
        player.go(x + 0.5, Y, 350.5)
        heard = player.do("click main 1 -1 0")
        answer = server.ask(f"execute if block {x + 1} {Y} 350 fire", r"Test (passed|failed)")
        told = [text for text in heard if "SoulGuard »" in text]
        check(("passed" in answer) == may and len(told) == (not may), f"{player.name} may {'' if may else 'not '}light a fire: {told}")


def test_borders(server, file, check):
    """`file` is the regions.yml of the world, which has these SETTINGS."""
    file.write_text(regions())
    server.ask("rg load -f -w world", r"world is loaded\. Regions: 3\.")
    server.ask("forceload add {} {} {} {}".format(*AREA), "force loaded")
    while "failed" in server.ask(f"execute if loaded {AREA[2]} 0 {AREA[3]}", r"Test (passed|failed)"):
        time.sleep(0.1)
    # Fire spreads only near players otherwise.
    server.ask("gamerule fire_spread_radius_around_player -1", "set to")
    case = Cases()
    for add, z in ((pistons, 203), (hoppers, 218), (dispensers, 243), (falling, 270), (fluids, 288), (nature, 308)):
        add(case, z)
    start = len(server.lines)
    for command in case.commands + case.last:
        server.say(command)
    server.ask("weather clear", "[Ww]eather")
    server.ask("gamerule random_tick_speed 600", "set to")
    server.ask("tick query", "[Pp]ercentiles")
    time.sleep(12)
    wrong = [line for line in server.lines[start:] if "Unknown" in line or "<--[HERE]" in line or "/ERROR]" in line]
    check(not wrong, f"all commands are right {wrong}")

    def misses(probe):
        """What is not as expected, or None."""
        what, conditions = probe
        for together, is_so in conditions:
            answers = [server.ask(f"execute if {one}", r"Test (passed|failed)|<--\[HERE\]") for one in together]
            if all("passed" in answer for answer in answers) != is_so:
                return f"{what}: {together} {answers}"
        return None

    # What grows, burns or melts does so by chance, and later on a busy machine. What has happened
    # against a flag stays wrong however long one waits.
    until = time.monotonic() + 40
    left = [(probe, misses(probe)) for probe in case.probes]
    while (left := [(probe, missed) for probe, missed in left if missed]) and time.monotonic() < until:
        time.sleep(1)
        left = [(probe, misses(probe)) for probe, _ in left]
    failed = [missed for _, missed in left if missed]
    server.ask("gamerule random_tick_speed 3", "set to")
    for what, _ in case.probes:
        if not any(missed.startswith(f"{what}: ") for missed in failed):
            check(True, what)
    check(not failed, "nothing crosses a border: " + "\n    ".join(failed) if failed else "all borders hold")
