#!/usr/bin/env python3
"""The interface for other plugins (docs/api.md) between real plugins on real servers: SoulGuard, and
the example Rent, which uses it, each as native and as WASM build, and a plugin in Java, which
JAVA_HOME switches on: a JDK of version 25 or newer.

usage: interface.py [native-native | wasm-native | native-wasm | wasm-wasm]...

The first word is the build of SoulGuard, the second that of Rent. All of them run side by side if
none is named. Builds the packages first; SKIP_BUILD=1 uses those in dist/. SERVER and LAYER are
those of server.py. By starting the servers you accept Minecraft's EULA
(https://aka.ms/MinecraftEULA).
"""

import atexit
import os
import pathlib
import re
import subprocess
import sys
import threading
import time

import java
from fights import offline
from project import ROOT
from server import Player, Server, build_tester, end_servers, report, server_program
from trial_neighbour import install

ADDS = "rent adds flags: rent-price, rent-allowed"
# The handlers of steps, which only somebody who listens keeps awake here.
REST, WAKE = (rf"handlers that {what}: \[.*Moved" for what in ("rest", "wake"))
# Not what the server says about the run before, which `lost` has killed.
CRASH = r"panick|(?<!or it )crashed"
PAIRS = ["native-native", "wasm-native", "native-wasm", "wasm-wasm"]


class Trial(Server):
    """A server with both plugins, and what has gone wrong on it."""

    def __init__(self, pair, doorman):
        self.pair, self.failed = pair, []
        self.ours_wasm, self.rent_wasm = (build == "wasm" for build in pair.split("-"))
        rent = ("plugins/wasm", ROOT / "dist/rent.wasm") if self.rent_wasm else ("plugins", ROOT / "dist/rent.soul")
        # Java beside each build of SoulGuard, once.
        self.has_java = doorman and not self.rent_wasm
        more = [("plugins", java.layer()), ("plugins", doorman)] if self.has_java else []
        super().__init__(self.ours_wasm, trial=f"-interface-{pair}", also=[rent, *more])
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
            rf"(?i){plugin}.* (is )?({word})|{'enabled' if on else 'disabled'} {plugin}",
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

    versions(server)
    tests(server)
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
    lost(server)
    server.stop()
    problems = [l for l in server.lines if re.search(CRASH, l)]

    (server.data / "worlds/world/regions.yml").write_text("regions:\n  gate: {type: cuboid\n")
    install(server.folder / "plugins")
    server.again()
    two_plugins(server)
    try_it("nothing is changed", "rent build 3", "SoulGuard refuses, closed: ")
    events(server)
    server.stop()
    problems += [l for l in server.lines if re.search(CRASH, l)]
    if problems:
        server.failed.append("no crash")
        report("FAILED", f"{server.pair}:", *problems)


def version(server, region, field):
    """The version of a value, as Rent reads it."""
    line = server.ask(f"rent show {region} versions=true", r"rent Show: area=")
    found = re.search(rf" {re.escape(field)}=(\w+)", line)
    return found[1] if found else "none"


def swap(server, region, flag, value, seen):
    """Rent sets a flag it has seen with this version, and hears the new one."""
    line = server.ask(f"rent change {region} flag.{flag}={value} seen.flags.{flag}={seen}", r"rent Change: 1 changed, now")
    return re.search(rf"flags\.{flag}=(\w+)", line)[1]


