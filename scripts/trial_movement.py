"""What regions do to players who come, stay and go. Part of `server.py test`."""

import re
import time

# In the same world as the other trials, on the ground at y -61. Everybody stands in the middle of z.
Y, Z = -60, 303.5
BOX = "type: cuboid, min: {{x: {}, y: -64, z: 300}}, max: {{x: {}, y: 99, z: 309}}"
REGIONS = f"""regions:
  shut: {{{BOX.format(240, 249)}, members: {{players: [anna]}}, flags: {{entry: deny, ride: allow, sleep: allow, use: allow}}}}
  cell: {{{BOX.format(260, 269)}, flags: {{exit: deny, exit-deny-message: 'You stay, %name%!'}}}}
  hall: {{{BOX.format(280, 289)}}}
  arena: {{{BOX.format(300, 309)}}}
  quiet: {{{BOX.format(320, 329)}}}
"""
FLAGS = (
    ("hall", "greeting", "&aHello, %name%!"),
    ("hall", "farewell", "Bye!"),
    ("hall", "greeting-title", "Hall\\nof %name%"),
    ("hall", "notify-enter", "true"),
    ("arena", "game-mode", "adventure"),
    ("arena", "time-lock", "18000"),
    ("arena", "weather-lock", "rain"),
    ("arena", "greeting", "Fight!"),
    ("arena", "-g all spawn", "305,-60,303"),
    ("quiet", "enderpearl", "deny"),
    ("quiet", "chorus-fruit-teleport", "deny"),
    ("quiet", "send-chat", "deny"),
    ("quiet", "receive-chat", "deny"),
    ("quiet", "blocked-cmds", "/list,/me"),
)
CREATIVE, ADVENTURE = "event 3 1", "event 3 2"


class Trial:
    def __init__(self, server, worlds, check, join):
        self.server, self.check, self.join = server, check, join
        self.file = worlds / "world/regions.yml"

    def load(self):
        """All regions with their flags."""
        self.file.write_text(REGIONS)
        self.server.ask("rg load -f -w world", r"world is loaded\. Regions: 5\.")
        for region, flag, value in FLAGS:
            self.server.ask(f"rg flag -w world {region} {flag} {value}", "is now")
        self.server.ask("rg save -w world", "world is saved")

    def x(self, player):
        answer = self.server.ask(f"data get entity {player.name} Pos", "entity data:|No entity")
        return float(re.search(r"\[(-?[\d.]+)d", answer)[1])

    def summon(self, player, what):
        """Its number, as the player sees it come."""
        # Slimes come into view at any time, so it is known by its UUID.
        command = f"summon {what}"
        self.server.ask(command, "Summoned")
        return player.sees(f"positioned {' '.join(what.split()[1:4])}", [command])

    def mode(self, player):
        answer = self.server.ask(f"data get entity {player.name} playerGameType", "entity data:|No entity")
        return int(answer.split()[-1])

    def walks(self, player, x, dx):
        """From x on to where dx leads, and answers what the player heard on the way."""
        player.go(x, Y, Z)
        time.sleep(0.3)
        start = len(player.heard)
        steps = round(abs(dx) / 0.25)
        player.do(f"walk {0.25 if dx > 0 else -0.25} 0 {steps}")
        player.wait_for("walked", start)
        player.settle()
        return player.heard[start:]


def said(heard):
    return [text[5:] for text in heard if text.startswith("chat ") and "chat.type.admin" not in text]


def test_movement(server, worlds, check, join):
    """On foot, by teleport and in vehicles. At its end the server is killed and starts again."""
    trial = Trial(server, worlds, check, join)
    server.ask("forceload add 230 300 339 309", "force loaded")
    while "failed" in server.ask("execute if loaded 339 0 309", r"Test (passed|failed)"):
        time.sleep(0.1)
    # Slimes would come.
    server.ask("gamerule spawn_monsters false", "spawn_monsters|[Gg]amerule")
    start = len(server.lines)
    trial.load()
    server.wait_for(r"handlers that wake: \[.*Moved", 10, start)
    anna, ben = join(server, "Anna"), join(server, "Ben")
    on_foot(trial, anna, ben)
    by_teleport(trial, ben)
    by_vehicle(trial, ben)
    greetings(trial, anna, ben)
    effects(trial, ben)
    chat(trial, anna, ben)
    respawn(trial, ben)
    leaving(trial, anna, ben)


