"""Mobs, and what is thrown at them."""

import time

from tricks.fighting import BEN, BROKEN, GLASS, STILL, WEAK, gone, shoot
from tricks.frame import case

COW = f"summon cow ~2.5 ~ ~0.5 {{{WEAK}}}"


@case("fireball")
def fireball(t):
    fly = lambda s: s.summon("fireball", -3, 1, 0, "Motion:[0.6d,0d,0d],acceleration_power:0.1d,ExplosionPower:1b")
    glass = ["setblock ~2 ~1 ~ glass"]
    t.both("a ghast's fireball from outside", ["unless block ~2 ~1 ~ glass"], glass, fly, items=True)
    inside = lambda s: s.summon("fireball", 0.5, 1, 0, "Motion:[0.6d,0d,0d],acceleration_power:0.1d,ExplosionPower:1b")
    t.both("a ghast's fireball inside", ["unless block ~2 ~1 ~ glass"], glass, inside, inside=True)
    t.flag(ghast_fireball="deny")
    t.both("a ghast's fireball, flag denies", ["unless block ~2 ~1 ~ glass"], glass, inside)
    t.flag(ghast_fireball=None)


@case("wither")
def wither(t):
    """It breaks blocks around itself after it was hurt."""

    def come(stage):
        id = stage.summon("wither", -4, 0, 0, "Invul:0,Silent:1b,Health:290f," + STILL)
        stage.server.say(f"tp {id} {stage.x + 3.5} {stage.y} {stage.z + 0.5}")
        time.sleep(0.2)
        for _ in range(3):
            stage.server.say(f"damage {id} 1 minecraft:player_attack by Ben")
            time.sleep(0.3)

    # It would soon be somewhere else, so it stands in a cage it cannot break. It has to see Ben, with
    # eyes almost three blocks up, and does not fit through the two slits.
    slits = [f"fill ~1 ~{y} ~-1 ~5 ~{y} ~2 air" for y in (0, 2)]
    before = ["fill ~1 ~-1 ~-1 ~5 ~4 ~2 barrier hollow", *slits, GLASS]
    # It hunts whoever hurts it, but nobody in creative mode. Then it counts as a member where it is.
    t.both("a wither that hunts nobody breaks blocks", [BROKEN], before, come, inside=True, wait=4)
    t.flag(wither_damage="deny")
    t.both("a wither, flag denies", [BROKEN], before, come, wait=4)
    t.flag(wither_damage=None)
    t.mode(t.ben, "survival")
    t.server.say("effect give Ben resistance 60 4")
    t.both("a wither that hunts Ben breaks blocks", [BROKEN], before, come, wait=4)
    t.server.say("effect clear Ben")
    t.mode(t.ben, "creative")


@case("dragon")
def dragon(t):
    def come(stage):
        stage.summon("ender_dragon", 3, 2, 0, "DragonPhase:0")

    # It belongs to the place where it is.
    glass = ["fill ~1 ~1 ~-2 ~5 ~4 ~2 glass"]
    t.both("a dragon breaks blocks", ["unless block ~3 ~2 ~ glass"], glass, come, inside=True, wait=5)
    t.flag(enderdragon_block_damage="deny")
    t.both("a dragon, flag denies", ["unless block ~3 ~2 ~ glass"], glass, come, wait=5)
    t.flag(enderdragon_block_damage=None)


@case("lingering potion")
def lingering(t):
    potion = "Item:{id:'minecraft:lingering_potion',count:1,components:{'minecraft:potion_contents':{potion:'minecraft:harming'}}}"
    act = lambda s: shoot(s, "lingering_potion", potion, x=0.5, y=1.5, speed="0.4d")
    t.both("Ben's lingering potion on a cow", [gone("cow")], [COW], act, wait=5, items=True)


@case("firework")
def firework(t):
    rocket = "LifeTime:6,Life:0,ShotAtAngle:1b,FireworksItem:{id:'minecraft:firework_rocket',count:1,components:{'minecraft:fireworks':{explosions:[{shape:'large_ball',colors:[I;255]}]}}}"
    act = lambda s: shoot(s, "firework_rocket", rocket, x=0.5, speed="0.3d")
    t.both("Ben's firework beside a cow", [gone("cow")], [COW], act)


@case("wolf")
def wolf(t):
    """Ben's tame wolf goes for whom Ben has hurt."""

    def bite(stage):
        id = stage.summon("wolf", 1, 0, 1, f"Owner:{BEN},Sitting:0b,Silent:1b")
        cow = stage.summon("cow", 2, 0, 0, "Health:0.1f," + STILL)
        time.sleep(0.1)
        stage.server.say(f"damage {cow} 1 minecraft:mob_attack by {id}")

    t.both("Ben's wolf bites a cow", [gone("cow")], act=bite, items=True)


