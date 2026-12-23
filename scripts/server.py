#!/usr/bin/env python3
"""A real Soulshale server with this plugin, in a new world below target/server.

usage: server.py run [--wasm]                     starts it with its console; `stop` ends it
       server.py test                             tries both builds: commands and settings
       server.py measure [--wasm] <command>...    tick time and peak memory after each command

Builds the packages first; SKIP_BUILD=1 uses those in dist/. By starting the server you accept
Minecraft's EULA (https://aka.ms/MinecraftEULA). `measure` needs Linux.
"""

import hashlib
import os
import pathlib
import platform
import re
import shutil
import socket
import subprocess
import sys
import threading
import time
import urllib.request

from project import ID, ROOT, TARGET, VERSION

RELEASE = "0.1.0-beta.37"
GAME = "26.4.1"
BUILDS = {
    ("Linux", "x86_64"): ("linux-x86_64-gnu", "1c89b55b904649b6e1d160b6be7161126d87b208adec51a63cdd19e04cc08d07"),
    ("Linux", "aarch64"): ("linux-aarch64-gnu", "93605025e48b80b645493877165017e8bda3067b419289570ae265ff8ca82e9e"),
    ("Darwin", "arm64"): ("macos-aarch64", "f8fe2aa81c0c3d17a5dfa1fe5e606b31776c77caf7825bc8b212df9f2880ee41"),
    ("Darwin", "x86_64"): ("macos-x86_64", "9d3f91f9381fcc69be8f90be861d65f921322d9ba568ed1acb31fffeb10c02ac"),
}
SETTINGS = """online-mode=false
level-type=minecraft\\:flat
level-seed=1
gamemode=creative
allow-flight=true
spawn-protection=0
spawn-monsters=false
max-tick-time=-1
pause-when-empty-seconds=-1
"""
CACHE = pathlib.Path(os.environ.get("XDG_CACHE_HOME") or pathlib.Path.home() / ".cache") / "soulshale-plugin-tools"
START_SECONDS = 120
STOP_SECONDS = 60


def server_program():
    """The pinned release, downloaded once and checked."""
    key = (platform.system(), platform.machine())
    if key not in BUILDS:
        sys.exit(f"no server build for {key}")
    build, sha256 = BUILDS[key]
    name = f"soulshale-{RELEASE}-mc{GAME}-{build}"
    program = CACHE / name
    if not program.exists():
        CACHE.mkdir(parents=True, exist_ok=True)
        url = f"https://github.com/hthoene/soulshale/releases/download/v{RELEASE}%2Bmc{GAME}/{name}"
        print(f"downloading {url}", flush=True)
        with urllib.request.urlopen(url) as answer:
            content = answer.read()
        if hashlib.sha256(content).hexdigest() != sha256:
            sys.exit(f"{name}: the download has another SHA-256 than expected")
        part = program.with_suffix(f".{os.getpid()}")
        part.write_bytes(content)
        part.chmod(0o755)
        part.replace(program)
    return program


class Server:
    """A running server; its console output is kept in console.log and in `lines`."""

    def __init__(self, wasm, console=False, again=False):
        """With `again` everything stays as the server before it left it."""
        kind = "wasm" if wasm else "native"
        self.folder = TARGET / "server" / kind
        if again:
            self.start(console)
            return
        # Minecraft's data stays unpacked for the next start, everything else is new.
        for entry in self.folder.glob("*"):
            if entry.name != "cache":
                shutil.rmtree(entry) if entry.is_dir() else entry.unlink()
        plugins = self.folder / "plugins" / "wasm" if wasm else self.folder / "plugins"
        plugins.mkdir(parents=True)
        shutil.copy(ROOT / "dist" / f"{ID}.{'wasm' if wasm else 'soul'}", plugins)
        with socket.socket() as free:
            free.bind(("127.0.0.1", 0))
            port = 25565 if console else free.getsockname()[1]
        (self.folder / "eula.txt").write_text("eula=true\n")
        (self.folder / "server.properties").write_text(f"server-port={port}\n{SETTINGS}")
        self.start(console)

    def start(self, console):
        self.lines = []
        self.news = threading.Condition()
        self.process = subprocess.Popen(
            [server_program()],
            cwd=self.folder,
            stdin=None if console else subprocess.PIPE,
            stdout=None if console else subprocess.PIPE,
            stderr=None if console else subprocess.STDOUT,
            text=True,
            errors="replace",
        )
        if not console:
            threading.Thread(target=self.read, daemon=True).start()
            self.wait_for(r"Done \(", START_SECONDS)

    def read(self):
        with open(self.folder / "console.log", "w") as log:
            for line in self.process.stdout:
                line = re.sub(r"\x1b\[[0-9;]*m", "", line.rstrip())
                print(line, file=log, flush=True)
                with self.news:
                    self.lines.append(line)
                    self.news.notify_all()

    def wait_for(self, pattern, seconds, start=0):
        """The first line from `start` on that matches."""

        def find():
            return next((l for l in self.lines[start:] if re.search(pattern, l)), None)

        with self.news:
            if self.news.wait_for(find, seconds):
                return find()
        self.process.kill()
        tail = "\n".join(self.lines[-30:])
        sys.exit(f"no line like {pattern!r} within {seconds} s:\n{tail}")

    def ask(self, command, pattern, seconds=10):
        start = len(self.lines)
        self.process.stdin.write(command + "\n")
        self.process.stdin.flush()
        return self.wait_for(pattern, seconds, start)

    def stop(self):
        self.process.stdin.write("stop\n")
        self.process.stdin.flush()
        try:
            code = self.process.wait(STOP_SECONDS)
        except subprocess.TimeoutExpired:
            self.process.kill()
            sys.exit(f"the server did not stop within {STOP_SECONDS} s")
        if code:
            sys.exit(f"the server ended with {code}, see {self.folder / 'console.log'}")

    def memory_mb(self, field):
        status = pathlib.Path(f"/proc/{self.process.pid}/status").read_text()
        return int(re.search(rf"{field}:\s+(\d+)", status)[1]) // 1024

    def reset_peak(self):
        pathlib.Path(f"/proc/{self.process.pid}/clear_refs").write_text("5")


