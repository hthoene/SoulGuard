"""Ways into a region that nobody may enter: on foot, riding, by teleport."""

import time

from tricks.frame import case

# A selector takes whoever reaches into it, and players are 0.6 wide.
BEN = "positioned ~0.3 ~-2 ~-12 if entity @a[name=Ben,dx=14.4,dy=12,dz=24]"
STILL = "Silent:1b"


def stays_in(stage):
    """Whether Ben is still inside after a while. Some ways in are undone only afterwards."""
    end = time.monotonic() + 2
    while time.monotonic() < end:
        if not stage.is_so(BEN):
            return False
        time.sleep(0.2)
    return True


def comes_in(t, what, act, before=(), wait=0.5, **options):
    """Whether Ben is inside after it, asked on each stage before the other one has its turn."""

    def come(stage):
        act(stage)
        time.sleep(wait)
        is_in = stage.is_so(BEN)
        t.server.say("ride Ben dismount")
        time.sleep(0.2)
        return is_in and stays_in(stage)

    t.both(what, None, before, come, **options)


def ridden(kind, data=""):
    """Ben gets on outside and steers it in, as far as the server lets him."""

    def act(t, stage):
        id = stage.summon(kind, -4, 0, 0, data)
        stage.stand(t.ben, -5.5, 0.5)
        stage.server.say(f"ride Ben mount {id}")
        time.sleep(0.2)
        for step in range(24):
            t.ben.send(f"drive {stage.x - 3.5 + step * 0.25} {stage.y} {stage.z + 0.5}")
            time.sleep(0.05)
        time.sleep(0.2)

    return act


@case(33)
def riding(t):
    t.flag(entry="deny")
    saddle = "equipment:{saddle:{id:'minecraft:saddle',count:1}}"
    for kind, data in (
        ("oak_boat", ""),
        ("horse", f"Tame:1b,{saddle},{STILL}"),
        ("camel", f"{saddle},{STILL}"),
        ("pig", f"{saddle},{STILL}"),
        ("strider", f"{saddle},{STILL}"),
        ("nautilus", f"Tame:1b,{saddle},{STILL}"),
        ("happy_ghast", f"equipment:{{body:{{id:'minecraft:red_harness',count:1}}}},{STILL}"),
    ):
        act = ridden(kind, data)
        t.home.hold(t.ben, {"pig": "carrot_on_a_stick", "strider": "warped_fungus_on_a_stick"}.get(kind, "air"))
        comes_in(t, f"Ben rides in on a {kind}", lambda s: act(t, s))

    def steered(stage):
        """Ben sits behind Anna, who may come in."""
        id = stage.summon("oak_boat", -4, 0, 0)
        for player in (t.anna, t.ben):
            stage.stand(player, -5.5, 0.5)
            stage.server.say(f"ride {player.name} mount {id}")
        time.sleep(0.2)
        for step in range(24):
            t.anna.send(f"drive {stage.x - 3.5 + step * 0.25} {stage.y} {stage.z + 0.5}")
            time.sleep(0.05)
        time.sleep(0.2)
        came[stage] = stage.is_so(BEN.replace("Ben", "Anna"))
        t.server.say("ride Anna dismount")
        t.home.stand(t.anna, -8.5, 10.5)

    came = {}
    comes_in(t, "Ben comes in in Anna's boat", steered)
    t.note("Anna goes on without Ben", came[t.home], came[t.open], True, all(came.values()))

    def flown(stage):
        """High above the ground nobody is made to get off."""
        id = stage.summon("happy_ghast", -4, 5, 0, f"equipment:{{body:{{id:'minecraft:red_harness',count:1}}}},{STILL}")
        stage.stand(t.ben, -5.5, 0.5)
        stage.server.say(f"ride Ben mount {id}")
        time.sleep(0.2)
        for step in range(24):
            t.ben.send(f"drive {stage.x - 3.5 + step * 0.25} {stage.y + 5} {stage.z + 0.5}")
            time.sleep(0.05)
        time.sleep(0.2)
        rides[stage] = "passed" in t.server.ask("execute as Ben on vehicle if entity @s[type=happy_ghast]", "Test (passed|failed)")

    rides = {}
    comes_in(t, "Ben flies in on a happy ghast", flown)
    t.note("Ben still sits on it", rides[t.home], rides[t.open], True, all(rides.values()))

    rails = ["fill ~-6 ~-1 ~ ~6 ~-1 ~ redstone_block", "fill ~-6 ~ ~ ~6 ~ ~ powered_rail[shape=east_west,powered=true]", "setblock ~7 ~ ~ stone"]

    def roll(stage):
        id = stage.summon("minecart", -5, 0.1, 0)
        stage.stand(t.ben, -6.5, 1.5)
        stage.server.say(f"ride Ben mount {id}")
        time.sleep(0.2)
        stage.server.say(f"data merge entity {id} {{Motion:[0.4d,0d,0d]}}")

    comes_in(t, "Ben rolls in with a minecart", roll, rails, wait=2)

    # What stands one block inside takes whoever clicks it in.
    for kind, data in (("oak_boat", ""), ("minecart", ""), ("cushion", ""), ("horse", "Tame:1b,NoAI:1b")):

        def sit(stage):
            id = stage.summon(kind, 1, 0, 0, data)
            stage.stand(t.ben, -1.5, 0.5)
            t.touch(t.ben, id)

        comes_in(t, f"Ben gets onto a {kind} inside", sit)
    t.flag(entry=None)


