"""Regions go by the name of a world. With `new-world-starts-empty` a new world under an old name
begins without any, and the old one finds its own again. Part of `server.py test`, on a server of its own."""

import re
import shutil

from trial_neighbour import install
from trial_worlds import Trial as Worlds
from trial_worlds import regions

NAME = "mine"
OTHER = r"This is another world than before.*The regions of the old one are in"
KEEPS = r"This is another world than before.*It keeps the regions"


class Trial(Worlds):
    def lists(self, *names):
        """These regions and no others are in force."""
        for name in ("old", "new"):
            answer = "Region" if name in names else "no region"
            found = self.server.ask(f"rg info -w {NAME} {name}", rf"(?i)region.*{name}|{name}.*region")
            self.check(("no region" in found.lower()) == (name not in names), f"{answer} {name}: {found}")

    def leave(self, to):
        """The world goes, and its folder is put somewhere else."""
        self.ask(f"neighbour unload {NAME}", "Unloaded world")
        shutil.move(self.folder, self.server.folder / to)

    def comes_with(self, *names):
        """The world is there again, with these regions."""
        start = self.comes(NAME)
        # Its files are read in the background.
        self.saw(rf"{NAME} is loaded\. Regions: 1\." if names else OTHER, start)
        self.lists(*names)
        return start

    def whose(self):
        text = self.file(NAME, "identity.txt").read_text()
        return re.search(r"^world: (.+)$", text, re.MULTILINE)[1]

    def told(self, pattern):
        return sum(bool(re.search(pattern, line)) for line in self.server.lines)

    def aside(self):
        others = self.worlds / NAME / "other-worlds"
        return sorted(folder.name for folder in others.iterdir()) if others.exists() else []

    def run(self):
        self.server = self.new_server(self.wasm, trial="-identity")
        self.server.stop()
        folder = self.server.folder
        self.folder = folder / "world/dimensions/minecraft" / NAME
        self.worlds = next((folder / "plugins").rglob("config.toml")).parent / "worlds"
        install(folder / "plugins")
        # As the published version leaves it: nothing says whose the regions are.
        self.file(NAME).parent.mkdir(parents=True)
        self.file(NAME).write_text(regions("old"))
        self.server = self.new_server(self.wasm, again=True, trial="-identity")
        self.comes_with("old")
        identity = self.file(NAME, "identity.txt")
        first = self.whose()

        # As shipped, regions stay with the name; the console says so once, not for each world.
        self.leave("shipped-1")
        self.comes_with("old")
        self.saw(KEEPS)
        second = self.whose()
        self.leave("shipped-2")
        self.comes_with("old")
        self.check(len({first, second, self.whose()}) == 3, "each new identity is noted")
        self.check(self.told(KEEPS) == 1, "the console says once that the regions stay")
        self.check(not self.aside() and not self.told(OTHER), "nothing is put aside")
        first = self.whose()

        # From here on a new world starts empty.
        self.file(NAME, "config.toml").write_text("regions.new-world-starts-empty = true\n")
        self.leave("old-world")
        self.comes_with()
        self.check(self.whose() != first, "the new world has another identity")
        self.check(self.file(NAME, "config.toml").exists(), "the settings stay with the name")
        aside = self.aside()
        self.check(len(aside) == 1, f"the old regions are put aside: {aside}")
        self.ask(f"rg define -w {NAME} -b 0,0,0,9,9,9 new", "new is a region now")
        self.lists("new")

        # Right after a change that is not on the disk yet.
        self.leave("new-world")
        shutil.move(folder / "old-world", self.folder)
        self.comes_with("old")
        self.check(self.whose() == first, "the old world has its identity")
        self.check(self.aside() != aside and len(self.aside()) == 1, "the new regions are put aside")

        # A copy without the file of its identity, as after a move by hand.
        self.ask(f"neighbour unload {NAME}", "Unloaded world")
        for file in ("data/paper/metadata.dat", "uid.dat"):
            (self.folder / file).unlink(missing_ok=True)
        self.comes_with()
        self.ask(f"rg takeback -w {NAME}", rf"The regions from .* belong to {NAME} now")
        self.server.wait_for(rf"{NAME} is loaded\. Regions: 1\.", 10)
        self.lists("old")
        self.ask(f"rg takeback -w {NAME} nowhere", "Nothing was put aside")
        self.lists("old")

        # Switched off again: nothing comes back by itself, and nothing is lost.
        self.file(NAME, "config.toml").unlink()
        aside = self.aside()
        self.leave("shipped-3")
        self.comes_with("old")
        self.check(self.aside() == aside and self.told(KEEPS) == 2, "what is put aside stays there")

        # Over a start, with a damaged file beside.
        self.server.stop()
        text = identity.read_text()
        start = "\n[extra-worlds.mine]\n"
        with open(folder / "soulshale.toml", "a") as settings:
            settings.write(start)
        self.server = self.new_server(self.wasm, again=True, trial="-identity")
        self.saw(rf"{NAME} is loaded\. Regions: 1\.")
        self.check(not any(re.search(OTHER, line) for line in self.server.lines), "a restart changes nothing")
        self.check(identity.read_text() == text, "the identity stays")
        self.server.stop()
        identity.write_text("damaged")
        self.server = self.new_server(self.wasm, again=True, trial="-identity")
        self.saw(r"identity\.txt: The file is damaged")
        self.saw(rf"{NAME} is loaded\. Regions: 1\.")
        self.lists("old")
        self.check(self.whose() in text, "the identity is written anew")
        self.server.stop()
        if self.failed:
            raise SystemExit(f"{len(self.failed)} of regions and identities: {self.failed}")