def on_foot(trial, anna, ben):
    check = trial.check
    no = "SoulGuard » You may not enter this place."
    heard = trial.walks(ben, 238.5, 3)
    x = trial.x(ben)
    check(x < 240 and no in said(heard), f"Ben walks up to the border: {x}, {said(heard)}")
    trial.walks(anna, 238.5, 3)
    check(trial.x(anna) > 241, "Anna walks in")
    ben.go(265.5, Y, Z)
    heard = trial.walks(ben, 268.5, 3)
    x = trial.x(ben)
    check(x < 270 and "You stay, Ben!" in "".join(said(heard)), f"Ben stays in the cell: {x}, {said(heard)}")


def by_teleport(trial, ben):
    check, server = trial.check, trial.server
    ben.go(262.5, Y, Z)
    server.say("tp Ben 230.5 -60 303.5")
    time.sleep(0.4)
    check(trial.x(ben) < 240, "a teleport leads out of the cell, as by default")
    server.say("tp Ben 245.5 -60 303.5")
    time.sleep(0.4)
    check(trial.x(ben) < 240, "but not into what is shut")
    check("SoulGuard » You may not enter this place." in said(ben.heard[-20:]), "and Ben is told")


    ben.go(325.5, Y, Z)
    server.ask("item replace entity Ben hotbar.0 with ender_pearl", "Replaced")
    ben.do("look 90 30")
    start = len(ben.heard)
    ben.do("use main")
    time.sleep(1.5)
    told, x = said(ben.heard[start:]), trial.x(ben)
    check(told == ["SoulGuard » Ender pearls do not work here."] and x == 325.5, f"a pearl leads nowhere: {x}, {told}")


def by_vehicle(trial, ben):
    check, server = trial.check, trial.server
    near = "execute if entity @e[type=oak_boat,x={},dx={},y=-62,dy=5,z=300,dz=9]"
    ben.go(236.5, Y, Z)
    boat = trial.summon(ben, "oak_boat 238.5 -60 303.5")
    ben.do(f"touch main {boat}")
    # Without a vehicle the server would answer nothing.
    server.say("execute as Ben on vehicle run tag @s add ridden")
    check("passed" in server.ask("execute if entity @e[type=oak_boat,tag=ridden]", r"Test (passed|failed)"), "Ben is in a boat")
    start = len(ben.heard)
    for step in range(12):
        ben.do(f"drive {238.5 + step * 0.25} -60 303.5")
    is_out = "passed" in server.ask(near.format(230, 9.99), r"Test (passed|failed)")
    x = trial.x(ben)
    check(is_out and x < 240, f"the boat stays outside, and so does Ben: {x}, {said(ben.heard[start:])}")
    server.say("kill @e[type=oak_boat]")

    # A boat inside takes nobody in.
    ben.go(238.5, Y, Z)
    boat = trial.summon(ben, "oak_boat 240.9 -60 303.5")
    told = ben.told(f"touch main {boat}")
    x = trial.x(ben)
    check(x < 240 and told, f"nor may Ben get into a boat inside: {x}, {told}")
    server.say("kill @e[type=oak_boat]")

    # Getting off leads ahead, over the border.
    ben.go(237.5, Y, Z)
    boat = trial.summon(ben, "oak_boat 238.9 -60 303.5")
    ben.do(f"touch main {boat}")
    ben.do("look -90 0")
    told = ben.told("sneak on")
    ben.do("sneak off")
    x = trial.x(ben)
    is_up = "passed" in server.ask(f"execute if entity @a[name=Ben,x=238.9,y={Y},z={Z},distance=..0.1]", r"Test (passed|failed)")
    check(is_up and told, f"getting off leads not over the border but onto the ground: {x}, {told}")
    server.say("kill @e[type=oak_boat]")

    ben.go(238.5, Y, Z)
    cushion = trial.summon(ben, "cushion 240.9 -60 303.5")
    told = ben.told(f"touch main {cushion}")
    x = trial.x(ben)
    check(x < 240 and told, f"nor may Ben sit on a cushion inside: {x}, {told}")
    server.say("kill @e[type=cushion]")

    ben.go(238.5, Y, Z)
    horse = trial.summon(ben, "horse 241.2 -60 303.5 {Tame:1b,NoAI:1b}")
    told = ben.told(f"touch main {horse}")
    x = trial.x(ben)
    check(x < 240 and told, f"nor onto a horse: {x}, {told}")
    server.say("kill @e[type=horse]")

    # A bed that is inside neither.
    server.say("time set 18000")
    server.say("setblock 239 -60 303 red_bed[part=foot,facing=east]")
    server.say("setblock 240 -60 303 red_bed[part=head,facing=east]")
    ben.go(238.5, Y, Z)
    told = ben.told("click main 1 0 0")
    x = trial.x(ben)
    check(x < 240 and told, f"nor sleep in a bed that lies inside: {x}, {told}")
    server.say("setblock 239 -60 303 air")
    server.say("setblock 240 -60 303 air")
    server.say("time set day")


