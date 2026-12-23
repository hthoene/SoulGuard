"""Players, mobs, explosions and vehicles in and between regions, on a running server."""

import hashlib
import re
import time
import uuid

# Rows of ten blocks, from west to east. Anna is a member of the first one; nobody is one elsewhere.
HOME, ARENA, RING, SAFE, FREE = 200, 210, 220, 230, 245
FEET, Z = -60, 204
FLAGS = {
    "arena": (ARENA, "pvp: allow, mob-spawning: deny, creeper-explosion: deny, firework-damage: allow"),
    "ring": (RING, "pvp: deny, tnt: deny, enderman-grief: deny, lightning: deny, deny-spawn: [bat], ravager-grief: deny, "
             "mob-damage: deny, fall-damage: deny, build: allow"),
    "safe": (SAFE, "invincible: allow, build: allow"),
}


def offline(name):
    """The UUID a server without accounts gives to a player."""
    return uuid.UUID(bytes=hashlib.md5(f"OfflinePlayer:{name}".encode()).digest(), version=3)


def as_nbt(id):
    """A UUID as commands write it."""
    parts = [(id.int >> shift) & 0xFFFFFFFF for shift in (96, 64, 32, 0)]
    return "[I;" + ",".join(str(part - (part >> 31 << 32)) for part in parts) + "]"


def regions():
    box = "type: cuboid, min: {{x: {}, y: -64, z: 200}}, max: {{x: {}, y: 99, z: 209}}"
    text = f"regions:\n  home: {{{box.format(HOME, HOME + 9)}, members: {{unique-ids: [{offline('Anna')}]}}}}\n"
    for name, (x, flags) in FLAGS.items():
        text += f"  {name}: {{{box.format(x, x + 9)}, flags: {{{flags}}}}}\n"
    return text


