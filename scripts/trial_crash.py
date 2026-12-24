"""What the WASM build does while it starts again after a crash: `server.py crash <folder>`.

The folder holds a layer for WebAssembly plugins that knows `cancel-on-crash`, which the release
for the pinned server does not yet; the last commit of soulshale-wasm that runs on beta.38 is
9a49eaf. Its own packer has to make the package, since others leave the list out:
`scripts/bundle.py wasm <packer>` after package.sh, then SKIP_BUILD=1.
"""

import re
import shutil
import sys
import time

from project import ID

Y = -60
REGIONS = """regions:
  home: {type: cuboid, min: {x: 40, y: -64, z: 0}, max: {x: 49, y: 99, z: 9}, flags: {deny-item-drops: [STICK], disable-throw: [SNOWBALL]}}
"""
# So little memory that a large file is too much for it.
PERMISSIONS = f"""[grants]
{ID} = ["commands.watch"]

[limits.{ID}]
memory = 24
"""


def large():
    plot = "  p{0}: {{type: cuboid, min: {{x: {0}, y: 0, z: 0}}, max: {{x: {0}, y: 9, z: 9}}}}\n"
    return "regions:\n" + "".join(plot.format(number) for number in range(99_999))


class Trial:
    def __init__(self, layer, server, player, report):
        self.layer, self.new_server, self.new_player, self.report = layer, server, player, report
        self.failed = []

    def check(self, is_right, what):
        """Goes on after a mistake, so that all of them are seen."""
        self.report("ok " if is_right else "NOT", what)
        if not is_right:
            self.failed.append(what)

    def saw(self, pattern, start, seconds=10):
        self.report("ok ", self.server.wait_for(pattern, seconds, start))

    def is_so(self, condition):
        return "passed" in self.server.ask(f"execute if {condition}", r"Test (passed|failed)")

    def prepare(self):
        """The first start brings the layer of the release, which another one replaces then."""
        self.server = self.new_server(True, trial="-crash")
        self.server.stop()
        plugins = self.server.folder / "plugins/wasm"
        for file in self.layer.iterdir():
            shutil.copy(file, plugins)
        (plugins / "permissions.toml").write_text(PERMISSIONS)
        settings = self.server.folder / "soulshale.toml"
        text, count = re.subn(r"(?m)^#?auto-update = true$", "auto-update = false", settings.read_text())
        if not count:
            sys.exit("soulshale.toml has no auto-update")
        settings.write_text(text)
        self.file = next(plugins.rglob("config.toml")).parent / "worlds/world/regions.yml"
        self.file.parent.mkdir(parents=True, exist_ok=True)
        self.file.write_text(REGIONS)
        self.server.start(False)
        self.saw(r"world is loaded\. Regions: 1\.", 0)
        self.server.ask("forceload add 0 0 60 20", "force loaded")
        while not self.is_so("loaded 60 0 20"):
            time.sleep(0.1)

    def breaks(self, x, z):
        """Whether Ben can break the ground there, and what he is told."""
        self.ben.go(x + 0.5, Y, z + 0.5)
        told = self.ben.told("break 1 -1 0")
        return self.is_so(f"block {x + 1} {Y - 1} {z} air"), told

    def places(self, x, z):
        self.ben.go(x + 0.5, Y, z + 0.5)
        self.ben.do("click main 0 -1 1")
        return not self.is_so(f"block {x} {Y} {z + 1} air")

    def lets_go(self, x, z):
        """How many snowballs and sticks of 5 are left after throwing and dropping one, how many of them there are then."""
        self.ben.go(x + 0.5, Y, z + 0.5)
        self.ben.do("look 0 -90")
        self.server.ask("gamemode survival Ben", "game mode|Set")
        done = []
        for item, line in (("snowball", "use main"), ("stick", "drop")):
            self.server.ask(f"item replace entity Ben hotbar.0 with {item} 5", "Replaced")
            self.ben.do(line)
            there = "type=snowball" if item == "snowball" else "type=item,nbt={Item:{id:'minecraft:stick'}}"
            flies = self.is_so(f"entity @e[{there}]")
            left = re.search(r"Found (\d+)", self.server.ask(f"clear Ben {item} 0", r"Found \d+ matching|No items were found"))
            done.append((int(left[1]) if left else 0, flies))
            self.server.say(f"kill @e[{there}]")
        self.server.ask("item replace entity Ben hotbar.0 with stone", "Replaced")
        self.server.ask("gamemode creative Ben", "game mode|Set")
        return done

    def protects(self, z, when):
        done, told = self.breaks(42, z)
        self.check(not done and len(told) == 1, f"{when}: Ben breaks nothing in the region: {told}")
        self.check(self.breaks(30, z)[0], f"{when}: he breaks blocks beside it")
        self.check(self.places(30, z), f"{when}: he places blocks beside it")
        done = self.lets_go(42, z), self.lets_go(30, z)
        self.check(done == ([(5, False)] * 2, [(4, True)] * 2), f"{when}: he throws and drops only beside it, and nothing is lost: {done}")

    def run(self):
        self.prepare()
        self.ben = self.new_player(self.server, "Ben")
        self.server.ask("item replace entity Ben hotbar.0 with stone", "Replaced")
        self.protects(1, "before")

        self.file.write_text(large())
        start = len(self.server.lines)
        self.server.say("rg load -w world")
        self.saw(rf"{ID} crashed", start)
        crashed = time.monotonic()
        # What the plugin reads when it starts again.
        self.file.write_text(REGIONS)
        self.saw(rf"{ID} is crashed: BLOCK_|{ID} is crashed: AREA_", start)
        self.while_down()
        self.report("   ", f"tried within {time.monotonic() - crashed:.1f} s after the crash")
        self.check(not any("is loaded. Regions: 1." in line for line in self.server.lines[start:]), "all of it before the restart")

        self.saw(r"world is loaded\. Regions: 1\.", start, 30)
        self.report("   ", f"protects again {time.monotonic() - crashed:.1f} s after the crash")
        self.protects(5, "after")
        self.server.stop()
        if self.failed:
            sys.exit(f"not so: {self.failed}")

    def while_down(self):
        when = "while it is down"
        self.check(not self.breaks(42, 3)[0], f"{when}: Ben breaks nothing in the region")
        self.check(not self.places(42, 3), f"{when}: he places nothing in the region")
        self.check(not self.breaks(30, 3)[0], f"{when}: he breaks nothing beside it either")
        done = self.lets_go(42, 3), self.lets_go(30, 3)
        self.check(done == ([(5, False)] * 2,) * 2, f"{when}: he throws and drops nothing anywhere, and nothing is used up: {done}")
        self.server.ask("setblock 35 -50 3 sand", "Changed")
        self.server.ask("summon item 36 -60 3 {Item:{id:dirt}}", "Summoned")
        self.ben.go(30.5, Y, 8.5)
        self.ben.do("walk 0.2 0 5")
        time.sleep(0.8)
        self.check(self.is_so("entity @a[name=Ben,x=31,y=-61,z=8,dx=1,dy=3,dz=1]"), f"{when}: he can walk")
        self.check(self.is_so("block 35 -60 3 sand"), f"{when}: sand lands")
        self.check(self.is_so("entity @e[type=item,x=36,y=-60,z=3,distance=..3]"), f"{when}: items fall to the ground")