def greetings(trial, anna, ben):
    check, server = trial.check, trial.server
    heard = trial.walks(ben, 278.5, 3)
    titles = [text for text in heard if "title " in text]
    check(said(heard) == ["Hello, Ben!"], f"Ben is greeted once: {said(heard)}")
    check(titles == ["subtitle of Ben", "title Hall"], f"with a title: {titles}")
    heard = trial.walks(ben, 284.5, 3)
    check(said(heard) == [], "nothing more inside")
    heard = trial.walks(ben, 288.5, 3)
    check(said(heard) == ["Bye!"], f"and a farewell: {said(heard)}")
    server.ask("op Anna", "operator")
    start = len(anna.heard)
    ben.go(284.5, Y, Z)
    time.sleep(0.3)
    notes = [text for text in said(anna.heard[start:]) if "Ben" in text]
    check(any("Ben has entered hall." in text for text in notes), f"the staff learns of it: {notes}")
    server.ask("deop Anna", "operator")


def effects(trial, ben):
    check, server = trial.check, trial.server
    ben.go(298.5, Y, Z)
    check(trial.mode(ben) == 1, "Ben is in creative mode")
    heard = trial.walks(ben, 298.5, 3)
    check(ADVENTURE in heard and trial.mode(ben) == 2, "the arena makes it adventure")
    times = [text for text in heard if text.startswith("time ")]
    check(any(int(text.split()[1]) % 24000 == 18000 for text in times), f"at night: {times}")
    check(any(text.startswith("event 7 ") or text.startswith("event 1 ") for text in heard), "in the rain")
    heard = trial.walks(ben, 308.5, 3)
    check(CREATIVE in heard and trial.mode(ben) == 1, "outside everything is as before")
    check(any(text.startswith("time ") for text in heard), "also the time")
    ben.go(305.5, Y, Z)
    time.sleep(0.3)
    server.ask("gamemode survival Ben", "game mode|Game Mode")
    time.sleep(0.3)
    inside = trial.mode(ben)
    ben.go(312.5, Y, Z)
    time.sleep(0.3)
    outside = trial.mode(ben)
    check((inside, outside) == (0, 1), f"a command changes the mode only as long as Ben is there: {inside}, {outside}")
    server.ask("gamemode survival Ben", "game mode|Game Mode")

    server.ask("rg flag -w world arena heal-delay 1", "is now")
    server.ask("rg flag -w world arena heal-amount 2", "is now")
    server.ask("rg flag -w world arena feed-delay 1", "is now")
    server.ask("rg flag -w world arena feed-amount -3", "is now")
    server.say("damage Ben 12")
    time.sleep(0.3)
    start = len(ben.heard)
    ben.go(305.5, Y, Z)
    time.sleep(3.3)
    healths = [text.split()[1:] for text in ben.heard[start:] if text.startswith("health ")]
    check(healths and float(healths[-1][0]) >= 12, f"the arena heals: {healths}")
    check(healths and int(healths[-1][1]) <= 14, "and makes hungry")
    for flag in ("heal-delay", "heal-amount", "feed-delay", "feed-amount"):
        server.ask(f"rg flag -w world arena {flag}", "arena")