class Fights:
    def __init__(self, server, anna, ben, check):
        self.server, self.anna, self.ben, self.check = server, anna, ben, check
        self.last = 0

    def is_so(self, condition):
        return "passed" in self.server.ask(f"execute {condition}", r"Test (passed|failed)")

    def becomes(self, condition, seconds=3):
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            if self.is_so(condition):
                return True
        return False

    def stays(self, condition, seconds=0.6):
        time.sleep(seconds)
        return self.is_so(condition)

    def happens(self, may, condition, what, seconds=3):
        """`condition` holds soon if it may happen, and not even later if it may not."""
        is_done = self.becomes(condition, seconds) if may else self.stays(condition)
        self.check(is_done == may, f"{what}: {'yes' if may else 'no'}")

    def summon(self, kind, x, y=FEET, z=Z, data=""):
        """A new being, whose UUID is the answer."""
        self.last += 1
        id = uuid.UUID(int=0x5E17 << 64 | self.last)
        data = f"{{UUID:{as_nbt(id)}{',' if data else ''}{data}}}"
        self.server.say(f"summon {kind} {x} {y} {z} {data}")
        return id

    def clear(self):
        self.server.say("kill @e[type=!player]")
        self.server.say("kill @e[type=item]")
        for start in (HOME, FREE - 5):
            self.server.say(f"fill {start - 10} -60 196 {start + 35} -52 214 air")
            self.server.say(f"fill {start - 10} -61 196 {start + 35} -61 214 grass_block")
            self.server.say(f"fill {start - 10} -63 196 {start + 35} -62 214 dirt")
        for player in (self.anna, self.ben):
            self.server.say(f"effect give {player.name} instant_health 1 10")
        self.is_so("if loaded 200 0 200")

    def sprint(self, ticks):
        start = len(self.server.lines)
        self.server.say(f"tick sprint {ticks}")
        self.server.wait_for("Sprint completed", 60, start)

    def hit(self, player, victim, times=1):
        """Players know beings only by the numbers the server has sent them."""
        end = time.monotonic() + 3
        while time.monotonic() < end:
            seen = [text.split() for text in player.heard if text.startswith("being ")]
            numbers = [number for _, number, id in seen if id == victim.hex]
            if numbers:
                return player.told("\n".join([f"hit {numbers[-1]}"] * times))
            time.sleep(0.02)
        self.check(False, f"{player.name} sees {victim}")

    def health(self, player):
        answer = self.server.ask(f"data get entity {player.name} Health", f"{player.name} has the following")
        return float(answer.rsplit(" ", 1)[1].rstrip("f"))

    def fight(self, by, x, victim, at, may, told=None):
        by.go(x, FEET, Z + 0.5)
        victim.go(at, FEET, Z + 0.5)
        self.server.say(f"effect give {victim.name} instant_health 1 10")
        # Nobody is hurt twice within half a second.
        time.sleep(0.6)
        before = self.health(victim)
        words = self.hit(by, offline(victim.name))
        is_hurt = self.health(victim) < before
        where = f"{by.name} at {x} hits {victim.name} at {at}"
        self.check(is_hurt == may, f"{where}: {'yes' if may else 'no'}")
        if told is not None:
            self.check(len(words) == told, f"and reads {words}")

    def players(self):
        anna, ben = self.anna, self.ben
        self.fight(ben, HOME + 2, anna, HOME + 4, False, 1)
        self.fight(anna, HOME + 4, ben, HOME + 2, True, 0)
        self.fight(ben, FREE, anna, FREE + 2, True)
        self.fight(ben, ARENA + 3, anna, ARENA + 5, True)
        self.fight(ben, RING + 3, anna, RING + 5, False)
        self.fight(ben, RING + 0.5, anna, ARENA + 9, False)
        self.fight(ben, ARENA + 9, anna, RING + 0.5, False)
        self.fight(anna, HOME + 9, ben, ARENA + 0.5, True)
        for x, may in ((SAFE + 3, False), (FREE, True)):
            ben.go(x, FEET, Z + 0.5)
            time.sleep(0.6)
            before = self.health(ben)
            self.server.say("damage Ben 3 minecraft:generic")
            time.sleep(0.2)
            self.check((self.health(ben) < before) == may, f"Ben can {'' if may else 'not '}be hurt at {x}")
        # A potion thrown at one's own feet reaches both.
        for x, may in ((HOME + 4, False), (ARENA + 4, True)):
            anna.go(x + 1, FEET, Z + 0.5)
            ben.go(x, FEET, Z + 0.5)
            ben.do("look 0 90")
            self.server.say("effect give Anna instant_health 1 10")
            potion = "splash_potion[potion_contents={potion:'minecraft:harming'}]"
            self.server.ask(f"item replace entity Ben hotbar.0 with {potion}", "Replaced")
            time.sleep(0.6)
            before = self.health(anna)
            ben.do("use main")
            time.sleep(0.6)
            self.check((self.health(anna) < before) == may, f"Ben's potion hurts Anna at {x}: {may}")
        self.server.ask("item replace entity Ben hotbar.0 with air", "Replaced")

    def harm(self):
        """What hurts players besides other players. The settings are those of `server.WORLD_SETTINGS`."""
        ben = self.ben

        def hurts(x, by, may, what):
            ben.go(x, FEET, Z + 0.5)
            self.server.say("effect give Ben instant_health 1 10")
            time.sleep(0.6)
            before = self.health(ben)
            self.server.say(f"damage Ben 3 minecraft:{by}")
            time.sleep(0.15)
            self.check((self.health(ben) < before) == may, f"{what} at {x}: {'yes' if may else 'no'}")

        for x, may in ((RING + 4, False), (FREE, True)):
            self.clear()
            zombie = self.summon("zombie", x + 3, data="NoAI:1b")
            hurts(x, f"mob_attack by {zombie}", may, "a zombie hurts Ben")
            hurts(x, "fall", may, "falling hurts Ben")
        hurts(FREE, "lava", False, "lava hurts Ben")
        self.clear()
        wolf = self.summon("wolf", FREE, data=f"NoAI:1b,Health:1f,Owner:{as_nbt(offline('Ben'))}")
        self.server.say(f"damage {wolf} 3 minecraft:fall")
        self.check(self.stays(f"if entity {wolf}", 0.2), "a tame wolf falls softly")

        def height():
            answer = self.server.ask("data get entity Ben Pos", "Ben has the following")
            return float(re.search(r"\[[^,]+, ([-\d.]+)", answer)[1])

        ben.go(FREE, FEET, Z + 0.5)
        self.server.say(f"fill {FREE - 1} {FEET} {Z - 1} {FREE + 1} {FEET + 4} {Z + 1} stone")
        time.sleep(1.5)
        self.check(height() == FEET + 5, "Ben comes out of the wall at its top")
        self.clear()
        ben.go(FREE, -140, Z + 0.5)
        time.sleep(1.5)
        self.check(height() == FEET, "Ben comes back out of the void")
        mob = self.summon("cow", FREE + 3)
        boat = self.summon("oak_boat", FREE + 3)
        self.server.say(f"ride {mob} mount {boat}")
        self.check(self.stays("unless entity @e[type=oak_boat,nbt={Passengers:[{}]}]", 1), "no cow gets into a boat")

    def wind(self):
        """A wind charge bursts outside, beside doors in Anna's region and in nobody's."""
        for x, name, may in ((199.5, "Ben", False), (199.5, "Anna", True), (FREE, "Ben", True)):
            self.clear()
            door = int(x + 0.5) if x < HOME else FREE + 1
            for half, y in (("lower", FEET), ("upper", FEET + 1)):
                self.server.say(f"setblock {door} {y} {Z} oak_door[half={half},facing=east]")
            shot = f"Motion:[0d,-1d,0d],Owner:{as_nbt(offline(name))}"
            self.summon("wind_charge", x, FEET + 1.5, Z + 0.5, shot)
            open = f"if block {door} {FEET} {Z} oak_door[open=true]"
            self.happens(may, open, f"wind of {name} at {x} opens a door at {door}")

    def hunt(self):
        """A creeper in Anna's region destroys nothing while it hunts a stranger."""
        for player, other, may in ((self.ben, self.anna, False), (self.anna, self.ben, True)):
            self.clear()
            self.server.say(f"gamemode creative {other.name}")
            self.server.say(f"gamemode survival {player.name}")
            self.server.say(f"effect give {player.name} resistance 20 4 true")
            other.go(FREE + 5, FEET, Z)
            player.go(HOME + 4.5, FEET, Z + 0.5)
            creeper = self.summon("creeper", HOME + 6.5, z=Z + 0.5)
            self.check(self.becomes(f"unless entity {creeper}", 15), f"a creeper has found {player.name}")
            ground = self.grounds(HOME, HOME + 9)
            self.check(self.stays(ground, 0.3) != may, f"it breaks blocks: {'yes' if may else 'no'}")

    def beings(self):
        """Ben hits what stands beside him, first in Anna's region, then outside."""
        # A boat breaks only at a strong hit.
        self.server.ask("item replace entity Ben hotbar.0 with netherite_sword", "Replaced")
        for x, is_free in ((HOME + 3, False), (FREE, True)):
            self.ben.go(x, FEET, Z + 0.5)
            for kind, data, always in (
                ("cow", "NoAI:1b,Health:0.1f", False),
                ("wolf", "NoAI:1b,Health:0.1f", False),
                ("zombie", "NoAI:1b,Health:0.1f", True),
                ("armor_stand", "", False),
                ("oak_boat", "", False),
                ("minecart", "", False),
                ("cushion", "", False),
                ("end_crystal", "", False),
            ):
                self.clear()
                id = self.summon(kind, x + 2, data=data)
                # An armour stand falls at the second hit in a row.
                may = is_free or always
                time.sleep(0.2)
                self.hit(self.ben, id, 2 if kind == "armor_stand" else 1)
                self.happens(may, f"unless entity {id}", f"Ben breaks or kills a {kind} at {x}")

    def shots(self):
        """An arrow of Ben's, or of nobody, flies at things in Anna's region."""
        x = HOME + 4
        by_ben = f"Owner:{as_nbt(offline('Ben'))},"
        by_anna = f"Owner:{as_nbt(offline('Anna'))},"
        self.anna.go(FREE, FEET, Z)
        self.ben.go(FREE, FEET, Z)
        for name, owner, start, may in (
            ("Ben", by_ben, 206, False),
            ("Anna", by_anna, 206, True),
            ("somebody outside", "", 212, False),
            ("somebody inside", "", 206, True),
        ):
            motion = "Motion:[0d,0.05d,-1.5d]"
            self.clear()
            self.server.say(f"setblock {x} {FEET} 203 decorated_pot")
            self.summon("arrow", x + 0.5, FEET + 0.3, start, f"{owner}{motion}")
            self.happens(may, f"unless block {x} {FEET} 203 decorated_pot", f"an arrow of {name} breaks a pot")
            self.clear()
            self.server.say(f"setblock {x} {FEET} 202 stone")
            frame = self.summon("item_frame", x, FEET, 203, "Facing:3b")
            self.summon("arrow", x + 0.5, FEET + 0.4, start, f"{owner}{motion}")
            self.happens(may, f"unless entity {frame}", f"an arrow of {name} breaks a frame")
            self.clear()
            self.server.say(f"setblock {x} {FEET} 203 tnt")
            self.summon("arrow", x + 0.5, FEET + 0.3, start, f"{owner}{motion},Fire:200s,HasVisualFire:1b")
            self.happens(may, f"unless block {x} {FEET} 203 tnt", f"a burning arrow of {name} lights TNT")
            if may:
                self.server.say("kill @e[type=tnt]")

    def grounds(self, x, to):
        """Whether the ground from x to `to` is as it was."""
        return f"if blocks {x} -61 200 {to} -61 209 {x} -61 300 all"

    def explosions(self):
        self.ben.go(FREE + 5, FEET, Z)
        self.anna.go(FREE + 5, FEET, Z)
        creeper = "ignited:1b,Fuse:1s"

        def bangs(kind, x, data, whole, broken, what):
            self.clear()
            self.summon(kind, x, data=data)
            for (start, to) in broken:
                self.check(self.becomes(f"unless blocks {start} -61 200 {to} -61 209 {start} -61 300 all"), f"{what}: a hole from {start} to {to}")
            for (start, to) in whole:
                self.check(self.stays(self.grounds(start, to)), f"{what}: no hole from {start} to {to}")

        home, west, arena, ring, free = (HOME, HOME + 9), (195, 199), (ARENA, ARENA + 9), (RING, RING + 9), (240, 249)
        bangs("creeper", 199.5, creeper, [home], [west], "a creeper outside at the edge of home")
        bangs("creeper", HOME + 5, creeper, [], [home], "a creeper at home")
        bangs("creeper", HOME + 9.5, creeper, [home, arena], [], "a creeper beside a region without them")
        bangs("creeper", FREE, creeper, [], [free], "a creeper far away")
        bangs("tnt", 199.5, "fuse:1s", [home], [west], "TNT outside at the edge of home")
        bangs("tnt", RING - 0.5, "fuse:1s", [ring], [arena], "TNT of the arena beside the ring")
        bangs("tnt", RING + 4, "fuse:1s", [ring], [], "TNT in a region without it")
        by = "fuse:1s,owner:"
        bangs("tnt", HOME + 5, by + as_nbt(offline("Ben")), [home], [], "TNT of Ben at home")
        bangs("tnt", 199.5, by + as_nbt(offline("Anna")), [], [home, west], "TNT of Anna at the edge of home")
        # Whoever stands in a region is hurt only by what may explode there.
        for owner, may in (("Ben", False), ("Anna", True)):
            self.clear()
            cow = self.summon("cow", HOME + 1, data="NoAI:1b,Health:0.1f")
            self.summon("tnt", 199, data=by + as_nbt(offline(owner)))
            self.happens(may, f"unless entity {cow}", f"TNT of {owner} outside kills a cow inside")

    def mobs(self):
        self.ben.go(FREE + 5, FEET, Z)
        self.anna.go(FREE + 5, FEET, Z)
        for kind, x, may in (("cow", ARENA, False), ("cow", RING, True), ("bat", RING, False), ("bat", HOME, True)):
            self.clear()
            id = self.summon(kind, x + 4, data="NoAI:1b")
            self.happens(may, f"if entity {id}", f"a {kind} appears at {x}")
        # Many at once, and quick ticks, since they do it only now and then; by day they leave.
        self.server.say("time set midnight")
        for x, may in ((RING, False), (FREE - 5, True)):
            self.clear()
            for number in range(24):
                data = "carried_block_state:{Name:'minecraft:diamond_block'},carriedBlockState:{Name:'minecraft:diamond_block'}"
                self.summon("enderman", x + 2 + number % 6, z=201 + number // 6, data=data)
            self.server.say(f"fill {x} -59 199 {x + 10} -59 199 stone")
            self.sprint(2400)
            self.server.say("kill @e[type=enderman]")
            self.server.say("kill @e[type=item]")
            # Where they may, it counts as well what they have carried away.
            far = 10 if may else 0
            corners = f"{x - far} -61 {200 - far} {x + 9 + far} -55 {209 + far}"
            count = f"fill {corners} emerald_block replace diamond_block"
            answer = self.server.ask(count, r"filled|No blocks")
            self.check(("Successfully" in answer) == may, f"endermen put blocks at {x}: {may}")
        self.server.say("time set noon")
        for x, may in ((RING, False), (FREE, True)):
            self.clear()
            self.server.say(f"fill {x + 1} {FEET} 202 {x + 7} {FEET + 3} 208 oak_leaves[persistent=true]")
            self.server.say(f"fill {x + 3} {FEET} 204 {x + 5} {FEET + 3} 206 air")
            # It sees the villager over the lowest leaves, but cannot climb them.
            self.server.say(f"fill {x + 1} {FEET + 1} 202 {x + 7} {FEET + 1} 208 air")
            self.summon("villager", x + 9, z=205.5, data="NoAI:1b")
            self.summon("ravager", x + 4.5, z=205.5)
            self.ben.go(x + 15, FEET, 205.5)
            self.sprint(600)
            answer = self.server.ask(f"fill {x + 1} {FEET} 202 {x + 7} {FEET + 3} 208 stone replace oak_leaves", "filled")
            left = int(re.search(r"(\d+) block", answer)[1])
            self.check((left < 3 * (49 - 9)) == may, f"a ravager breaks leaves at {x}: {may}, {left} are left")

    def lightning(self):
        """A villager who is struck becomes a witch, unless nothing may appear there."""
        for x, may in ((RING, False), (ARENA, False), (HOME, True)):
            self.clear()
            villager = self.summon("villager", FREE, data="NoAI:1b")
            self.server.say(f"tp {villager} {x + 4.5} {FEET} {Z + 0.5}")
            self.server.say(f"summon lightning_bolt {x + 4.5} {FEET} {Z + 0.5}")
            self.happens(may, "if entity @e[type=witch]", f"lightning makes a witch at {x}")
            self.server.say("kill @e[type=witch]")

    def spawners(self):
        """Spawners of both kinds, with somebody near. Golems appear nowhere by themselves here."""
        entity = "entity:{id:'minecraft:iron_golem'}"
        spawner = "spawner{SpawnData:{" + entity + "},Delay:1s,MinSpawnDelay:5,MaxSpawnDelay:9,RequiredPlayerRange:30}"
        config = "{spawn_potentials:[{weight:1,data:{" + entity + "}}],ticks_between_spawn:5,simultaneous_mobs:2f,total_mobs:4f}"
        trial = "trial_spawner{required_player_range:30,normal_config:" + config + "}"
        self.server.say("gamemode survival Ben")
        self.server.say("gamerule spawn_mobs true")
        self.server.say("time set noon")
        for name, block in (("spawner", spawner), ("trial spawner", trial)):
            for x, may in ((ARENA, False), (RING, True)):
                self.clear()
                self.ben.go(x + 4.5, FEET, 201.5)
                self.server.say(f"setblock {x + 4} {FEET} 205 {block}")
                self.sprint(300)
                self.happens(may, "if entity @e[type=iron_golem]", f"a {name} works at {x}")
        self.server.say("gamerule spawn_mobs false")

    def all(self):
        self.server.say("gamerule mob_griefing true")
        self.server.say("gamerule spawn_mobs false")
        self.server.say("difficulty normal")
        for start in (190, 235):
            self.server.ask(f"forceload add {start} 190 {start + 44} 219", "force loaded|No chunks")
            self.server.ask(f"forceload add {start} 300 {start + 44} 309", "force loaded|No chunks")
        self.becomes("if loaded 279 0 309", 20)
        self.clear()
        both = (self.anna, self.ben)
        for player in both:
            self.server.say(f"gamemode survival {player.name}")
        self.players()
        self.harm()
        self.hunt()
        # The rest is dangerous.
        for player in both:
            self.server.say(f"gamemode creative {player.name}")
        self.beings()
        self.shots()
        self.wind()
        self.explosions()
        self.mobs()
        self.lightning()
        self.spawners()
        self.clear()
