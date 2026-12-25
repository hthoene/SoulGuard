"""What grows, spreads, freezes and hardens."""

import time

from tricks.frame import case


def ticks(t, speed=600):
    t.server.say(f"gamerule random_tick_speed {speed}")


@case(49)
def frost(t):
    t.flag(frosted_ice_form="deny")
    pond = ["fill ~-6 ~-1 ~-3 ~8 ~-1 ~3 water"]

    def walk(stage):
        stage.hold(t.ben, "diamond_boots[enchantments={frost_walker:2}]", "armor.feet")
        t.mode(t.ben, "survival")
        stage.stand(t.ben, -4.5, 0.5)
        for step in range(6):
            stage.stand(t.ben, -4.5 + step, 0.5)

    t.both("frost walker over water", ["if block ~ ~-1 ~ frosted_ice"], pond, walk)
    t.server.say("item replace entity Ben armor.feet with air")
    t.flag(frosted_ice_form=None)

    def stamp(stage):
        stage.stand(t.ben, 2.5, 0.5, y=0.1)
        time.sleep(4)

    ice = ["fill ~1 ~-1 ~-1 ~4 ~-1 ~1 brittle_ice"]
    t.both("standing on brittle ice", ["unless block ~2 ~-1 ~ brittle_ice[age=0]"], ice, stamp)
    t.mode(t.ben, "creative")


def melon(t, inside):
    stem = ["setblock ~-1 ~-1 ~ farmland[moisture=7]", "setblock ~-1 ~ ~ melon_stem[age=7]", "setblock ~-2 ~ ~ stone",
            "setblock ~-1 ~ ~-1 stone", "setblock ~-1 ~ ~1 stone"]
    ticks(t, 1000)
    grown = "if block ~ ~ ~ melon"
    t.both("a melon grows over the border", [grown], stem, lambda stage: t.sprint(stage, 400, grown), inside=inside)
    ticks(t, 0)


@case("melon")
def melon_open(t):
    melon(t, True)


@case("melon", "strict")
def melon_strict(t):
    melon(t, False)


def egg(t, inside):
    """It jumps up to fifteen blocks away, to either side."""

    def jump(stage):
        stage.stand(t.ben, -3.5, 0.5)
        stage.hold(t.ben, "air")
        for _ in range(12):
            stage.run("fill ~-20 ~ ~-12 ~-1 ~8 ~12 air replace dragon_egg", "setblock ~-1 ~ ~ dragon_egg")
            t.ben.do("click main 3 0 0")
            answer = t.server.ask(f"{stage.around} run fill ~ ~ ~-12 ~15 ~8 ~12 air replace dragon_egg", "filled|No blocks")
            if "Successfully" in answer:
                return True
        return False

    t.both("a dragon egg jumps in", None, act=jump, inside=inside)


@case("dragon egg")
def egg_open(t):
    egg(t, True)


@case("dragon egg", "strict")
def egg_strict(t):
    egg(t, False)


@case("snow golem")
def snow_golem(t):
    t.flag(snowman_trails="deny")
    cold = ["fillbiome ~ ~-1 ~-3 ~8 ~4 ~3 snowy_plains"]
    golem = lambda s: s.summon("snow_golem", 3, 0, 0, "NoAI:0b")
    count = "unless blocks ~ ~ ~-6 ~10 ~ ~6 ~ ~6 ~-6 all"
    t.both("a snow golem leaves a trail", [count], cold, golem, wait=6)
    t.flag(snowman_trails=None)
    for stage in t.stages:
        stage.run("fillbiome ~ ~-1 ~-3 ~8 ~4 ~3 plains")


@case("copper")
def copper(t):
    t.flag(copper_fade="deny")
    ticks(t, 4000)
    before = ["fill ~1 ~ ~ ~1 ~ ~ copper_block"]
    t.both("copper weathers", ["unless block ~1 ~ ~ copper_block"], before, wait=15)
    ticks(t, 0)
    t.flag(copper_fade=None)