@case(34)
def jumping(t):
    t.flag(entry="deny")
    ben = t.ben

    def pearl(stage):
        stage.stand(ben, -4.5, 0.5, -90, 4)
        stage.hold(ben, "ender_pearl")
        ben.do("use main")
        # It flies for a moment, on a busy server longer. The next one can be thrown only after a second.
        time.sleep(1)
        t.becomes(stage, [BEN], 3)

    comes_in(t, "an ender pearl", pearl)

    def teleport(stage):
        stage.stand(ben, -3.5, 0.5)
        t.server.say(f"tp Ben {stage.x + 3.5} {stage.y} {stage.z + 0.5}")

    comes_in(t, "a teleport", teleport)

    def from_afar(stage):
        t.server.say("execute in minecraft:the_nether run tp Ben 8 100 8")
        ben.wait_for("at", len(ben.heard) - 1)
        time.sleep(0.5)
        t.server.say(f"execute in minecraft:overworld run tp Ben {stage.x + 3.5} {stage.y} {stage.z + 0.5}")

    comes_in(t, "a teleport from another world", from_afar)

    def walk(stage, y=0):
        stage.stand(ben, -2.5, 0.5, y=y)
        start = len(ben.heard)
        ben.do("walk 0.25 0 20")
        ben.wait_for("walked", start)
        ben.settle()

    comes_in(t, "walking", walk)
    t.mode(ben, "spectator")
    comes_in(t, "flying as a spectator", lambda s: walk(s, 3))
    # Straight to creative mode Ben would go on flying, and could not sneak.
    t.mode(ben, "survival")
    t.mode(ben, "creative")
    t.flag(entry=None)


@case("34 chorus fruit")
def chorus(t):
    t.flag(entry="deny")
    ben = t.ben
    # In creative mode the fruit would not be gone afterwards.
    t.mode(ben, "survival")

    def fruit(stage):
        """Leads anywhere within eight blocks, so it takes a few."""
        for _ in range(8):
            stage.stand(ben, -0.7, 0.5)
            stage.hold(ben, "chorus_fruit[!use_cooldown]")
            ben.do("use main")
            # Eating takes 1.6 seconds, on a busy server more.
            t.becomes(stage, ["unless items entity Ben hotbar.0 *"], 15)
            ben.settle()
            # A game tells at once where it is now.
            ben.do("look -90 0")
            if stays_in(stage):
                return True
        return False

    # It never leads into water: so nearly always inside, and there no further than 10 blocks, because
    # that is open on beta.39 (docs/known-tricks.md, 76).
    shores = ["fill ~ ~-1 ~6 ~15 ~-1 ~12 water", "fill ~ ~-1 ~-12 ~15 ~-1 ~-6 water", "fill ~-9 ~-1 ~-12 ~-2 ~-1 ~12 water"]
    t.both("a chorus fruit", None, shores, act=fruit)
    t.mode(ben, "creative")
    t.flag(entry=None)


@case("pauses", "untouched")
def pauses(t):
    """Whoever goes on trying is told every half second, and at a border every two seconds."""
    t.flag(entry="deny")
    ben, stage = t.ben, t.home

    def told(start):
        return len([text for text in ben.heard[start:] if text.startswith("chat SoulGuard »")])

    stage.clear()
    stage.stand(ben, -1.5, 0.5)
    start = len(ben.heard)
    ben.do("walk 0.1 0 60")
    ben.wait_for("walked", start)
    ben.settle()
    entry = told(start)
    t.note(f"walking against a border for 3 seconds is told {entry} times", None, None, None, entry == 2)
    stage.stand(ben, -1.5, 0.5)
    start = len(ben.heard)
    for _ in range(3):
        ben.do("break 2 -1 0")
    soon = told(start)
    time.sleep(0.6)
    ben.do("break 2 -1 0")
    later = told(start)
    t.note(f"three clicks at once are told {soon} times, with one more later {later}", None, None, None, (soon, later) == (1, 2))
    t.flag(entry=None)
