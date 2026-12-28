"""What 50,000 regions cost a server, counted in instructions. Part of `server.py costs`.

Time says little on a machine that has other work to do, instructions are always the same. The
server runs under valgrind. Each kind of machine works for the same ticks twice: first no world has
regions and the handlers rest, then there are 50,000 regions, up to four at each block of the
machines, whose borders lie across them. The difference is everything: SoulGuard, the calls it
makes, and what the server does to tell it. CLOCK=1 measures the time of the processor instead,
without valgrind and in many short turns. The WASM build is always measured that way: under valgrind
WebAssembly layers up to 0.1.4 crash in the first call that takes long.
"""

import os
import random
import re
import statistics
import subprocess
import time
from collections import Counter
from concurrent.futures import ThreadPoolExecutor

import trial_neighbour
from project import TARGET

# The machines stand in this square, on the ground at y -61.
LOW, HIGH, Y = 0, 127, -60
OTHERS = 50_000
SETTINGS = """regions.high-frequency-flags = true
"""


def regions():
    """Four layers of stripes where the machines are, everything else far away and at random."""
    box = "type: cuboid, min: {{x: {}, y: {}, z: {}}}, max: {{x: {}, y: {}, z: {}}}".format
    lines = ["regions:\n"]
    flags = "flags: {build: allow, water-flow: allow, tnt: allow, other-explosion: allow, grass-growth: allow}"
    for layer in range(4):
        for number, x in enumerate(range(LOW - 1, HIGH, 3)):
            lines.append(f"  s{layer}-{number}: {{{box(x, -64, LOW, x + 2, 99, HIGH)}, priority: {layer}, {flags}}}\n")
    dice = random.Random(1)
    for number in range(len(lines) - 1, OTHERS):
        x, z = (dice.choice((-1, 1)) * dice.randrange(400, 12_000) for _ in range(2))
        size = dice.choice((9, 15, 31, 63))
        more = ", flags: {entry: deny, greeting: Hello}" if number % 50 == 0 else ""
        lines.append(f"  r{number}: {{{box(x, 0, z, x + size, 99, z + size)}{more}}}\n")
    return "".join(lines)


class Machines:
    """Each of them builds itself and works for a while. All stand still outside of a sprint."""

    # What players do is never twice the same, so there only the handlers tell something.
    HAS_PLAYERS = False
    # What the world is set to as well as soon as they are among those to measure.
    SETTINGS = ""

    def __init__(self, server):
        self.server = server
        # Called with what is to be counted, to do it.
        self.counted = lambda act: act()

    def build(self):
        """What stays between two turns."""

    def run(self, *commands):
        for command in commands:
            self.server.say(command)
        # The answer comes after all of them.
        self.server.ask("data get entity @e[limit=1] nothing", "No entity|Found no|data|nothing", 300)

    def sprint(self, ticks):
        def act():
            start = len(self.server.lines)
            self.server.say(f"tick sprint {ticks}")
            self.server.wait_for("Sprint completed", 300, start)

        # Commands and the ticks in between do not count.
        self.counted(act)


class Hoppers(Machines):
    """Pairs of hoppers that pass one item to and fro, each across a border."""

    def work(self):
        items = "{Items:[{Slot:0b,id:'minecraft:stone',count:1}]}"
        # Borders lie between x 1 and 2, 4 and 5, ...
        self.run(
            f"fill 1 {Y} 0 1 {Y} 31 hopper[facing=east]{items}", f"fill 2 {Y} 0 2 {Y} 31 hopper[facing=west]{items}",
            *(f"clone 1 {Y} 0 2 {Y} 31 {x} {Y} 0" for x in range(4, 61, 3)),
        )
        self.sprint(40)
        self.run(f"fill 1 {Y} 0 62 {Y} 31 air", "kill @e[type=item]")


class Jukeboxes(Machines):
    """Empty ones that take a disc out of the chest above them, with the setting that asks about it."""

    SETTINGS = "strict.jukeboxes = true\n"

    def work(self):
        disc = "{Items:[{Slot:0b,id:'minecraft:music_disc_cat',count:1}]}"
        self.run(f"fill 0 {Y} 96 62 {Y} 127 jukebox", f"fill 0 {Y + 1} 96 62 {Y + 1} 127 chest{disc}")
        self.sprint(10)
        self.run(f"fill 0 {Y} 96 62 {Y + 1} 127 air", "kill @e[type=item]")


