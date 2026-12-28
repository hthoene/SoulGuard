"""Where the cases are tried: two stages that look the same, one with regions, one without.

A case does the same on both stages. On the open one it has to work, otherwise the case says
nothing; on the other one the regions decide. Places are relative to the border: x 0 is the first
block inside, y 0 is above the ground, z 0 lies in the middle.
"""

import hashlib
import json
import time
import uuid

# Everything a stage may use, seen from its origin.
LOW, HIGH = (-20, 0, -12), (15, 11, 12)
GROUND = 3

# Each refusal is to be heard.
ALWAYS = """refusals.repeat-after-ms = 0
refusals.repeat-entry-after-ms = 0
"""

# The settings of the world; each kind has a server of its own.
SETTINGS = {
    "default": ALWAYS,
    # What closes the gaps that are open by default.
    "strict": ALWAYS + """regions.high-frequency-flags = true
regions.protect-against-liquid-flow = true
regions.use-entity-origin = true
strict.double-chests = true
strict.spawn-eggs-on-fluids = true
strict.sponges = true
strict.spreading = true
strict.hoppers-taking-items = true
strict.copper-golems = true
strict.jukeboxes = true
strict.dragon-eggs = true
strict.pushing-vehicles = true
strict.trading = true
strict.lighting-creepers = true
strict.limit-added-owners = true
strict.explosions = true
""",
    # What holds for a whole world, with or without regions.
    "world": ALWAYS + """fire.lava-spread-blocks = ["stone"]
dynamics.snow-fall-blocks = ["stone"]
mobs.block-zombie-door-destruction = true
mobs.block-above-ground-slimes = true
mobs.block-enderdragon-portal-creation = true
""",
    # As SoulGuard writes them, with pauses between refusals.
    "untouched": "",
    # The file of the regions is broken there.
    "closed": ALWAYS,
}
CASES = []


def case(name, settings="default"):
    """Registers a function as a case. The name is a number of docs/known-tricks.md, or words."""

    def register(function):
        CASES.append((str(name), settings, function))
        return function

    return register


def chosen(topic, names, settings):
    """The cases of one file, all of them or those named."""
    return [
        (name, act)
        for name, needs, act in CASES
        if act.__module__ == f"tricks.{topic}" and needs == settings and (not names or name in names)
    ]


def offline(name):
    """The UUID a server without accounts gives to a player."""
    return uuid.UUID(bytes=hashlib.md5(f"OfflinePlayer:{name}".encode()).digest(), version=3)


def as_nbt(id):
    """A UUID as commands write it."""
    parts = [(id.int >> shift) & 0xFFFFFFFF for shift in (96, 64, 32, 0)]
    return "[I;" + ",".join(str(part - (part >> 31 << 32)) for part in parts) + "]"


class Stage:
    def __init__(self, server, name, x, y, z, world="overworld"):
        self.server, self.name = server, name
        self.x, self.y, self.z, self.world = x, y, z, world
        self.last = 0

    def __repr__(self):
        return self.name

    @property
    def around(self):
        # Whole numbers would mean the middle of the block.
        return f"execute in minecraft:{self.world} positioned {self.x}.0 {self.y}.0 {self.z}.0"

    def run(self, *commands):
        for command in commands:
            self.server.say(f"{self.around} run {command}")

    def is_so(self, condition):
        answer = self.server.ask(f"{self.around} {condition}", r"Test (passed|failed)|<--\[HERE\]|Unknown or incomplete|not loaded")
        if "Test" not in answer:
            raise ValueError(f"{condition}: {answer}")
        return "passed" in answer

    def clear(self):
        box = "~{} ~{} ~{} ~{} ~{} ~{}".format
        (x, _, z), (to_x, to_y, to_z) = LOW, HIGH
        self.run(
            # A larger one would fall apart into small ones.
            f"execute as @e[type=sulfur_cube,{self.box()}] run data modify entity @s Size set value 0",
            # A body would push what comes next for a second.
            f"execute as @e[type=!player,{self.box()}] run data modify entity @s DeathTime set value 19s",
            f"kill @e[type=!player,{self.box()}]",
            f"fill {box(x, 0, z, to_x, to_y, to_z)} air",
            f"fill {box(x, -1, z, to_x, -1, to_z)} grass_block",
            f"fill {box(x, -GROUND, z, to_x, -2, to_z)} dirt",
            # What dropped or was still flying.
            f"kill @e[type=!player,{self.box()}]",
        )

    def box(self, low=LOW, high=HIGH):
        """For selectors: everything on the stage."""
        (x, y, z), (to_x, to_y, to_z) = low, high
        x, y, z = self.x + x, self.y + y - GROUND, self.z + z
        return f"x={x},y={y},z={z},dx={to_x - low[0]},dy={to_y - low[1] + GROUND},dz={to_z - low[2]}"

    def inside(self):
        """For selectors: what lies in the region at x 0."""
        return self.box((0, 0, -12), (15, 11, 12))

    def summon(self, kind, x, y, z, data=""):
        """A new being, whose UUID is the answer. With whole numbers it stands in the middle of a block."""
        self.server.beings = getattr(self.server, "beings", 0) + 1
        id = uuid.UUID(int=0x5E18 << 64 | self.server.beings)
        x, z = (c + 0.5 if isinstance(c, int) else c for c in (x, z))
        data = f"{{UUID:{as_nbt(id)}{',' if data else ''}{data}}}"
        self.run(f"summon {kind} {self.x + x} {self.y + y} {self.z + z} {data}")
        return id

    def stand(self, player, x, z, yaw=-90, pitch=0, y=0):
        """East is yaw -90, south 0."""
        x, y, z = self.x + x, self.y + y, self.z + z
        start = len(player.heard)
        self.server.say(f"execute in minecraft:{self.world} run tp {player.name} {x} {y} {z}")
        player.wait_for("at", start)
        player.do(f"look {yaw} {pitch}")

    def hold(self, player, item, slot="hotbar.0"):
        self.server.ask(f"item replace entity {player.name} {slot} with {item}", "Replaced")