def report(*words):
    # In one piece, since both builds are tried at the same time.
    sys.stdout.write(" ".join(str(word) for word in words) + "\n")
    sys.stdout.flush()


def test():
    # Side by side: most of the time is the start of the servers.
    failed = []

    def one(wasm):
        try:
            test_build(wasm)
        except SystemExit as end:
            failed.append(end)
            report("FAILED", "WASM:" if wasm else "native:", end)

    threads = [threading.Thread(target=one, args=(wasm,)) for wasm in (False, True)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    if failed:
        sys.exit(1)


BROKEN = """regions:
  gate: {type: cuboid, min: {x: 0, y: 0, z: 0}
"""


def regions(count):
    """Regions as somebody writes them by hand, the first ones with what SoulGuard does not know."""
    first = """regions:
  town: {type: cuboid, min: {x: 0, y: 0, z: 0}, max: {x: 99, y: 99, z: 99}, flags: {fly: allow}}
"""
    plot = "  p{0}: {{type: cuboid, min: {{x: {0}, y: 0, z: 0}}, max: {{x: {0}, y: 9, z: 9}}, parent: town}}\n"
    return first + "".join(plot.format(number) for number in range(1, count))


def test_build(wasm):
    build = "WASM" if wasm else "native"
    server = Server(wasm)

    def ask(command, pattern):
        report("ok ", build, server.ask(command, pattern))

    def saw(pattern):
        report("ok ", build, server.wait_for(pattern, 10))

    def check(is_right, what):
        if not is_right:
            sys.exit(f"{build}: not so: {what}")
        report("ok ", build, what)

    version = rf"SoulGuard {re.escape(VERSION)} \({build}\) on Soulshale {re.escape(RELEASE)} for Minecraft {GAME}"
    ask("soulguard version", version)
    ask("wg version", version)
    config = next((server.folder / "plugins").rglob("config.toml"))
    settings = config.read_text()
    if "\nfamiliar-names = true\n" not in settings:
        sys.exit(f"config.toml lacks its defaults:\n{settings}")
    server.stop()
    worlds = config.parent / "worlds"
    check(not worlds.exists(), "without regions there are no files")

    # Written by hand before the start: one world is right, one is broken.
    town, nether = worlds / "world/regions.yml", worlds / "world_nether/regions.yml"
    for file, text in ((town, regions(3)), (nether, BROKEN)):
        file.parent.mkdir(parents=True)
        file.write_text(text)
    (town.parent / "config.toml").write_text("commands.familiar-names = false\n")
    server = Server(wasm, again=True)
    saw(r"world is loaded\. Regions: 3\.")
    saw(r"worlds/world/regions\.yml:2: fly: Unknown flag")
    saw(r"worlds/world/config\.toml:1: commands\.familiar-names: ")
    saw(r"worlds/world_nether/regions\.yml:\d+: Cannot be read")
    saw(r"worlds/world_nether/regions\.yml: Until this is repaired")

    ask("rg save -w world", r"world is saved\. Regions: 3\.")
    text = town.read_text()
    check("fly: allow" in text and text.startswith("# The regions"), "the file is written in full")
    backups = list((town.parent / "backups").iterdir())
    check([backup.read_text() for backup in backups] == [regions(3)], "the file from before is a backup")
    edited = text.replace("    p2:", "    p3: {type: global}\n    p2:")
    town.write_text(edited)
    ask("rg save -w world", r"world: the file was changed by somebody else")
    check(town.read_text() == edited, "the edit by hand is still there")
    check((town.parent / "regions.conflict.yml").read_text() == text, "the regions are beside it")
    ask("rg load -w world", r"world is loaded\. Regions: 4\.")

    ask("rg save", r"world_nether is closed")
    ask("rg load -w world_nether", r"world_nether stays closed")
    check(nether.read_text() == BROKEN, "the broken file is as it was")
    nether.write_text(regions(1))
    ask("rg load -w world_nether", r"world_nether is loaded\. Regions: 1\.")

    # Killed while it writes a large file.
    town.write_text(regions(20_000))
    ask("rg load -w world", r"world is loaded\. Regions: 20000\.")
    part = town.with_name("regions.yml.part")
    server.process.stdin.write("rg save -w world\n")
    server.process.stdin.flush()
    end = time.monotonic() + 10
    while not part.exists() and time.monotonic() < end:
        pass
    server.process.kill()
    server.process.wait()
    report("ok ", build, "killed", "with a part of the new file" if part.exists() else "after writing")
    server = Server(wasm, again=True)
    saw(r"world is loaded\. Regions: 20000\.")
    try_regions(ask, check, nether)
    server.stop()
    server = Server(wasm, again=True)
    try_restart(ask)
    server.stop()
    report("ok ", build, "stopped")


def try_regions(ask, check, file):
    """The commands for regions, in a world with one region: town."""
    there = "-w world_nether"
    ask(f"rg define {there} -b 9,9,9,0,0,0 market", r"market is a region now: 10 × 10 × 10 blocks")
    ask(f"rg define {there} market", r"There is a region market already")
    ask(f"rg define {there} -g shape", r"shape is a template now")
    ask(f"rg redefine {there} -b 0,0,0,4,4,4 market", r"market has another place now: 5 × 5 × 5 blocks")
    # The server is in offline mode, so there is a UUID for every name.
    ask(f"rg addowner {there} market Anna", r"Owners added to market: Anna")
    ask(f"rg addmember {there} market -n Ben", r"Members added to market: Ben")
    ask(f"rg addmember {there} market g:builders", r"Members added to market: g:builders")
    ask(f"rg removemember {there} market g:builders", r"Members removed from market: g:builders")
    ask(f"rg flag {there} market pvp deny", r"pvp of market is now: deny")
    ask(f"rg flag {there} market -g nonmembers use deny", r"use of market is now: deny, for non_?members")
    ask(f"rg flag {there} market greeting Hello, %name%!", r"greeting of market is now: Hello, %name%!")
    ask(f"rg flag {there} market pvp perhaps", r"This is no value for pvp")
    ask(f"rg setpriority {there} market 7", r"market has the priority 7 now")
    ask(f"rg setparent {there} market town", r"town is the parent of market now")
    ask(f"rg setparent {there} town market", r"market cannot be the parent here")
    ask(f"rg list {there}", r"Regions of world_nether")
    ask(f"rg flags {there} market", r"Flags of market")
    ask(f"rg remove {there} town", r"town has children")
    ask(f"rg remove {there} shape", r"shape is removed")
    # Saved by itself, a moment after the last change.
    end = time.monotonic() + 15
    while "priority: 7" not in file.read_text() and time.monotonic() < end:
        time.sleep(0.1)
    text = file.read_text()
    check("priority: 7" in text and "shape" not in text, "changes are saved by themselves")


def try_restart(ask):
    """What try_regions made is still there."""
    info = "rg info -w world_nether market"
    ask(info, r"Place: 5 × 5 × 5 blocks.*, from 0, ?0, ?0 to 4, ?4, ?4")
    # In offline mode the server knows no name of a player it has never seen.
    ask(info, r"Owners: ea283120-d753-3479-9032-9e51bbc1b8c0")
    ask(info, r"Members: ben")
    ask(info, r"Flags: .*greeting: Hello, %name%!")
    ask(info, r"Parents: .*town")


def measure(wasm, commands):
    server = Server(wasm)
    for command in commands:
        server.reset_peak()
        before = server.memory_mb("VmRSS")
        start = len(server.lines)
        server.process.stdin.write(command + "\n")
        server.process.stdin.flush()
        # `tick query` covers the last 100 ticks, so they shall all be ticks after the command.
        time.sleep(5.5)
        for line in server.lines[start:]:
            print("   ", line)
        ticks = server.ask("tick query", r"[Pp]ercentiles")
        print(f"{command}: {ticks.split(': ', 1)[1]}")
        print(f"{command}: peak memory {server.memory_mb('VmHWM')} MiB, {before} MiB before", flush=True)
    server.stop()


def main():
    match sys.argv[1:]:
        case ["run" | "test" | "measure" as mode, *rest]:
            wasm = "--wasm" in rest
            commands = [a for a in rest if a != "--wasm"]
        case _:
            sys.exit(__doc__)
    if not os.environ.get("SKIP_BUILD"):
        only = [] if mode == "test" else ["--wasm" if wasm else "--native"]
        subprocess.run([ROOT / "scripts/package.sh", *only], check=True)
    if mode == "run":
        Server(wasm, console=True).process.wait()
    elif mode == "test":
        test()
    else:
        measure(wasm, commands)


if __name__ == "__main__":
    main()
