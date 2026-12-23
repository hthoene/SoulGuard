#!/usr/bin/env python3
"""Keeps the protection shared with SoulPlots free of what belongs to one plugin (docs/CONVENTIONS.md,
part 2). Prints every violation."""

import re
import sys
import tomllib

from project import ROOT

CRATES = ["crates/soulkit-protect", "crates/soulkit-protect-server"]
# What only one plugin has. `scripts/lint.py` looks for the names of the plugins.
WORDS = re.compile(r"region|plot", re.IGNORECASE)

problems = []
for crate in CRATES:
    manifest = tomllib.loads((ROOT / crate / "Cargo.toml").read_text())
    needed = {**manifest.get("dependencies", {}), **manifest.get("dev-dependencies", {})}
    for name in needed:
        if name.startswith("soulguard"):
            problems.append(f"{crate}/Cargo.toml: must not depend on {name}")
    for file in sorted((ROOT / crate).rglob("*.rs")):
        for number, line in enumerate(file.read_text().splitlines(), 1):
            if found := WORDS.search(line):
                where = f"{file.relative_to(ROOT)}:{number}"
                problems.append(f"{where}: \"{found[0]}\" is a word of one plugin")

print("\n".join(problems))
sys.exit(bool(problems))