def versions(server):
    """Two callers change the same region, and whether that is on the disk."""
    try_it, pvp = server.try_it, "flags.pvp"
    start = len(server.lines)
    seen, tnt = version(server, "room-002", pvp), version(server, "room-002", "flags.tnt")
    new = swap(server, "room-002", "pvp", "deny", seen)
    late = f"rent change room-002 flag.pvp=allow seen.{pvp}={seen}"
    refused = rf'conflict \(change 0\): .*; {pvp} is Some\(Text\("deny"\)\), version {new}, by '
    try_it("the second one of two", late, refused + "plugin rent")
    try_it("another flag", f"rent change room-002 flag.tnt=deny seen.flags.tnt={tnt}", "Change: 1 changed")
    try_it("it waits for the disk", f"rent saved room-002 seen.{pvp}={new}", "Saved: (waiting|saved), ")
    server.expect("it is on the disk", "rent hears: minecraft:overworld is saved: true", start)
    try_it("which can be asked", f"rent saved room-002 seen.{pvp}={new}", "Saved: saved, everything: true")
    try_it("not the one before", f"rent saved room-002 seen.{pvp}={seen}", "Saved: different, ")
    try_it("by a command", "rg flag room-002 -w world pvp allow", "rent hears: changed room-002, by nobody else")
    try_it("which is a conflict", f"rent change room-002 flag.pvp=allow seen.{pvp}={new}", r"conflict .*Text\(\"allow\"\).*, by console")

    file, now = server.data / "worlds/world/regions.yml", version(server, "room-002", pvp)
    wait_saved(server, "room-002", pvp, now)
    file.write_text(with_pvp(file.read_text(), "room-002", "deny"))
    try_it("the file by hand", "rg load -w world", r"world is loaded\. Regions: ")
    hand = rf'conflict .*Text\("deny"\).*version {new}, by file'
    try_it("which is one, too", f"rent change room-002 flag.pvp=allow seen.{pvp}={now}", hand)
    if server.has_java:
        start = len(server.lines)
        look = server.ask(f"doorman look room-002 {pvp}", "doorman look: ").split()[-1]
        try_it("Java sees the same version", f"rent saved room-002 seen.{pvp}={look}", "Saved: saved, ")
        try_it("Java changes it", f"doorman swap room-002 pvp allow {look}", rf"doorman swap: changed, now .*{pvp}={now}")
        try_it("Java is too late", f"doorman swap room-002 pvp allow {look}", rf"doorman swap: refused, conflict .*id=doorman.*{now}")
        server.expect("Java hears of the disk", "doorman hears: minecraft:overworld is saved: true", start)
        try_it("Java asks for the disk", f"doorman saved room-002 {pvp} {now}", r"doorman saved: \{all=true, regions=\[saved\]")
    else:
        now = swap(server, "room-002", "pvp", "allow", new)

    # Whatever is written to this device finds a full disk. A sandbox may not even open it.
    full = pathlib.Path(f"{file}.part")
    wait_saved(server, "room-002", pvp, now)
    full.symlink_to("/dev/full")
    start = len(server.lines)
    new = swap(server, "room-002", "pvp", "deny", version(server, "room-002", pvp))
    server.expect("the disk is full", "rent hears: minecraft:overworld is saved: false .*regions.yml", start)
    failed = r"Saved: failed, everything: false\. .*regions.yml"
    try_it("which can be asked, too", f"rent saved room-002 seen.{pvp}={new}", failed)
    full.unlink(missing_ok=True)
    server.expect("there is room again", "rent hears: minecraft:overworld is saved: true", start, 20)
    try_it("and it is saved", f"rent saved room-002 seen.{pvp}={new}", "Saved: saved, everything: true")

    # Somebody has edited the file and made a mistake, and it was not read.
    whole = file.read_text()
    file.write_text("regions:\n  gate: {type: cuboid\n")
    start = len(server.lines)
    new = swap(server, "room-002", "pvp", "allow", new)
    server.expect("a file with a mistake stays", "is saved: false .*regions.conflict.yml", start)
    try_it("and it is known", f"rent saved room-002 seen.{pvp}={new}", r"Saved: failed, .*regions.conflict.yml")
    file.write_text(with_pvp(whole, "room-002", "allow"))
    try_it("it is repaired", "rg load -w world -f", r"world is loaded\. Regions: ")
    try_it("and right", f"rent saved room-002 seen.{pvp}={new}", "Saved: (saved|different), everything: true")
    server.turn("soulguard", False)
    server.turn("soulguard", True)
    now = version(server, "room-002", pvp)
    new = swap(server, "room-002", "pvp", "deny" if now == new else "allow", now)
    # A plugin that is switched off saves first.
    server.turn("soulguard", False)
    start = len(server.lines)
    server.turn("soulguard", True)
    server.finds("it is back with flags of others", start)
    try_it("after it was loaded anew", f"rent saved room-002 seen.{pvp}={new}", "Saved: saved, everything: true")
    # As the trials behind this one want it.
    server.say("rg flag room-002 -w world pvp allow")