@case("sculk")
def sculk(t):
    t.flag(sculk_growth="deny")
    before = ["setblock ~3 ~ ~ sculk_catalyst", "fill ~1 ~-1 ~-3 ~7 ~-1 ~3 stone"]

    def die(stage):
        cow = stage.summon("pig", 4, 0, 1, "NoAI:1b")
        # It needs somebody who kills it to be worth experience.
        t.server.say(f"damage {cow} 99 minecraft:player_attack by Ben")

    t.both("sculk spreads", ["unless blocks ~1 ~-1 ~-3 ~7 ~-1 ~3 ~1 ~-3 ~-3 all"],
           [*before, "fill ~1 ~-3 ~-3 ~7 ~-3 ~3 stone"], die, wait=8)
    t.flag(sculk_growth=None)


@case("lava hardens")
def hardening(t):
    t.flag(lava_harden="deny")
    before = ["fill ~1 ~ ~-1 ~4 ~ ~1 stone", "fill ~2 ~ ~ ~3 ~ ~ air", "setblock ~3 ~ ~ lava"]
    t.both("lava becomes obsidian", ["if block ~3 ~ ~ obsidian"], before, lambda s: s.run("setblock ~2 ~ ~ water"))
    t.flag(lava_harden=None)


@case(35)
def portal(t):
    """The other side would be built in a region of the Nether."""
    server = t.server
    x, z = t.open.x // 8, t.open.z // 8
    server.ask(f"rg define -w world_nether -b {x - 40},0,{z - 40},{x + 40},127,{z + 40} beyond", "beyond is a region now")
    server.say("gamerule players_nether_portal_creative_delay 1")
    seen = {}
    for name in ("inside", "open"):
        if name == "open":
            server.ask("rg remove -w world_nether beyond", "beyond is removed")
        t.open.clear()
        t.open.stand(t.ben, 6.5, 0.5)
        t.open.run("fill ~ ~ ~-1 ~ ~4 ~2 obsidian", "fill ~ ~1 ~ ~ ~3 ~1 nether_portal[axis=z]")
        time.sleep(0.3)
        t.open.stand(t.ben, 0.5, 0.5, y=1)
        time.sleep(5)
        there = "execute in minecraft:the_nether if entity @a[name=Ben,distance=0..]"
        seen[name] = "passed" in server.ask(there, "Test (passed|failed)")
        t.home.stand(t.ben, -8.5, 0.5)
    t.note("a portal opens beyond", seen["inside"], seen["open"], False, seen == {"inside": False, "open": True})
    t.open.clear()


def only_over_stone(ground):
    """Settings that name stone: on the closed stage lies something else."""
    return lambda stage: [line.format("gold_block" if stage.name == "home" else "stone") for line in ground]


@case("lava-spread-blocks", "world")
def lava_over_blocks(t):
    ditch = ["fill ~-3 ~ ~-1 ~4 ~ ~1 stone", "fill ~-2 ~ ~ ~3 ~ ~ air", "fill ~-2 ~-1 ~ ~3 ~-1 ~ {}"]
    t.both("lava flows only over stone", ["if block ~ ~ ~ lava"], only_over_stone(ditch), lambda s: s.run("setblock ~-1 ~ ~ lava"), wait=4)


@case("snow-fall-blocks", "world")
def snow_over_blocks(t):
    ground = ["fill ~ ~-1 ~-3 ~8 ~-1 ~3 {}"]
    for stage in t.stages:
        stage.run("fillbiome ~ ~-1 ~-3 ~8 ~4 ~3 snowy_plains")
    t.server.say("weather rain")
    ticks(t, 600)
    t.both("snow lies only on stone", ["unless blocks ~ ~ ~-3 ~8 ~ ~3 ~ ~5 ~-3 all"], only_over_stone(ground), wait=20)
    ticks(t, 0)
    t.server.say("weather clear")
    for stage in t.stages:
        stage.run("fillbiome ~ ~-1 ~-3 ~8 ~4 ~3 plains")
