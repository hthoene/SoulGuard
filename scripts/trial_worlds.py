"""What worlds beside the default one are called, and that their regions are found and protect. Part of
`server.py test`, on a server of its own."""

import shutil
import time

from trial_neighbour import install

BOX = "{type: cuboid, min: {x: 0, y: -64, z: 0}, max: {x: 9, y: 99, z: 9}}"
FORMER = "world_dimensions_minecraft_"
# The folders below `worlds` before the start, each with one region of the name given here.
FOLDERS = {
    "extra": "home",
    FORMER + "atstart": "former",
    FORMER + "later": "former",
    "both": "own",
    FORMER + "both": "former",
    "Capital": "brought",
    "Apart": "brought",
    "world_sky_islands": "brought",
}
TEST = r"Test (passed|failed)"


def regions(name):
    return f"regions:\n  {name}: {BOX}\n"


class Trial:
    def __init__(self, wasm, server, player, report):
        self.build, self.wasm = "WASM" if wasm else "native", wasm
        self.new_server, self.new_player, self.report = server, player, report
        self.failed = []

    def check(self, is_right, what):
        """Goes on after a mistake, so that all of them are seen."""
        self.report("ok " if is_right else "NOT", self.build, what)
        if not is_right:
            self.failed.append(what)

    def ask(self, command, pattern):
        self.report("ok ", self.build, self.server.ask(command, pattern))

    def saw(self, pattern, start=0):
        self.report("ok ", self.build, self.server.wait_for(pattern, 20, start))

    def comes(self, world):
        """A new world is there a moment after the command."""
        start = len(self.server.lines)
        self.ask(f"neighbour create {world}", "neighbour: created")
        self.saw(rf"Loaded world {world}\b", start)
        return start

    def create(self, world, name, region):
        """A world comes, and is called so; its file has one region."""
        start = self.comes(world)
        self.saw(rf"[ \]]{name} is loaded\. Regions: 1\.", start)
        self.ask(f"rg info -w {name} {region}", region)
        return start

    def file(self, folder, name="regions.yml"):
        return self.worlds / folder / name

    def run(self):
        """The first start writes the files, the second one has everything."""
        self.server = self.new_server(self.wasm, trial="-worlds")
        self.server.stop()
        folder = self.server.folder
        self.config = next((folder / "plugins").rglob("config.toml"))
        self.worlds = self.config.parent / "worlds"
        install(folder / "plugins")
        self.server = self.new_server(self.wasm, again=True, trial="-worlds")
        self.comes("Apart")
        self.ask("neighbour unload Apart", "Unloaded world")
        self.server.stop()
        # As older servers keep their worlds.
        shutil.move(folder / "world/dimensions/minecraft/apart", folder / "Apart")
        with open(folder / "soulshale.toml", "a") as settings:
            settings.write('\n[extra-worlds.atstart]\ngenerator = "flat"\n')
        for name, region in FOLDERS.items():
            self.file(name).parent.mkdir(parents=True)
            self.file(name).write_text(regions(region))
        self.file(FORMER + "later", "config.toml").write_text("regions.max-region-count-per-player = 3\n")
        self.server = self.new_server(self.wasm, again=True, trial="-worlds")
        self.names()
        self.protects()
        self.imports()
        self.server.stop()
        if self.failed:
            raise SystemExit(f"{len(self.failed)} of the extra worlds: {self.failed}")

    def names(self):
        self.saw(rf"worlds/atstart: Taken over from worlds/{FORMER}atstart")
        self.saw(r"atstart is loaded\. Regions: 1\.")
        self.ask("rg info -w atstart former", "former")

        start = self.create("extra", "extra", "home")
        named = [line for line in self.server.lines[start:] if "dimensions" in line and "oulGuard" in line]
        self.check(not named, f"no path is told: {named}")
        self.ask("rg define -w extra -b 20,0,20,29,9,29 new", "new is a region now")
        self.ask("rg save -w extra", r"extra is saved\. Regions: 2\.")
        self.check("new:" in self.file("extra").read_text(), "what is saved is in the usual folder")

        start = self.create("later", "later", "former")
        self.saw(rf"worlds/later: Taken over from worlds/{FORMER}later", start)
        self.check(self.file("later", "config.toml").exists(), "with the settings of the world")
        self.check(not self.file(FORMER + "later").parent.exists(), "the former folder is gone")

        start = self.create("both", "both", "own")
        self.saw(rf"worlds/{FORMER}both/regions\.yml: Not used, because there is one in worlds/both", start)
        self.check(self.file(FORMER + "both").read_text() == regions("former"), "the other regions are still there")

        self.create("Capital", "capital", "brought")
        self.create("Apart", "Apart", "brought")
        self.create("sky:islands", "world_sky_islands", "brought")

        start = self.comes("world_nether")
        self.saw("Another world has this name already, so this one is called minecraft_world_nether", start)
        self.ask("rg define -w world_nether -b 0,0,0,9,9,9 below", "below is a region now")
        self.ask("rg define -w minecraft_world_nether -b 0,0,0,9,9,9 beside", "beside is a region now")
        self.ask("rg save", "minecraft_world_nether is saved")
        texts = [self.file(name).read_text() for name in ("world_nether", "minecraft_world_nether")]
        self.check("below:" in texts[0] and "beside:" in texts[1], "two worlds never share a file")

    def protects(self):
        ben = self.new_player(self.server, "Ben")
        for world, name in (("minecraft:extra", "home"), ("minecraft:later", "former"), ("sky:islands", "brought")):
            for x, may in ((4, False), (14, True)):
                start = len(ben.heard)
                self.server.say(f"execute in {world} run tp Ben {x}.5 -60 4.5")
                ben.wait_for("at", start)
                there = f"execute in {world}"
                end = time.monotonic() + 10
                while "failed" in self.server.ask(f"{there} if block {x + 1} -61 4 grass_block", TEST):
                    if time.monotonic() > end:
                        break
                    time.sleep(0.1)
                ben.do("break 1 -1 0")
                is_done = "passed" in self.server.ask(f"{there} if block {x + 1} -61 4 air", TEST)
                self.check(is_done == may, f"Ben breaks blocks in {world} at {x}: {is_done}")
                found = self.server.ask("neighbour read Ben %soulguard_region%", "neighbour:").split("neighbour:")[1]
                self.check(found.strip() == ("" if may else name), f"the region there: {found}")
        ben.leave()

    def imports(self):
        # A WASM plugin sees only its own folder.
        old = (self.config.parent if self.wasm else self.server.folder / "plugins") / "WorldGuard"
        for world, region in (("Fields", "farm"), ("castle", "tower")):
            (old / "worlds" / world).mkdir(parents=True)
            (old / "worlds" / world / "regions.yml").write_text(regions(region))
        (old / "config.yml").write_text("summary-on-start: false\n")
        self.comes("fields")
        # Its files are read in the background, and this waits for them.
        self.ask("rg load -w fields", r"fields is loaded\. Regions: 0\.")
        self.ask("soulguard import -n -w castle=later", "Nothing has changed yet")
        start = len(self.server.lines)
        self.ask("soulguard import -f -w castle=later", r"fields: regions taken over: 1\.")
        self.saw(r"later: regions taken over: 1, here already: 0|later: regions taken over: 1\.", start)
        self.ask("rg info -w fields farm", "farm")
        self.ask("rg info -w later tower", "tower")
        for world, region in (("fields", "farm"), ("later", "tower")):
            self.check(f"{region}:" in self.file(world).read_text(), f"{region} is in the file of {world}")