def with_pvp(text, region, value):
    """The file of a world as somebody edits it who gives a region another `pvp`."""
    text, times = re.subn(rf"(\n +{region}:.*?pvp: )\w+", rf"\g<1>{value}", text, count=1, flags=re.DOTALL)
    if not times:
        sys.exit(f"{region} has no pvp in its file")
    return text


def wait_saved(server, region, field, now):
    """Until a value is on the disk."""
    end = time.monotonic() + 15
    while "Saved: saved, everything: true" not in server.ask(f"rent saved {region} seen.{field}={now}", "rent Saved: "):
        if time.monotonic() > end:
            sys.exit(f"{field} of {region} is not saved")
        time.sleep(0.2)


def lost(server):
    """The server is killed between a change and saving it."""
    # The settings that switch regions off and on again have them read anew.
    now = version(server, "room-003", "flags.pvp")
    new = swap(server, "room-003", "pvp", "allow", now)
    server.process.kill()
    server.process.wait()
    if any(re.search(CRASH, line) for line in server.lines):
        server.failed.append("no crash before the kill")
    server.again()
    server.expect("it starts again", r"world is loaded\. Regions: ", 0, 30)
    server.try_it("the change is lost", f"rent saved room-003 seen.flags.pvp={new}", "Saved: different, everything: true")
    server.try_it("the one before is there", f"rent saved room-003 seen.flags.pvp={now}", "Saved: saved, everything: true")


def tests(server):
    """What flags let somebody do in room-000, whose chests only members open and nobody lights."""
    set_up = "rent change room-000 flag.chest-access=allow group.chest-access=members flag.lighter=deny"
    server.try_it("a room with flags", set_up, "Change: 1 changed")
    for who, chest, build in (
        ("", False, False),
        (" standing=stranger", False, False),
        (" standing=member", True, True),
        (" standing=owner", True, True),
        (" player=nobody", False, False),
        # Blocks in the same region belong to it, those of the next room do not.
        (" from=2,71,1", True, True),
        (" from=9,71,1", False, False),
    ):
        may = lambda is_so: f"May: {str(is_so).lower()}$"
        server.try_it(f"chests{who}", f"rent may 1,71,1 flag=chest-access{who}", may(chest))
        server.try_it(f"building{who}", f"rent may 1,71,1{who}", may(build))
        server.try_it(f"fire{who}", f"rent may 1,71,1 flag=lighter{who}", may(False))
        server.try_it(f"fire far away{who}", f"rent may 1,200,1 flag=lighter{who}", may(True))
    server.try_it("nobody says no", "rent may 1,71,1 flag=tnt otherwise=allow", "May: true$")
    server.try_it("nobody says yes", "rent may 1,200,1 flag=tnt otherwise=deny", "May: false$")
    server.try_it("a flag without yes and no", "rent may 1,71,1 flag=greeting", r"failed: .*the field flags\[0\]")
    server.try_it("two at once", "rent may 1,71,1 player=nobody standing=owner", "failed: .*the field standing")
    server.try_it("an unknown flag", "rent may 1,71,1 flag=pvpp", "not-found: there is no flag pvpp")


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

    if server.has_java:
        turn("Doorman", False)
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
    if server.has_java:
        turn("Doorman", True)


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
    there = "soulguard: the plugin is running already" if server.ours_wasm else r"\[room-004\]"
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
    fight(server, guest)
    guest.leave()


