#!/usr/bin/env python3
"""The interface for other plugins (docs/api.md) between real plugins on real servers: SoulGuard, and
the example Rent, which uses it, each as native and as WASM build.

usage: interface.py [native-native | wasm-native | native-wasm | wasm-wasm]...

The first word is the build of SoulGuard, the second that of Rent. All of them run side by side if
none is named. Builds the packages first; SKIP_BUILD=1 uses those in dist/. SERVER and LAYER are
those of server.py. By starting the servers you accept Minecraft's EULA
(https://aka.ms/MinecraftEULA).
"""

import atexit
import os
import re
import subprocess
import sys
import threading

from project import ROOT
from server import Player, Server, build_tester, end_servers, report, server_program

PAIRS = ["native-native", "wasm-native", "native-wasm", "wasm-wasm"]


class Trial(Server):
    """A server with both plugins, and what has gone wrong on it."""

    def __init__(self, pair):
        self.pair, self.failed = pair, []
        self.ours_wasm, self.rent_wasm = (build == "wasm" for build in pair.split("-"))
        rent = ("plugins/wasm", ROOT / "dist/rent.wasm") if self.rent_wasm else ("plugins", ROOT / "dist/rent.soul")
        super().__init__(self.ours_wasm, trial=f"-interface-{pair}", also=[rent])
        self.data = self.folder / ("plugins/wasm" if self.ours_wasm else "plugins") / "soulguard"

    def again(self):
        """Starts it once more with what it left."""
        super().__init__(self.ours_wasm, again=True, trial=f"-interface-{self.pair}")

    def expect(self, what, pattern, start, seconds=10):
        """Goes on after a miss, so that one run shows all of them."""

        def find():
            return next((l for l in self.lines[start:] if re.search(pattern, l)), None)

        with self.news:
            line = self.news.wait_for(find, seconds) and find()
        if line:
            line = re.sub(r"^.*?(INFO|WARN|ERROR)\S*\s*", "", line)
            report("ok ", f"{self.pair}: {what}:", line[:200])
        else:
            tail = "\n     ".join([l for l in self.lines[start:] if "/DEBUG]" not in l][-8:])
            self.failed.append(what)
            report("FAILED", f"{self.pair}: {what}: no line like {pattern!r} in\n     {tail}")

    def try_it(self, what, command, *patterns):
        start = len(self.lines)
        self.say(command)
        for pattern in patterns:
            self.expect(what, pattern, start)

    def turn(self, plugin, on):
        word = "(turned )?on|enabled" if on else "(turned )?off|disabled"
        self.try_it(
            f"{plugin} is {'on' if on else 'off'}",
            f"soulshale plugins {'enable' if on else 'disable'} {plugin}",
            rf"(?i){plugin}.* (is )?({word})",
        )

    def settings(self, section, *changes):
        """Changes settings of SoulGuard and has it read them."""
        file = self.data / "config.toml"
        before, behind = file.read_text().split(f"\n[{section}]\n")
        for old, new in changes:
            if old not in behind:
                sys.exit(f"{file} has no line {old}")
            behind = behind.replace(old, new, 1)
        file.write_text(f"{before}\n[{section}]\n{behind}")
        self.try_it("settings are read again", "soulguard reload", "Settings and texts are up to date")