def regions(settings):
    """`home` with its border at x 0; `attic` begins above y 4, `cellar` ends at y 3."""
    if settings == "closed":
        return "regions:\n  gate: {type: cuboid, min: {x: 0, y: 0, z: 0}\n"
    x, y, z = HOME
    anna = offline("Anna")

    def region(name, low, high):
        words = ("{{x: {}, y: {}, z: {}}}".format(*corner) for corner in (low, high))
        box = "type: cuboid, min: {}, max: {}".format(*words)
        return f"  {name}: {{{box}, members: {{unique-ids: [{anna}]}}}}\n"

    near, far = z + LOW[2], z + HIGH[2]
    return (
        "regions:\n"
        + region("home", (x, -64, near), (x + 15, 99, far))
        + region("attic", (x - 20, y + 4, near), (x - 14, 99, far))
        + region("cellar", (x - 12, -64, near), (x - 6, y + 3, far))
    )


HOME, OPEN = (200, -60, 207), (200, -60, 255)


class Trial:
    """What the cases get: the stages, the players and ways to try things."""

    def __init__(self, server, anna, ben, build, settings, log):
        self.server, self.anna, self.ben = server, anna, ben
        self.build, self.settings, self.log = build, settings, log
        self.home = Stage(server, "home", *HOME)
        self.open = Stage(server, "open", *OPEN)
        self.stages = (self.home, self.open)
        self.results = []
        self.case = None

    def ready(self):
        for stage in self.stages:
            (x, z), (to_x, to_z) = ((stage.x + c[0], stage.z + c[2]) for c in (LOW, HIGH))
            self.server.ask(f"forceload add {x} {z} {to_x} {to_z}", "force loaded|No chunks")
            while not stage.is_so(f"if loaded {to_x} 0 {to_z}") or not stage.is_so(f"if loaded {x} 0 {z}"):
                time.sleep(0.1)
            # Without its regions the world refuses all hoppers.
            for at in range(x + 1, to_x, 16) if self.settings != "closed" else ():
                self.runs(f"execute in minecraft:overworld positioned {at} {stage.y} {stage.z}")
        for rule in ("spawn_mobs false", "spawn_monsters false", "immediate_respawn true", "keep_inventory true",
                     "fire_spread_radius_around_player -1", "random_tick_speed 0", "advance_time false",
                     "advance_weather false"):
            self.server.say(f"gamerule {rule}")
        self.server.say("time set noon")
        self.server.say("weather clear")
        self.server.say("difficulty normal")
        # Mobs disappear where nobody is near.
        self.home.stand(self.anna, -8.5, 10.5)
        self.home.stand(self.ben, -8.5, 9.5)

    def tidy_up(self):
        """The next case can be any: nobody stands in its way, or has something in the hand (a sword
        breaks no blocks in creative mode) or an effect."""
        for stage in self.stages:
            # Now, so that what drops only a tick later is gone before the next case, too.
            stage.clear()
        for player, z in ((self.anna, 10.5), (self.ben, 9.5)):
            self.home.stand(player, -8.5, z)
            self.home.hold(player, "air")
            self.server.say(f"effect clear {player.name}")

    def clear_up(self):
        """Ends rain and storm. It rains on for some seconds, which puts out what burns."""
        self.server.say("weather clear")
        time.sleep(6)

    def runs(self, around):
        """Waits until machines work there. A chunk that has just been loaded stands still at first."""
        self.server.say(f"{around} run setblock ~ ~1 ~ chest{{Items:[{{Slot:0b,id:'minecraft:stone',count:1}}]}}")
        self.server.say(f"{around} run setblock ~ ~ ~ hopper")
        end = time.monotonic() + 60
        while "passed" not in self.server.ask(f"{around} if data block ~ ~ ~ Items[0]", "Test (passed|failed)"):
            if time.monotonic() > end:
                raise SystemExit(f"nothing runs at {around}")
            time.sleep(0.1)

    def run(self, cases):
        for name, act in cases:
            self.case = name
            start, before = time.monotonic(), len(self.results)
            try:
                act(self)
            except (SystemExit, Exception) as end:
                self.note(f"{act.__name__} ended early: {end!r}", None, None, None, False)
            self.ben.do("sneak off")
            self.tidy_up()
            took = time.monotonic() - start
            print(f"    {self.build} {name}: {len(self.results) - before} tried in {took:.1f} s", file=self.log, flush=True)

    def note(self, what, inside, is_open, expected, is_right, why=""):
        self.results.append(
            {"case": self.case, "settings": self.settings, "what": what, "inside": inside, "open": is_open,
             "expected": expected, "right": is_right, "why": why}
        )
        word = "ok    " if is_right else "FAILED"
        yes = {True: "yes", False: "no", None: "?"}
        print(f"{word} {self.build} {self.case:>3} {what}: inside {yes[inside]}, open {yes[is_open]} {why}", file=self.log, flush=True)

    def health(self, player):
        answer = self.server.ask(f"data get entity {player.name} Health", f"{player.name} has the following")
        return float(answer.rsplit(" ", 1)[1].rstrip("f"))

    def heal(self, player):
        self.server.say(f"effect give {player.name} instant_health 1 10 true")
        # Nobody is hurt twice within half a second.
        time.sleep(0.6)

    def flag(self, region="home", **flags):
        """Sets flags, `None` removes one. Underscores stand for hyphens."""
        for flag, value in flags.items():
            name = flag.replace("_", "-")
            value = "" if value is None else value
            self.server.ask(f"rg flag -w world {region} {name} {value}".rstrip(), rf"{name} of {region}|{region} has no")

    def neighbour(self, line):
        """What the other plugin on the server answers, scripts/tester/src/lib.rs."""
        return self.server.ask(f"neighbour {line}", "neighbour:").split("neighbour:", 1)[1].strip()

    def mode(self, player, mode):
        self.server.say(f"gamemode {mode} {player.name}")

    def becomes(self, stage, conditions, seconds):
        """Whether all conditions hold at the same time before the time is over."""
        end = time.monotonic() + seconds
        while True:
            if all(stage.is_so(condition) for condition in conditions):
                return True
            if time.monotonic() > end:
                return False
            time.sleep(0.05)

    def both(self, what, happens, before=(), act=None, inside=False, wait=3, after=0.3, items=False, by=None, why=""):
        """Tries the same on both stages.

        `before` are commands, or answers them for a stage. `happens` are the conditions for `execute` that all hold if it has happened; inside none of them
        may, or all if `inside` is true. Without them the answer of `act` counts. `items`: some may
        lie in the region afterwards. `why` says why an open gap is expected.
        """
        seen = {}
        for stage in self.stages:
            stage.clear()
            stage.run(*(before(stage) if callable(before) else before))
        for stage in self.stages:
            stage.is_so("if loaded ~ ~ ~")
            seen[stage] = act(stage) if act else None
        if happens is None:
            is_open, is_inside = seen[self.open], seen[self.home]
        else:
            is_open = self.becomes(self.open, happens, wait)
            if inside:
                is_inside = self.becomes(self.home, happens, wait)
            else:
                time.sleep(after)
                is_inside = any(self.home.is_so(condition) for condition in happens)
        no_items = inside or items or self.home.is_so(f"unless entity @e[type=item,{self.home.inside()}]")
        is_right = is_open is True and is_inside == inside and no_items
        note = "" if no_items else "an item lies inside "
        if happens and not is_open:
            note += f"missing in the open: {[one for one in happens if not self.open.is_so(one)]} "
        if happens and is_inside != inside:
            note += f"inside: {[one for one in happens if self.home.is_so(one)]} "
        self.note(what, is_inside, is_open, inside, is_right, note + why)
        return is_right

    def sprint(self, stage, ticks, condition):
        """Lets time pass fast until something has happened that depends on chance, a few times at most."""
        for _ in range(4):
            start = len(self.server.lines)
            self.server.ask(f"tick sprint {ticks}", "[Ss]print")
            self.server.wait_for("Sprint completed", 60, start)
            if stage.is_so(condition):
                break

    def seen(self, player, id):
        """The number a being has for a player."""
        end = time.monotonic() + 5
        while time.monotonic() < end:
            for text in reversed(player.heard):
                if text.startswith("being ") and text.endswith(id.hex):
                    return text.split()[1]
            time.sleep(0.02)
        raise ValueError(f"{player.name} does not see {id}")

    def touch(self, player, id):
        return player.told(f"touch main {self.seen(player, id)}")

    def hit(self, player, id):
        return player.told(f"hit {self.seen(player, id)}")

    def save(self, file):
        file.write_text(json.dumps(self.results, indent=1))