def chat(trial, anna, ben):
    check = trial.check
    anna.go(315.5, Y, Z)
    ben.go(325.5, Y, Z)
    time.sleep(0.3)
    start = len(anna.heard)
    told = ben.told("say Hello")
    heard = [text for text in anna.heard[start:] if text.startswith("heard")]
    check(not heard and told == ["SoulGuard » You are not allowed to send messages here."], f"Ben is silent: {told}")
    start = len(ben.heard)
    heard = anna.do("say Hi Ben")
    check("heard Hi Ben" in heard, f"Anna speaks: {heard}")
    check(not [text for text in ben.heard[start:] if "Hi Ben" in text], "and Ben does not hear it")
    told = ben.told("/list")
    check(told == ["SoulGuard » You are not allowed to use this command here."], f"no /list: {told}")
    told = ben.told("/minecraft:list")
    check(len(told) == 1, f"/minecraft:list: {told}")
    ben.go(315.5, Y, Z)
    time.sleep(0.3)
    start = len(anna.heard)
    ben.do("say Out again")
    check("heard Out again" in anna.heard[start:], "outside Ben speaks again")
    told = ben.told("/list")
    check(len(told) == 1 and "SoulGuard »" not in told[0], f"and lists: {told}")


def respawn(trial, ben):
    check, server = trial.check, trial.server
    ben.go(302.5, Y, Z)
    time.sleep(0.3)
    server.say("kill Ben")
    time.sleep(0.3)
    start = len(ben.heard)
    ben.do("respawn")
    time.sleep(0.5)
    x = trial.x(ben)
    check(abs(x - 305) < 1, f"Ben comes back to life where the arena says: {x}")
    check(trial.mode(ben) == 2, f"in its game mode: {trial.mode(ben)}")
    check(not said(ben.heard[start:]), "without a greeting, having been there")


def leaving(trial, anna, ben):
    """The game mode comes back after logging out, and after the server is killed."""
    check, server = trial.check, trial.server
    server.ask("gamemode survival Ben", "game mode|Game Mode")
    ben.go(298.5, Y, Z)
    server.ask("gamemode creative Ben", "game mode|Game Mode")
    ben.go(305.5, Y, Z)
    time.sleep(0.3)
    check(trial.mode(ben) == 2, "Ben is in the arena again")
    ben.leave()
    server.wait_for("Ben lost connection", 10)
    server.ask("rg flag -w world arena game-mode", "arena")
    ben = trial.join(server, "Ben")
    time.sleep(0.3)
    check(trial.mode(ben) == 1, f"after logging out the game mode is back: {trial.mode(ben)}")
    start = len(ben.heard)
    server.ask("rg flag -w world arena game-mode adventure", "is now")
    time.sleep(0.5)
    check(ADVENTURE in ben.heard[start:], "a new flag reaches who stands there")

    server.ask("save-all flush", "Saved the game")
    server.ask("rg save -w world", "world is saved")
    players = trial.file.parent.parent.parent / "players"
    check(len(list(players.iterdir())) == 1, "a note says what Ben had")
    server.process.kill()
    server.process.wait()
    for player in (anna, ben):
        player.process.kill()
    server = trial.server = type(server)(server.wasm, again=True, trial=server.trial)
    ben = trial.join(server, "Ben")
    time.sleep(0.5)
    check(trial.mode(ben) == 2, "after a crash Ben is where they were")
    ben.go(312.5, Y, Z)
    time.sleep(0.3)
    check(trial.mode(ben) == 1, f"and gets the game mode back outside: {trial.mode(ben)}")
    ben.leave()
    server.stop()
