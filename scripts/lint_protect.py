#!/usr/bin/env python3
"""Keeps the protection shared with SoulPlots free of what belongs to one plugin (docs/CONVENTIONS.md,
part 2), and all handlers where the list of what stays refused after a crash finds them. Prints
every violation."""

import re
import sys
import tomllib

from project import ROOT

CRATES = ["crates/soulkit-protect", "crates/soulkit-protect-server"]
# What only one plugin has. `scripts/lint.py` looks for the names of the plugins.
WORDS = re.compile(r"region|plot", re.IGNORECASE)
# The events a handler may have outside of `Handlers`. They refuse nothing, or only where players
# go, which a crash has to leave alone: see crates/soulguard/src/crash.rs.
BESIDE = """
    PlayerBedEnter PlayerChangeWorld PlayerInteract PlayerJoin PlayerLeave PlayerMove PlayerRespawn
    PlayerTeleport PlayersMoved ResourcesReloaded VehicleEnter VehicleMove WorldLoad WorldUnload
""".split()
SUBSCRIBES = re.compile(r"\.on::<(?:\w+::)*(\w+)>")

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
for file in sorted((ROOT / "crates").rglob("*.rs")):
    for number, line in enumerate(file.read_text().splitlines(), 1):
        found = SUBSCRIBES.search(line)
        if found and found[1] not in ["E", *BESIDE]:
            where = f"{file.relative_to(ROOT)}:{number}"
            problems.append(f"{where}: take {found[1]} in with Handlers::add")

print("\n".join(problems))
sys.exit(bool(problems))