class Pistons(Machines):
    """Each pushes a block over a border and draws back."""

    def work(self):
        rows = range(0, 120, 3)
        self.run(*(f"fill {x} {Y + 1} 32 {x} {Y + 1} 63 piston[facing=east]" for x in rows))
        for _ in range(2):
            self.run(*(f"fill {x + 1} {Y + 1} 32 {x + 1} {Y + 1} 63 stone" for x in rows))
            for block in ("redstone_block", "air"):
                self.run(*(f"fill {x} {Y} 32 {x} {Y} 63 {block}" for x in rows))
                self.sprint(4)
            self.run(*(f"fill {x + 1} {Y + 1} 32 {x + 2} {Y + 1} 63 air" for x in rows))


class Fluids(Machines):
    """Water runs along ditches, over a border every three blocks, and dries up."""

    def build(self):
        self.run(f"fill 0 {Y} 64 126 {Y} 95 stone", *(f"fill 0 {Y} {z} 126 {Y} {z} air" for z in range(65, 95, 2)),
                 *(f"fill {x} {Y} 64 {x} {Y} 95 stone" for x in range(0, 127, 9)))

    def work(self):
        for new, old in (("water", "air"), ("air", "water[level=0]")):
            self.run(*(f"fill {x} {Y} 64 {x} {Y} 95 {new} replace {old}" for x in range(1, 118, 9)))
            self.sprint(40)


class Spreading(Machines):
    """Grass grows over dirt, across a border every three blocks."""

    def work(self):
        self.run(f"fill 64 {Y} 0 126 {Y} 31 dirt", *(f"fill {x} {Y} 0 {x} {Y} 31 grass_block" for x in range(64, 127, 3)),
                 "gamerule random_tick_speed 600")
        self.sprint(20)
        self.run("gamerule random_tick_speed 0", f"fill 64 {Y} 0 126 {Y} 31 air")


class Explosions(Machines):
    """Of about 1,000 blocks each."""

    blocks = 0

    def work(self):
        for x in (20, 50, 80, 110):
            box = f"{x - 12} {Y} 98 {x + 12} {Y + 22} 122"
            self.run(f"fill {box} dirt",
                     f"summon creeper {x} {Y + 11} 110 {{NoGravity:1b,NoAI:1b,ignited:1b,Fuse:1s,ExplosionRadius:8b}}")
            self.sprint(6)
            if not Explosions.blocks:
                answer = self.server.ask(f"fill {box} dirt replace air", "filled|No blocks", 120)
                Explosions.blocks = int(re.search(r"filled (\d+)", answer)[1])
                print(f"an explosion breaks {Explosions.blocks} blocks")
            self.run(f"fill {box} air", "kill @e[type=item]")


class Pushed(Machines):
    """Explosions that break nothing, each with 100 cows around it, none of which is harmed."""

    def build(self):
        self.run("gamerule mob_drops false")

    def work(self):
        cow = "{Invulnerable:1b,NoAI:1b,NoGravity:1b,Silent:1b}"
        self.run(*(f"summon cow {x} {Y} {z} {cow}" for x in range(5, 25, 2) for z in range(37, 57, 2)))
        for _ in range(10):
            self.run(f"summon creeper 15 {Y + 3} 47 {{NoGravity:1b,NoAI:1b,ignited:1b,Fuse:1s,ExplosionRadius:8b}}")
            self.sprint(4)
        self.run("kill @e[type=cow]")


class Walkers(Machines):
    """Players who walk to and fro far from the machines, where regions are as common as in the world. They need
    the clock."""

    COUNT = 20
    HAS_PLAYERS = True
    WALK = "walk"

    def work(self):
        self.join()
        for one in range(self.COUNT):
            self.run(f"tp P{one} {3000 + one % 8 * 4}.5 {Y} {3000 + one // 8 * 4}.5")
        self.server.ask("tick unfreeze", "running normally|unfrozen|[Tt]ick", 60)
        time.sleep(3)
        self.get_on()

        def act():
            for step in ("0.22", "-0.22"):
                self.players.stdin.write(f"{self.WALK} {step} 0 60\n")
                self.players.stdin.flush()
                self.wait("walked", self.COUNT)

        self.counted(act)
        self.players.kill()
        self.server.ask("tick freeze", "frozen|[Tt]ick", 60)

    def join(self):
        self.players = subprocess.Popen(
            [TARGET / "tester/debug/player", str(self.server.port), "P", "localhost", str(self.COUNT)],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True,
        )
        self.wait("ready")

    def get_on(self):
        pass

    def wait(self, word, count=1):
        while count:
            line = self.players.stdout.readline()
            if not line:
                raise ValueError("the players are gone")
            count -= word in line