def fight(server, guest):
    """A hit that the hotel refuses, and all events as a plugin in Java hears them."""
    server.say("gamemode survival Guest")
    server.say("rg flag __global__ -w world pvp")
    other = Player(server, "Other")
    server.say("gamemode survival Other")
    other.go(50, 71, 1)
    guest.go(49, 71, 1)
    id = offline("Other").hex
    line = guest.wait_for_being(id)
    start = len(server.lines)
    guest.do(f"hit {line}")
    server.expect("fields in Rust", r"rent hears: a fight at 50, refused by hotel", start)
    if server.has_java:
        try_java(server, guest, (other, line), start)
    other.leave()


def try_java(server, guest, victim, start):
    try_it, expect = server.try_it, server.expect
    other, number = victim
    expect("Java hears a fight", "doorman hears: a fight in hotel, permitted: false", start)
    health = lambda: float(server.ask("data get entity Other Health", "entity data:").split()[-1].rstrip("f"))
    before = health()
    try_it("Java permits it", "doorman fights true", "doorman fights: true")
    # Nobody is hurt twice within half a second.
    time.sleep(0.6)
    start = len(server.lines)
    guest.do(f"hit {number}")
    expect("the next one", "doorman hears: a fight in hotel, permitted: true", start)
    if not health() < before:
        server.failed.append("a fight permitted by Java")
        report("FAILED", f"{server.pair}: Java permits a fight, and nobody is hurt")
    try_it("Java forbids it", "doorman fights false", "doorman fights: false")

    start = len(server.lines)
    guest.go(57, 71, 1)
    expect("Java hears a step", r"doorman hears: into \[room-007\], out of \[room-006\], teleport to \[57, 71, 1\]", start)
    try_it("Java guards a room", "doorman guard room-006", "doorman guard: room-006")
    start = len(server.lines)
    server.say("tp Guest 49 71 1")
    expect("and keeps players out", f"doorman keeps {offline('Guest')} out of room-006", start)
    try_it("who stay where they are", "execute positioned 57 71 1 if entity @a[name=Guest,distance=..2]", "Test passed")
    server.expect_not("which is no step", r"hears: into \[\"?room-006", start)
    try_it("Java opens it", "doorman guard nothing", "doorman guard: nothing")

    change = "rent change room-000 priority=5"
    try_it("Java hears of a region", change, r"doorman hears: changed room-000 \{.*chest-access=allow")
    try_it("Java changes regions", "doorman make java", r"doorman make: \{changed=1", r"doorman hears: made java")
    for who, is_so in ("stranger", False), ("member", True), ("owner", True), (offline("Guest"), False), ("2,71,1", True):
        try_it(f"Java asks for {who}", f"doorman may 1,71,1 chest-access {who}", rf"doorman may: \{{allowed={str(is_so).lower()}")
    try_it("Java asks who builds", "doorman may 1,71,1 - member", r"doorman may: \{allowed=true")
    try_it("a mistake in Java", "doorman may 1,71,1 greeting", r"doorman may: .*the field flags\[0\]")
    try_it("a flag there is not", "doorman may 1,71,1 pvpp", r"doorman may: .*not-found")
    try_it("Java asks for many places", "doorman many 1000", r"doorman many: 1000 places, allowed at \d+")
    try_it("too many", "doorman many 1001", r"doorman many: .*limit")
    try_it("the cost in Java", "doorman cost 2000", "doorman cost: .* µs for one place")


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
    if server.has_java:
        try_it("Java listens on", "rg info gate -w world", "gate")
        server.expect_not("so steps are followed for Java", REST, start)
        turn("Doorman", False)
    server.expect("the last one goes", REST, start)
    start = len(server.lines)
    turn("Doorman" if server.has_java else "neighbour", True)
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
    doorman = java.plugin(ROOT / "examples/rent/java") if java.is_there() else None
    if not doorman:
        report("without JAVA_HOME there is no plugin in Java")
    failed = {pair: ["it did not come to its end"] for pair in pairs}

    def one(pair):
        try:
            server = Trial(pair, doorman)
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
