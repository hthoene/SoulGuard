"""The extra flag chunk-unload: which chunks stay loaded while nobody is there, and that this follows every
change. Part of `server.py test`, on a server of its own, which no player joins.
"""

import time

from trial_neighbour import install

BOX = "type: cuboid, min: {{x: {}, y: 0, z: 0}}, max: {{x: {}, y: 9, z: {}}}"
DENY = "flags: {chunk-unload: deny}"
FARM, BARN, MOVED, FIELD, NEW, LARGE = 400, 800, 1200, 1600, 2000, 4000
# The large one has 32 × 32 chunks, exactly as many as a world keeps by default.
REGIONS = f"""regions:
  __global__: {{type: global, {DENY}}}
  farm: {{{BOX.format(FARM, FARM + 31, 15)}, {DENY}}}
  kept: {{type: global, {DENY}}}
  barn: {{{BOX.format(BARN, BARN + 15, 15)}, parent: kept}}
  large: {{{BOX.format(LARGE, LARGE + 511, 511)}, {DENY}}}
"""
FIELDS = f"regions:\n  field: {{{BOX.format(FIELD, FIELD + 15, 15)}, {DENY}}}\n"
LIMIT = r"regions\.yml: .*this world may keep 1024 chunks: large \(1024\)"
EXTRA = "minecraft:extra"
# SoulGuard names such a world by its folder at the server, world/dimensions/minecraft/extra.
EXTRA_FOLDER = "world_dimensions_minecraft_extra"


class Trial:
    def __init__(self, wasm, server, player, report):
        self.build, self.wasm = "WASM" if wasm else "native", wasm
        self.new_server, self.report = server, report
        self.failed = []

    def check(self, is_right, what):
        """Goes on after a mistake, so that all of them are seen."""
        self.report("ok " if is_right else "NOT", self.build, what)
        if not is_right:
            self.failed.append(what)

    def run(self):
        """The first start writes the files, the second one has everything."""
        self.server = self.new_server(self.wasm, trial="-chunks")
        self.server.stop()
        plugins = self.server.folder / "plugins"
        self.config = next(plugins.rglob("config.toml"))
        self.config.write_text("")
        install(plugins)
        for world, text in (("world", REGIONS), (EXTRA_FOLDER, FIELDS)):
            self.file(world).parent.mkdir(parents=True, exist_ok=True)
            self.file(world).write_text(text)
        self.server = self.new_server(self.wasm, again=True, trial="-chunks")
        self.start()
        self.changes()
        self.settings()
        self.files()
        self.worlds()
        if self.wasm:
            self.again()
        self.server.stop()
        if self.failed:
            raise SystemExit(f"{len(self.failed)} of the kept chunks: {self.failed}")

    def file(self, world):
        return self.config.parent / "worlds" / world / "regions.yml"

    def is_loaded(self, x, world="overworld"):
        return "passed" in self.server.ask(f"execute in {world} if loaded {x} 0 0", r"Test (passed|failed)")

    def become(self, what, loaded=(), gone=(), world="overworld"):
        """A chunk nobody needs goes after five seconds."""
        end = time.monotonic() + 20
        while True:
            wrong = [x for x in loaded if not self.is_loaded(x, world)] + [x for x in gone if self.is_loaded(x, world)]
            if not wrong or time.monotonic() > end:
                return self.check(not wrong, f"{what}: {wrong or 'as expected'}")
            time.sleep(0.1)

    def flag(self, region, value, pattern, world="world"):
        self.report("ok ", self.build, self.server.ask(f"rg flag -w {world} {region} chunk-unload {value}", pattern))

    def reload(self, settings):
        self.config.write_text(settings)
        self.server.ask("soulguard reload", r"Settings and texts are up to date")

    def start(self):
        self.become("kept from the start on, by a parent as well", [FARM, FARM + 31, BARN], [FARM + 80, LARGE])
        self.server.wait_for(LIMIT, 10)
        self.server.wait_for(r"regions\.yml: chunk-unload does nothing on __global__", 10)
        named = [line for line in self.server.lines if "chunk-unload does nothing" in line or "Not kept loaded" in line]
        self.check(len(named) == 2, f"what is not kept is named once each: {named}")

    def changes(self):
        self.flag("farm", "allow", "is now: allow")
        self.server.ask("rg setparent -w world barn", "barn")
        self.become("neither the flag nor the parent", gone=[FARM, FARM + 31, BARN])
        self.flag("farm", "deny", r"of this region that stay loaded: 2\. In this world: 2 of at most 1024\.")
        self.server.ask("rg setparent -w world barn kept", "kept is the parent of barn")
        self.become("both again", [FARM, FARM + 31, BARN])
        self.flag("large", "deny", r"Not kept loaded, because this world may keep 1024 chunks: large \(1024\)")
        self.server.ask(f"rg redefine -w world -b {MOVED},0,0,{MOVED + 15},9,15 farm", "farm has another place")
        self.become("a region that moves", [MOVED, BARN], [FARM, FARM + 31])
        self.server.ask("rg remove -w world farm", "farm is removed")
        self.become("one that is removed", [BARN], [MOVED])
        self.flag("__global__", "deny", "chunk-unload does nothing on __global__")

    def settings(self):
        corners = [LARGE, LARGE + 511]
        self.reload("extra-flags.max-kept-chunks = 0\n")
        self.become("without a limit", [BARN, *corners])
        self.reload('extra-flags.switched-off = ["chunk-unload"]\n')
        self.become("switched off", gone=[BARN, *corners])
        start = len(self.server.lines)
        self.reload("")
        self.become("switched on with the limit", [BARN], corners)
        self.server.wait_for(LIMIT, 10, start)

    def files(self):
        self.file("world").write_text(FIELDS)
        self.server.ask("rg load -f -w world", r"world is loaded\. Regions: 1\.")
        self.become("another file", [FIELD], [BARN])

    def worlds(self):
        box = f"{NEW},0,0,{NEW + 15},9,15"
        self.server.ask(f"rg define -w world_nether -b {box} new", "new is a region now")
        self.flag("new", "deny", "stay loaded: 1", "world_nether")
        self.become("in another dimension", [NEW], [FIELD], "the_nether")
        for how in ("comes", "comes again"):
            start = len(self.server.lines)
            self.server.ask("neighbour create extra", "neighbour: created")
            self.server.wait_for(r"extra is loaded\. Regions: 1\.", 20, start)
            self.become(f"a world that {how}", [FIELD], [BARN], EXTRA)
            self.server.ask("neighbour unload extra", "Unloaded world extra")

    def again(self):
        """The layer can load a plugin again while the server runs."""
        start = len(self.server.lines)
        self.server.say("wasm reload soulguard")
        self.server.wait_for(r"world is loaded\. Regions: 1\.", 30, start)
        self.flag("field", "deny", "stay loaded: 1")
        self.become("after a reload of the plugin", [FIELD], [BARN])
        self.flag("field", "clear", "is no longer set")
        self.become("nothing is left over from before", gone=[FIELD])