class Riders(Walkers):
    """The same on horses."""

    WALK = f"ride {Y}"

    def get_on(self):
        horse = "{Tags:[ridden],Tame:1b,equipment:{saddle:{id:'minecraft:saddle',count:1}}}"
        for one in range(self.COUNT):
            self.run(f"execute at P{one} run summon horse ~ ~ ~ {horse}",
                     f"execute at P{one} run ride P{one} mount @e[tag=ridden,sort=nearest,limit=1]")
        time.sleep(1)


class Questions(Walkers):
    """A player for whom another plugin asks whether something may be, at each block of the machines in turn."""

    COUNT, TIMES = 1, 20_000
    HAS_PLAYERS = False
    WHAT = "interact"

    def work(self):
        start = len(self.server.lines)
        self.join()
        self.server.wait_for(r"P0\[.* logged in", 60, start)
        self.ask(100)
        self.counted(lambda: self.ask(self.TIMES))
        start = len(self.server.lines)
        self.players.kill()
        self.server.wait_for("P0 lost connection", 60, start)

    def ask(self, times):
        self.server.ask(f"neighbour ask-often P0 {self.WHAT} {times}", "neighbour: .*yes", 300)


class Chests(Questions):
    WHAT = "interact@chest"


class Beds(Questions):
    WHAT = "interact@red_bed"


class Cows(Questions):
    WHAT = "damage:cow"


KINDS = {
    "hoppers": Hoppers, "jukeboxes": Jukeboxes, "pistons": Pistons, "fluids": Fluids, "spreading": Spreading, "explosions": Explosions,
    "pushed": Pushed, "walkers": Walkers, "riders": Riders,
    "questions": Questions, "chests": Chests, "beds": Beds, "cows": Cows,
}


class Count:
    """What callgrind has counted between two moments."""

    def __init__(self):
        self.total, self.handlers = 0, {}

    def add(self, file):
        text = file.read_text()
        self.total += int(re.search(r"^(?:totals|summary): (\d+)", text, re.M)[1])
        names, counts, called = {}, Counter(), None
        for line in text.splitlines():
            if match := re.match(r"c?fn=\((\d+)\)(?: (.*))?", line):
                if match[2]:
                    names[match[1]] = match[2]
                called = names[match[1]]
            elif line.startswith("calls="):
                counts[called] += int(line[6:].split()[0])
        # For each event: how often our handlers were called, and the instructions of them and what they call.
        call = ["callgrind_annotate", "--inclusive=yes", "--threshold=100", "--show-percs=no", str(file)]
        for line in subprocess.run(call, capture_output=True, text=True, check=True).stdout.splitlines():
            match = re.match(r"\s*([\d,]+)\s+\S*?:(.*run_event::<.*?::event::\w+::(\w+),.*)", line)
            if match:
                name = match[2].rsplit(" [", 1)[0]
                calls, count = self.handlers.get(match[3], (0, 0))
                self.handlers[match[3]] = calls + counts[name], count + int(match[1].replace(",", ""))


class Trial:
    """A server with all kinds of machines, and regions that come and go."""

    def __init__(self, wasm, kinds, new_server, under=(), trial=""):
        trial = f"-costs{trial}"
        server = new_server(wasm, trial=trial)
        config = next((server.folder / "plugins").rglob("config.toml"))
        server.stop()
        world = config.parent / "worlds/world"
        world.mkdir(parents=True, exist_ok=True)
        (world / "config.toml").write_text(SETTINGS + "".join(KINDS[kind].SETTINGS for kind in kinds))
        self.file, self.text = world / "regions.yml", regions()
        self.file.write_text("regions: {}\n")
        if any(issubclass(KINDS[kind], Questions) for kind in kinds):
            trial_neighbour.install(server.folder / "plugins")
        with open(server.folder / "server.properties", "a") as properties:
            properties.write("max-players=1000\nview-distance=3\nsimulation-distance=3\nmax-tick-time=-1\n")
        self.server = server = new_server(wasm, again=True, trial=trial, under=under)
        self.machines = {kind: KINDS[kind](server) for kind in kinds}
        for rule in ("spawn_mobs false", "random_tick_speed 0", "max_block_modifications 100000"):
            server.say(f"gamerule {rule}")
        server.say("save-off")
        server.say("tick freeze")
        server.ask(f"forceload add {LOW} {LOW} {HIGH} {HIGH}", "force loaded", 300)
        while "failed" in server.ask(f"execute if loaded {HIGH} 0 {HIGH}", r"Test (passed|failed)", 300):
            time.sleep(0.5)
        for kind, machines in self.machines.items():
            machines.build()
            # What the first time has left to do shall not count.
            if not machines.HAS_PLAYERS:
                machines.work()

    def load(self, has_regions):
        number = OTHERS if has_regions else 0
        self.file.write_text(self.text if has_regions else "regions: {}\n")
        self.server.ask("rg load -f -w world", rf"world is loaded\. Regions: {number}\.", 300)
        # Handlers wake and rest a moment later.
        time.sleep(3)


