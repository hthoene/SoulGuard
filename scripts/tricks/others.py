"""Commands, names, broken files and other plugins."""

import json
import time
import uuid

from tricks.frame import case

REFUSED = "SoulGuard » You are not allowed to use this command here."


@case(40)
def blocked_commands(t):
    """A command counts as run if nobody has refused it."""

    def tries(what, line, inside=False):
        def act(stage):
            stage.stand(t.ben, 3.5, 0.5)
            return REFUSED not in t.ben.told(line)

        t.both(what, None, act=act, inside=inside)

    t.flag(blocked_cmds="/list")
    for line in ("/list", "/minecraft:list", "/ list", "/  list", "/LIST", "/list uuids"):
        tries(f"blocked-cmds /list: {line!r}", line)
    tries("blocked-cmds /list: '/me'", "/me waves", True)
    t.flag(blocked_cmds=None, allowed_cmds="/me")
    tries("allowed-cmds /me: '/list'", "/list")
    tries("allowed-cmds /me: '/me'", "/me waves", True)
    t.flag(allowed_cmds=None)


def adding(t, inside):
    """Ben owns as many regions as they can claim. Anna gives them one more."""
    server = t.server
    for number in range(7):
        server.ask(f"rg define -w world -b {number * 3},0,0,{number * 3 + 1},1,1 own{number} Ben", "is a region now")
    server.ask("rg define -w world -b 40,0,0,41,1,1 club Anna", "club is a region now")
    for what in ("addowner", "info"):
        t.neighbour(f"grant Anna soulguard.region.{what}.own.club")
        t.neighbour(f"grant Anna soulguard.region.{what}.club")
    told = t.anna.told("/rg addowner club Ben")
    time.sleep(0.5)
    is_owner = "Ben" in server.ask("rg info -w world club", "Owners:")
    t.note("Ben gets a region too many", is_owner, None, inside, is_owner == inside, str(told))
    for number in range(7):
        server.ask(f"rg remove -w world own{number}", "is removed")
    server.ask("rg remove -w world club", "is removed")


@case(41)
def owners(t):
    adding(t, True)


@case(41, "strict")
def limited_owners(t):
    adding(t, False)


@case(43, "closed")
def broken_file(t):
    """The server has started with a broken file of regions."""

    def breaks():
        found = []
        for stage in t.stages:
            stage.clear()
            stage.run("setblock ~2 ~ ~ glass")
            stage.stand(t.ben, 0.5, 0.5)
            t.ben.do("break 2 0 0")
            found.append(stage.is_so("unless block ~2 ~ ~ glass"))
        return found

    closed = breaks()
    file = next((t.server.folder / "plugins").rglob("worlds/world/regions.yml"))
    file.write_text("regions: {}\n")
    t.server.ask("rg load -w world", r"world is loaded\. Regions: 0\.")
    whole = breaks()
    is_right = closed == [False, False] and whole == [True, True]
    t.note("breaking a block after a start with a broken file", any(closed), all(whole), False, is_right)


@case(44)
def explosions_of_plugins(t):
    glass = ["fill ~-1 ~ ~-1 ~2 ~ ~-1 glass"]

    def explode(x):
        def act(stage):
            t.neighbour(f"explode {stage.x + x} {stage.y} {stage.z}")

        return act

    t.both("a plugin's explosion outside", ["unless block ~ ~ ~-1 glass"], glass, explode(-1))
    t.both("a plugin's explosion inside", ["unless block ~1 ~ ~-1 glass"], glass, explode(1))


@case(51)
def former_names(t):
    """Somebody else was called Ben when they became a member."""
    server, stage = t.server, t.home
    old = uuid.UUID(int=0xB0B << 64 | 4 << 76 | 1 << 63 | 7)
    names = server.folder / "usercache.json"
    known = json.loads(names.read_text()) if names.exists() else []
    known = [{"name": "Ben", "uuid": str(old), "expiresOn": "2099-01-01 00:00:00 +0000"}] + known
    names.write_text(json.dumps(known))
    server.ask(f"rg addmember -w world home {old}", "added to home")

    def breaks(stage):
        stage.run("setblock ~2 ~ ~ glass")
        stage.stand(t.ben, -1.5, 0.5)
        t.ben.do("break 4 0 0")
        return stage.is_so("unless block ~2 ~ ~ glass")

    t.both("Ben is not the member who had the name", None, act=breaks)
    server.ask(f"rg removemember -w world home {old}", "removed from home")
    server.ask("rg addmember -w world home Ben", "added to home")
    stage.clear()
    is_member = breaks(stage)
    server.ask("rg removemember -w world home Ben", "removed from home")
    t.note("but Ben is one as Ben", is_member, None, True, is_member)


@case(52)
def broken_by_plugins(t):
    """`//set` across a border is tried by trial_neighbour.py, with SOULEDIT."""

    def as_ben(stage):
        stage.stand(t.ben, -1.5, 0.5)
        t.neighbour(f"break Ben {stage.x + 2} {stage.y} {stage.z}")

    t.both("a plugin breaks a block as Ben", ["unless block ~2 ~ ~ glass"], ["setblock ~2 ~ ~ glass"], as_ben)
