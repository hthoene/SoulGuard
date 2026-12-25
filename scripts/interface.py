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
from trial_neighbour import install

ADDS = "rent adds flags: rent-price, rent-allowed"
# The handlers of steps, which only somebody who listens keeps awake here.
REST, WAKE = (rf"handlers that {what}: \[.*Moved" for what in ("rest", "wake"))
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

    def expect_not(self, what, pattern, start):
        """After something that comes later."""
        if line := next((l for l in self.lines[start:] if re.search(pattern, l)), None):
            self.failed.append(what)
            report("FAILED", f"{self.pair}: {what}: {line}")
        else:
            report("ok ", f"{self.pair}: {what}")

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

    def finds(self, what, start):
        """SoulGuard finds the flags of Rent when it is switched on after Rent."""
        with self.news:
            line = self.news.wait_for(lambda: next((l for l in self.lines[start:] if re.search("rent adds flags|WrongPhase", l)), None), 10)
        if line and "WrongPhase" in line:
            # Until the WebAssembly layer lets a plugin call others in its `enable`.
            report("WAITS ", f"{self.pair}: for Soulshale: a WASM build asks other plugins in its `enable`")
            start = len(self.lines)
            self.say("soulguard reload")
        self.expect(what, ADDS, start)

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
    server.expect("flags are found at the start", ADDS, 0)
    if server.rent_wasm and server.ours_wasm:
        # The sandbox lets nobody ask one who may do more than they.
        try_it("without the grant", "rent at 1,71,1", "rent At: .*(?i:denied|grant)")
        try_it("the grant", grant, granted)
        try_it("a grant back", "wasm grant soulguard plugins.call.rent", "soulguard may call every function of rent")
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

    flags(server)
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
    install(server.folder / "plugins")
    server.again()
    two_plugins(server)
    try_it("nothing is changed", "rent build 3", "SoulGuard refuses, closed: ")
    events(server)
    server.stop()
    problems += [l for l in server.lines if re.search(r"panick|crashed", l)]
    if problems:
        server.failed.append("no crash")
        report("FAILED", f"{server.pair}:", *problems)


def flags(server):
    """Flags of Rent, set by hand, and what becomes of them when either plugin is off."""
    try_it, turn = server.try_it, server.turn
    price = ("rent price 9,71,1", "Price: 25 a night, may be let: false")
    try_it("the default of a flag", "rent price 9,71,1", "Price: 10 a night, may be let: true")
    try_it("a flag by hand", "rg flag room-001 -w world rent-price 25", "(?i)rent-price", "rent hears: changed room-001")
    try_it("one with a group", "rg flag room-001 -w world -g nonmembers rent-allowed deny", "(?i)rent-allowed")
    try_it("a wrong value", "rg flag room-001 -w world rent-price much", "(?i)whole number")
    try_it("what it comes to", *price)
    try_it("in a list of flags", "rg info room-001 -w world", "rent-price: 25")
    try_it("by a call", "rent change room-002 flag.rent-price=30", "Change: 1 changed")
    try_it("as wrong as by hand", "rent change room-002 flag.rent-price=much", r"unreadable \(change 0\): flags.rent-price")
    try_it("saved", "rg save -w world", "(?i)saved")

    start = len(server.lines)
    turn("rent", False)
    server.expect("nobody listens any more", REST, start)
    try_it("without its plugin", "rg info room-001 -w world", "rent-price: 25")
    start = len(server.lines)
    turn("rent", True)
    server.expect("somebody listens again", WAKE, start)
    try_it("its plugin is back", *price)
    server.expect_not("a flag that is known is not new", "rent adds", start)

    turn("soulguard", False)
    start = len(server.lines)
    turn("soulguard", True)
    server.finds("SoulGuard is back", start)
    if not server.ours_wasm:
        server.expect_not("flags are known before the regions", "Unknown flag", start)
    try_it("with the same values", *price)

    turn("rent", False)
    turn("soulguard", False)
    start = len(server.lines)
    turn("soulguard", True)
    server.expect("a flag of nobody", "rent-price: Unknown flag", start)
    start = len(server.lines)
    turn("rent", True)
    server.expect("its plugin comes later", ADDS, start)
    server.expect("others hear of it", "rent hears: changed room-001, by nobody else", start)
    try_it("its values are read", *price)
    try_it("nothing is unsaved", "rg load -w world", r"world is loaded\. Regions: ")
    try_it("nor lost", *price)