def count(wasm, kinds, new_server):
    """Instructions of each kind at rest, with regions, and at rest again."""
    folder = TARGET / "server" / f"{'wasm' if wasm else 'native'}-costs"
    under = ("valgrind", "--tool=callgrind", f"--callgrind-out-file={folder / 'callgrind.out'}")
    trial, counts = Trial(wasm, kinds, new_server, under), {kind: [] for kind in kinds}

    def control(what):
        subprocess.run(["callgrind_control", what, str(trial.server.process.pid)], check=True, capture_output=True)

    for has_regions in (False, True, False):
        trial.load(has_regions)
        for kind, machines in trial.machines.items():
            if machines.HAS_PLAYERS and not has_regions:
                continue
            total = Count()
            counts[kind].append(total)

            def counted(act):
                control("-z")
                act()
                control("-d")
                files = sorted(folder.glob("callgrind.out.*"), key=lambda one: int(one.suffix[1:]))
                total.add(files[-1])

            machines.counted = counted
            machines.work()
    trial.server.process.kill()
    return counts


def show(build, counts):
    for kind, found in counts.items():
        if KINDS[kind].HAS_PLAYERS:
            awake = found[0]
            print(f"{build} {kind}")
        else:
            before, awake, after = found
            more = awake.total - (before.total + after.total) // 2
            print(f"{build} {kind}: {before.total:,} and {after.total:,} at rest, {more:+,} with regions")
            if issubclass(KINDS[kind], Questions):
                print(f"    {more // KINDS[kind].TIMES:,} for each question")
        for event, (calls, instructions) in awake.handlers.items():
            print(f"    {event}: {calls:,} events, {instructions // max(calls, 1):,} each in the handler")


def clock(wasm, kinds, new_server, pairs=6):
    """Milliseconds of the processor for a sprint of each kind, in pairs of rest and regions."""
    build = "wasm" if wasm else "native"
    kinds = [kind for kind in kinds if not KINDS[kind].HAS_PLAYERS]
    trial, spent = Trial(wasm, kinds, new_server, trial="-clock"), {kind: ([], []) for kind in kinds}
    # The processor clock of the whole process, as Linux numbers it: threads that have ended count as well.
    process = ~trial.server.process.pid << 3 | 2

    def used():
        return time.clock_gettime_ns(process) / 1e6

    for number in range(2 * pairs):
        # The first of a pair is at rest and with regions in turn.
        has_regions = number % 4 in (1, 2)
        trial.load(has_regions)
        for kind, machines in trial.machines.items():
            took = []

            def counted(act):
                before = used()
                act()
                took.append(used() - before)

            machines.counted = counted
            for _ in range(3):
                machines.work()
            spent[kind][has_regions].append(sum(took) / 3)
    trial.server.process.kill()
    for kind, (rest, awake) in spent.items():
        more = [a - b for a, b in zip(awake, rest)]
        low, middle, high = statistics.quantiles(more, n=4)
        print(f"{build} {kind}: {statistics.median(rest):.1f} ms at rest, {middle:+.2f} ms with regions, half of all between {low:+.2f} and {high:+.2f}")


def measure(builds, kinds, new_server):
    kinds = kinds or list(KINDS)

    def one(wasm):
        if wasm or os.environ.get("CLOCK"):
            clock(wasm, kinds, new_server)
        else:
            show("wasm" if wasm else "native", count(wasm, kinds, new_server))

    with ThreadPoolExecutor(len(builds)) as pool:
        list(pool.map(one, builds))
    print(f"load {os.getloadavg()[0]:.0f} on {os.cpu_count()} cores")
