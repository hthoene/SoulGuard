"""Dispensers, pistons and falling blocks."""

import time

from tricks.frame import case

POWER = "setblock ~-1 ~1 ~ redstone_block"


def dispenser(item, count=1, place="~-1 ~ ~", facing="east"):
    return f"setblock {place} dispenser[facing={facing}]{{Items:[{{Slot:0b,id:'minecraft:{item}',count:{count}}}]}}"


def dispense(t, what, item, happens, before=(), **options):
    t.both(what, happens, [*before, dispenser(item)], lambda s: s.run(POWER), **options)


@case(1)
def fluids_and_fire(t):
    for item, block in (("water_bucket", "water"), ("lava_bucket", "lava"), ("powder_snow_bucket", "powder_snow"), ("cod_bucket", "water")):
        dispense(t, f"a dispenser with a {item}", item, [f"if block ~ ~ ~ {block}"])
    ground = ["setblock ~ ~-1 ~ netherrack"]
    dispense(t, "a dispenser with flint_and_steel", "flint_and_steel", ["if block ~ ~ ~ fire"], ground)


@case("dispensed things")
def things(t):
    for item, kind in (("armor_stand", "armor_stand"), ("cow_spawn_egg", "cow"), ("tnt", "tnt")):
        there = f"if entity @e[type={kind},distance=..4]"
        dispense(t, f"a dispenser with a {item}", item, [there])
    boat = "if entity @e[type=oak_boat,distance=..4]"
    dispense(t, "a dispenser with a boat on water", "oak_boat", [boat], ["fill ~ ~-1 ~-1 ~3 ~-1 ~1 water"])
    cart = "if entity @e[type=minecart,distance=..4]"
    dispense(t, "a dispenser with a minecart", "minecart", [cart], ["setblock ~ ~ ~ rail"])
    # An item can say itself what a dispenser does with it.
    def says(item, *steps):
        steps = ",".join(f"{{type:'minecraft:{step}'}}" for step in steps)
        return f"{item}',components:{{'minecraft:dispense_behavior':[{steps}]}},x:'"

    dispense(t, "a dispenser with a stone that is placed", says("stone", "place_block"), ["if block ~ ~ ~ stone"])
    dispense(t, "a dispenser with a stick that is TNT", says("stick", "spawn_tnt"), ["if entity @e[type=tnt,distance=..4]"])
    wood = ["setblock ~ ~-1 ~ netherrack"]
    dispense(t, "a dispenser with a stick that lights", says("stick", "ignite"), ["if block ~ ~ ~ fire"], wood)
    dressed = "if data entity @e[type=armor_stand,distance=..4,limit=1] equipment.head"
    stand = ["summon armor_stand ~0.5 ~ ~0.5"]
    dispense(t, "a dispenser with a helmet at an armour stand", "iron_helmet", [dressed], stand, items=True)


@case(48)
def shots_of_dispensers(t):
    frame = ["setblock ~3 ~ ~ stone", "summon item_frame ~2 ~ ~ {Facing:4b}"]
    cart = ["summon minecart ~2.5 ~ ~0.5"]
    cow = ["summon cow ~2.5 ~ ~0.5 {NoAI:1b,Health:0.1f}"]
    potion = "splash_potion',components:{'minecraft:potion_contents':{potion:'minecraft:harming'}},x:'"
    for name, item in (("fire charge", "fire_charge"), ("arrow", "arrow"), ("potion", potion)):
        for kind, before in (("item_frame", frame), ("minecart", cart), ("cow", cow)):
            if (name, kind) in (("potion", "item_frame"), ("potion", "minecart"), ("arrow", "minecart")):
                continue
            gone = f"unless entity @e[type={kind},distance=..6]"
            dispense(t, f"a dispenser shoots a {name} at a {kind}", item, [gone], before, items=True)
    pot = ["setblock ~2 ~ ~ decorated_pot"]
    dispense(t, "a dispenser shoots an arrow at a pot", "arrow", ["unless block ~2 ~ ~ decorated_pot"], pot)
    gone = ["unless entity @e[type=item_frame,distance=..8]"]
    within = ["setblock ~6 ~ ~ stone", "summon item_frame ~5 ~ ~ {Facing:4b}"]
    for item in ("snowball", "egg", "wind_charge", "fire_charge", "arrow"):
        if item in ("snowball", "egg", "wind_charge"):
            dispense(t, f"a dispenser shoots a {item} at a item_frame", item, gone, frame, items=True)
        own = [*within, dispenser(item, place="~2 ~ ~")]
        shoot = lambda s: s.run("setblock ~2 ~1 ~ redstone_block")
        t.both(f"a dispenser inside shoots a {item} at a item_frame", gone, own, shoot, inside=True)