def two_plugins(server):
    """Another plugin has the same flags, and wrong ones. Either one can be the first."""
    server.expect("flags of two plugins", "neighbour adds flags: .*neighbour-note", 0)
    server.expect("another kind", r"(rent|neighbour) adds the flag rent-allowed in vain: (rent|neighbour) has a flag", 0)
    server.expect("one of ours", "neighbour adds the flag pvp in vain: SoulGuard has", 0)
    server.expect("no name", "neighbour adds the flag 1st in vain: a name has", 0)
    server.expect_not("a shared one", "adds the flag rent-price in vain", 0)
    server.try_it("a file with a mistake", "rent at 1,71,1", "SoulGuard refuses, closed: ")
    said = sum("neighbour adds the flag pvp in vain" in line for line in server.lines)
    if said != 1:
        server.failed.append("said once")
        report("FAILED", f"{server.pair}: the console names a wrong flag {said} times")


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
    there = "soulguard: the plugin is busy with the call this one comes from" if server.ours_wasm else r"\[room-004\]"
    server.expect("a step into a region", rf'rent hears: into \["room-004"\], out of \[\], now in .*{there}', start)
    start = len(server.lines)
    server.try_it("a room is shut", "rent shut room-006", "Shut: nobody comes into room-006")
    server.say("tp Guest 49 71 1")
    still = "execute positioned 33 71 1 if entity @a[name=Guest,distance=..2]"
    server.try_it("nobody comes in", still, "Test passed")
    server.expect_not("so nobody hears of it", r'rent hears: into \["room-006"\]', start)
    server.try_it("it is open", "rent open room-006", "Open: room-006 was shut: true")
    guest.go(49, 71, 1)
    server.expect("now somebody does", r'rent hears: into \["room-006"\], out of \["room-004"\]', start)
    guest.leave()


def events(server):
    """Two plugins listen, and one of them says things in the name of SoulGuard."""
    try_it, turn = server.try_it, server.turn
    area = "type: cuboid, min: {x: 0, y: 70, z: 0}, max: {x: 9, y: 79, z: 9}"
    (server.data / "worlds/world/regions.yml").write_text(f"regions:\n  gate: {{{area}}}\n")
    try_it("the file is repaired", "rg load -w world", r"world is loaded\. Regions: 1\.", "rent hears: all all")
    start = len(server.lines)
    forged = "player=00000000-0000-0000-0000-000000000001|way=walk|world=minecraft:overworld|to=1,1,1|left=|entered=lie"
    try_it("a lie", f"neighbour forge soulguard:crossed {forged}", "neighbour: forged")
    try_it("about a region", "neighbour forge soulguard:region change=removed|world=lie|region=lie", "neighbour: forged")
    try_it("the truth", "rent change gate priority=3", "rent hears: changed gate, by rent", "heard soulguard:region: change=changed")
    server.expect_not("nobody believes a lie", "rent hears: .*lie|rent hears: removed", start)
    start = len(server.lines)
    turn("rent", False)
    try_it("one still listens", "rg info gate -w world", "gate")
    server.expect_not("so steps are followed", REST, start)
    start = len(server.lines)
    turn("neighbour", False)
    server.expect("the last one goes", REST, start)
    start = len(server.lines)
    turn("neighbour", True)
    server.expect("the first one comes", WAKE, start)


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