def trial(server):
    try_it = server.try_it
    grant = "wasm grant rent plugins.call.soulguard"
    granted = "rent may call every function of soulguard"
    if server.rent_wasm and server.ours_wasm:
        # The sandbox lets nobody ask one who may do more than they.
        try_it("without the grant", "rent at 1,71,1", "rent At: .*(?i:denied|grant)")
        try_it("the grant", grant, granted)
    try_it("an open function", "rent at 1,71,1", r"rent At: \[\], pvp is ")
    try_it("no such flag", "rent at 1,71,1 flag=pvpp", "SoulGuard refuses, not-found: there is no flag pvpp")
    try_it("no such world", "rent at 1,71,1 world=minecraft:nowhere", "SoulGuard refuses, not-loaded: ")
    if server.rent_wasm and not server.ours_wasm:
        try_it("without the grant", "rent build 3", "rent Build: .*(?i:denied|grant)")
        try_it("the grant", grant, granted)

    try_it("many regions in one call", "rent build 3", "rent Build: 4 changed", "rent hears: made hotel, by rent")
    try_it("seen by the next call", "rent at 9,71,1", r"\[room-001\], pvp is deny")
    try_it("seen by commands", "rg info room-001 -w world", "(?i)hotel")
    try_it("the same once more", "rent build 3", "rent Build: 0 changed")
    try_it("somebody moves in", "rent let room-001 to=nobody", "Let: 1 changed", "rent hears: changed room-001, by rent")
    try_it(
        "what a region has", "rent show room-001",
        r"room-001 is cuboid minecraft:overworld 8,70,0 15,74,7, priority 2, child of hotel, .*"
        r'members \["00000000-0000-0000-0000-000000000001"\], flags \{"chest-access": "allow"\}',
    )  # fmt: skip
    try_it("whose regions", "rent list member=nobody", "List: 1 regions .*: room-001")
    try_it("somebody moves out", "rent end room-001", "End: 1 changed")
    try_it("nobody has any", "rent list member=nobody", "List: 0 regions")
    try_it("a change by hand", "rg flag room-002 -w world pvp allow", "rent hears: changed room-002, by nobody else")
    try_it("is seen", "rent at 17,71,1", r"\[room-002\], pvp is allow")

    refusals = [
        ("change room-001 do=make", r"exists \(change 0\)"),
        ("change nothing priority=1", r"not-found \(change 0\): there is no region nothing"),
        ("change room-001 parent=nothing", r"not-found \(change 0\): there is no region nothing"),
        ("change hotel parent=room-001", r"circle \(change 0\)"),
        ("change hotel do=remove", r"has-children \(change 0\)"),
        ("change room-001 flag.pvp=perhaps", r"unreadable \(change 0\): flags.pvp cannot be read: .*allow"),
        ("change room-001 flag.deny-spawn=no_such_being", r"unreadable \(change 0\): .*no_such_being"),
        ("change __global__ do=make", r"global \(change 0\)"),
        ("build 1000", "limit: one call has at most 1000 changes"),
        ("many 1001", "limit: one call is about at most 1000 places"),
        ("pass nobody", "offline: "),
        ("show nothing", "not-found: there is no region nothing"),
    ]
    for command, pattern in refusals:
        try_it("a refusal", f"rent {command}", f"SoulGuard refuses, {pattern}")
    try_it("a wrong field", "rent change room-001 children=keep", r"failed: .*the field changes\[0\]\.children")
    try_it("a wrong word", "rent change room-001 do=burn", r"failed: .*the field changes\[0\]\.do")
    try_it("a wrong area", "rent list area=cuboid+minecraft:the_nether+0,0,0+1,1,1", "failed: .*the field area")

    try_it("a large house", "rent build 900", "Build: 897 changed", "rent hears: all all, by rent")
    try_it("in parts", "rent list", "List: 901 regions with .*, 100 in the first part: hotel, room-000")
    try_it("behind a name", "rent list after=room-897", "List: 2 regions .*: room-898, room-899")
    try_it("near a place", "rent list area=cuboid+minecraft:overworld+0,70,0+20,70,0", "List: 3 regions")
    try_it("many places", "rent many 1000", "Many: 1000 places, 1000 in regions, no fights at 992")

    trap = "rent change trap do=make if-exists=replace flag.console-command-on-entry=say+hi"
    if server.rent_wasm:
        try_it("a sandbox and commands", trap, r"off \(change 0\): plugins in the sandbox may not set")
        server.settings("api", ("commands-from-sandbox = false", "commands-from-sandbox = true"))
    try_it("a flag that runs commands", trap, "Change: 1 changed")
    server.settings("api", ("log-changes = false", "log-changes = true"))
    try_it("a line in the log", "rent change trap priority=7", "the plugin rent has called regions.change .*trap")
    server.settings("api", ("denied-plugins = []", 'denied-plugins = ["rent"]'))
    try_it("a plugin that is shut out", "rent at 1,71,1", "SoulGuard refuses, off: ")
    server.settings("api", ('denied-plugins = ["rent"]', "denied-plugins = []"), ("enabled = true", "enabled = false"))
    try_it("switched off", "rent at 1,71,1", "SoulGuard refuses, off: ")
    server.settings("api", ("enabled = false", "enabled = true"))

    player(server)
    server.turn("soulguard", False)
    try_it("without SoulGuard", "rent at 1,71,1", "no SoulGuard: ")
    server.turn("soulguard", True)
    try_it("with it again", "rent at 1,71,1", r"\[room-000\], pvp is deny")
    # In the sandbox 50 ms are the end of a call.
    try_it("cost", f"rent cost {200 if server.rent_wasm else 20_000}", "rent Cost: .* µs a call")
    report("   ", f"{server.pair}: load {os.getloadavg()[0]:.0f} on {os.cpu_count()} processors")

    server.settings("regions", ("enable = true", "enable = false"))
    try_it("no regions are wanted", "rent at 1,71,1", r"At: \[\], pvp is ")
    try_it("and none are made", "rent build 3", "SoulGuard refuses, off: ")
    server.settings("regions", ("enable = false", "enable = true"))
    server.stop()
    problems = [l for l in server.lines if re.search(r"panick|crashed", l)]

    (server.data / "worlds/world/regions.yml").write_text("regions:\n  gate: {type: cuboid\n")
    server.again()
    try_it("a file with a mistake", "rent at 1,71,1", "SoulGuard refuses, closed: ")
    try_it("nothing is changed", "rent build 3", "SoulGuard refuses, closed: ")
    server.stop()
    problems += [l for l in server.lines if re.search(r"panick|crashed", l)]
    if problems:
        server.failed.append("no crash")
        report("FAILED", f"{server.pair}:", *problems)


