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

    # It hunts whoever hurts it, and then Ben, who may not, would be behind it.
    t.both("a wither breaks blocks", [BROKEN], [GLASS], come, wait=4)
    t.flag(wither_damage="deny")
    t.both("a wither, flag denies", [BROKEN], [GLASS], come, wait=4)
    t.flag(wither_damage=None)


@case("dragon")
def dragon(t):
    def come(stage):
        stage.summon("ender_dragon", 3, 2, 0, "DragonPhase:0")

    t.both("a dragon breaks blocks", ["unless block ~3 ~2 ~ glass"], ["fill ~1 ~1 ~-2 ~5 ~4 ~2 glass"], come, inside=True, wait=5,
           why="(known gap: Soulshale has no event for the dragon's blocks)")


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