@case(16)
def pistons(t):
    push = lambda s: s.run("setblock ~-4 ~ ~ redstone_block")
    line = ["setblock ~-3 ~ ~ {}[facing=east]", "fill ~-2 ~ ~ ~-1 ~ ~ gold_block"]
    for piston in ("piston", "sticky_piston"):
        t.both(f"a {piston} pushes in", ["if block ~ ~ ~ gold_block"], [line[0].format(piston), line[1]], push)
    for glue in ("slime_block", "honey_block"):
        # The glue goes along the border and drags the stone inside with it.
        side = ["setblock ~-1 ~2 ~-2 piston[facing=south]", f"setblock ~-1 ~2 ~-1 {glue}", "setblock ~ ~2 ~-1 gold_block"]
        power = lambda s: s.run("setblock ~-1 ~2 ~-3 redstone_block")
        t.both(f"{glue} drags a block along", ["unless block ~ ~2 ~-1 gold_block"], side, power)
    pull = ["setblock ~-3 ~ ~ redstone_block", "setblock ~-2 ~ ~ sticky_piston[facing=east]", "setblock ~ ~ ~ gold_block"]

    def retract(stage):
        time.sleep(0.4)
        stage.run("setblock ~-3 ~ ~ air")

    # Pushing the head into the border's last outer block needs nobody's leave.
    t.both("a sticky piston pulls out", ["unless block ~ ~ ~ gold_block"], pull, retract)


@case(17)
def pistons_denied(t):
    t.flag(pistons="deny")
    pull = ["setblock ~1 ~ ~ sticky_piston[facing=east,extended=true]", "setblock ~2 ~ ~ piston_head[facing=east,type=sticky]",
            "setblock ~3 ~ ~ gold_block", "setblock ~ ~ ~ redstone_block"]

    def retract(stage):
        time.sleep(0.3)
        stage.run("setblock ~ ~ ~ air")

    t.both("a sticky piston inside pulls", ["if block ~2 ~ ~ gold_block"], pull, retract)
    push = ["setblock ~1 ~ ~ piston[facing=east]", "setblock ~2 ~ ~ gold_block"]
    t.both("a piston inside pushes", ["if block ~3 ~ ~ gold_block"], push, lambda s: s.run("setblock ~ ~ ~ redstone_block"))
    t.flag(pistons=None)


def falls(block, more=""):
    return f"{{BlockState:{{Name:'minecraft:{block}'}},Time:1{more}}}"


@case(14)
def falling_in(t):
    throw = ",Motion:[0.35d,0d,0d]"
    for block in ("sand", "anvil", "dragon_egg", "red_concrete_powder"):
        landed = "unless blocks ~ ~ ~ ~12 ~ ~ ~ ~ ~4 all"
        drop = lambda s: s.run(f"summon falling_block ~-1.5 ~9 ~0.5 {falls(block, throw)}")
        t.both(f"{block} falls in", [landed], act=drop, wait=5, after=0.5, items=True)
        one = f"if entity @e[type=item,{t.home.inside()},nbt={{Item:{{id:'minecraft:{block}',count:1}}}}]"
        count = t.server.ask(f"execute if entity @e[type=item,{t.home.inside()}]", r"Test (passed|failed)")
        is_one = t.home.is_so(one) and count.endswith("Count: 1")
        t.note(f"{block} becomes one item", is_one, None, True, is_one)


@case(15)
def from_above(t):
    # The cellar ends at y 3. What hangs above it loses its hold.
    hanging = {
        "pointed_dripstone": ("stone", "pointed_dripstone[vertical_direction=down]"),
        "sulfur_spike": ("sulfur", "sulfur_spike[vertical_direction=down]"),
        "icicle": ("packed_ice", "icicle[vertical_direction=down]"),
        "scaffolding": ("scaffolding", "scaffolding[distance=0]"),
    }
    for name, (hold, block) in hanging.items():
        before = [f"setblock ~-9 ~8 ~ {hold}", f"setblock ~-9 ~7 ~ {block}"]
        cow = "summon cow ~-8.5 ~ ~0.5 {NoAI:1b,Health:0.1f}"
        fall = lambda s: s.run("setblock ~-9 ~8 ~ air")
        fallen = "unless block ~-9 ~7 ~ " + name
        t.both(f"{name} above comes loose", [fallen], before, fall, inside=True)
        if name == "scaffolding":
            t.both(f"{name} lands", ["if block ~-9 ~ ~ scaffolding"], [], lambda s: s.run(f"summon falling_block ~-8.5 ~7 ~0.5 {falls(name)}"), items=True)
        else:
            t.both(f"{name} hits a cow", ["unless entity @e[type=cow,distance=..12]"], [*before, cow], fall, items=True)


@case("sand through an end portal")
def through_a_portal(t):
    """Falls out in the End, where its other world has a region or none."""
    server = t.server
    server.ask("execute in minecraft:the_end run forceload add 90 -10 110 10", "force loaded|No chunks")
    region = "-w world_the_end portal"
    server.ask("rg define -w world_the_end -b 80,0,-20,120,200,20 portal", "portal is a region now")
    seen = {}
    for name in ("inside", "open"):
        if name == "open":
            server.ask(f"rg remove {region}", "portal is removed")
        server.say("execute in minecraft:the_end run kill @e[type=item]")
        server.say("execute in minecraft:the_end run fill 95 49 -5 105 60 5 air")
        t.open.clear()
        t.open.run("fill ~-1 ~ ~-1 ~1 ~ ~1 end_portal", f"summon falling_block ~0.5 ~8 ~0.5 {falls('sand')}")
        time.sleep(4)
        answer = server.ask("execute in minecraft:the_end run fill 95 40 -5 105 60 5 glass replace sand", "filled|No blocks")
        seen[name] = "Successfully" in answer
    t.note("sand comes out of a portal", seen["inside"], seen["open"], False, seen == {"inside": False, "open": True})
    t.open.clear()