def player(server):
    """Somebody on the way through the house."""
    guest = Player(server, "Guest")
    server.try_it("somebody in the game", "rent pass Guest", "Pass: bypass false")
    server.try_it("an operator", "op Guest", "(?i)operator")
    server.try_it("passes", "rent pass Guest", "Pass: bypass true")
    server.try_it("moves in", "rent let room-004 to=Guest", "Let: 1 changed")
    server.try_it("as somebody they know", "rent list owner=Guest", "List: 0 regions")
    server.try_it("their room", "rent list member=Guest", "List: 1 regions .*: room-004")
    start = len(server.lines)
    guest.go(33, 71, 1)
    # A sandbox lets nobody in twice.
    there = "soulguard: the plugin is running already" if server.ours_wasm else r"\[room-004\]"
    server.expect("a step into a region", rf'rent hears: into \["room-004"\], out of \[\], now in .*{there}', start)
    guest.leave()


def main():
    atexit.register(end_servers)
    pairs = sys.argv[1:] or PAIRS
    if unknown := set(pairs) - set(PAIRS):
        sys.exit(f"{', '.join(unknown)}?\n{__doc__}")
    server_program()
    if not os.environ.get("SKIP_BUILD"):
        for plugin in (".", "examples/rent"):
            subprocess.run([ROOT / "scripts/package.sh"], check=True, env=os.environ | {"PLUGIN": plugin})
    build_tester()
    failed = {pair: ["it did not come to its end"] for pair in pairs}

    def one(pair):
        try:
            server = Trial(pair)
            trial(server)
            failed[pair] = server.failed
        except (SystemExit, Exception) as end:
            failed[pair] = [str(end)]

    threads = [threading.Thread(target=one, args=(pair,)) for pair in pairs]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    for pair in pairs:
        report(f"{pair}:", "; ".join(failed[pair]) or "everything works")
    if any(failed.values()):
        sys.exit(1)


if __name__ == "__main__":
    main()