@case("zombies at doors", "world")
def doors(t):
    """The door on the closed stage is kept by a setting, the one in the open by nothing but its material."""
    server = t.server
    server.say("difficulty hard")
    stage = t.open
    stage.clear()
    stage.run(
        "fill ~1 ~ ~-2 ~5 ~2 ~2 stone", "fill ~2 ~ ~-1 ~4 ~1 ~1 air", "fill ~5 ~ ~ ~5 ~1 ~ air",
        "setblock ~5 ~ ~ oak_door[half=lower,facing=west]", "setblock ~5 ~1 ~ oak_door[half=upper,facing=west]",
        "summon villager ~9.5 ~ ~0.5 {NoAI:1b}",
    )
    stage.summon("zombie", 3, 0, 0, "CanBreakDoors:1b,PersistenceRequired:1b,equipment:{head:{id:'minecraft:iron_helmet',count:1}}")
    server.ask("tick sprint 900", "Sprint completed|[Ss]print", 30)
    server.wait_for("Sprint completed", 40)
    is_broken = stage.is_so("unless block ~5 ~ ~ oak_door")
    t.note("a zombie breaks a door", is_broken, None, False, not is_broken)
    server.say("difficulty normal")


@case("exit portal")
def exit_portal(t):
    leaving_the_end(t, True)


@case("exit portal", "world")
def closed_exit(t):
    leaving_the_end(t, False)


def leaving_the_end(t, inside):
    """A dragon dies, and the way out of the End opens."""
    server = t.server
    end = "execute in minecraft:the_end"
    server.ask(f"{end} run forceload add -16 -16 16 16", "force loaded|No chunks")
    server.say("difficulty normal")
    server.say("effect give Ben resistance 60 4 true")
    server.say(f"{end} run tp Ben 0.5 90 20.5")
    has_come = f"{end} positioned 0 80 0 if entity @e[type=ender_dragon,distance=..300]"
    start = time.monotonic()
    while "passed" not in server.ask(has_come, "Test (passed|failed)"):
        if time.monotonic() > start + 60:
            raise ValueError("no dragon")
        time.sleep(0.5)
    server.say(f"{end} run kill @e[type=ender_dragon]")
    opens = False
    for _ in range(30):
        time.sleep(1)
        for y in range(50, 80):
            opens |= "passed" in server.ask(f"{end} if block 1 {y} 0 end_portal", "Test (passed|failed)")
        if opens:
            break
    is_gone = "failed" in server.ask(has_come, "Test (passed|failed)")
    server.say("effect clear Ben")
    t.home.stand(t.ben, -8.5, 9.5)
    t.note("the way out of the End opens", opens, None, inside, is_gone and opens == inside, "" if is_gone else "the dragon lives")


def slimes(t, inside):
    """A swamp at height 60, at night, with Anna 40 blocks below it so that mobs come. The last case here,
    since it spoils the ground."""
    server, (x, z) = t.server, (t.open.x, t.open.z - 12)
    server.ask(f"fill {x} 59 {z} {x + 30} 59 {z + 24} grass_block", "filled")
    server.say(f"fillbiome {x} 56 {z} {x + 30} 68 {z + 24} swamp")
    server.say("time set midnight")
    server.say(f"tp Anna {x + 15} 20 {z + 12}")
    for rule in ("spawn_mobs", "spawn_monsters"):
        server.say(f"gamerule {rule} true")
    # On the ground nothing shall come: it would leave no room.
    for west in (x - 140, x - 5):
        for north in (z - 140, z - 5):
            server.say(f"fill {west} -60 {north} {west + 134} -60 {north + 134} smooth_stone_slab")
    came = False
    for _ in range(20):
        server.say("kill @e[type=!player,type=!slime]")
        server.ask("tick sprint 400", "[Ss]print")
        server.wait_for("Sprint completed", 30, len(server.lines) - 2)
        came = "passed" in server.ask(f"execute if entity @e[type=slime,x={x},y=58,z={z},dx=30,dy=6,dz=24]", "Test (passed|failed)")
        if came:
            break
    for rule in ("spawn_mobs", "spawn_monsters"):
        server.say(f"gamerule {rule} false")
    server.say("kill @e[type=!player]")
    server.say("time set noon")
    server.ask(f"fill {x} 59 {z} {x + 30} 59 {z + 24} air", "filled")
    t.home.stand(t.anna, -8.5, 10.5)
    t.note("slimes above height 60", came, None, inside, came == inside)


@case("slimes")
def slimes_come(t):
    slimes(t, True)


@case("slimes", "world")
def slimes_stay_below(t):
    slimes(t, False)
