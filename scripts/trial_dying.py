"""Dying and chat, sections 2.4 and 2.5 of docs/extra-flags.md. Part of `server.py test`, on a server of its
own: what somebody keeps who dies, with the game rule on and off, also if they quit while they are
dead, and what stands around the lines in the chat.
"""

import json
import re
import time

from trial_extra import OPEN, SETTINGS, Y, Trial, box
from trial_neighbour import install

VALUES = (None, True, False)
WHERE = {(items, levels): 100 + 20 * at for at, (items, levels) in enumerate((i, l) for i in VALUES for l in VALUES)}
SHOP, OLD, NAMED, BEHIND = range(300, 380, 20)
END = BEHIND + 19
FLAGS = ("keep-inventory", "keep-exp")


def deaths():
    for at, ((items, levels), x) in enumerate(WHERE.items()):
        flags = "".join(f", {flag}: {str(value).lower()}" for flag, value in zip(FLAGS, (items, levels)) if value is not None)
        yield f"  death{at}: {{{box(x)}, flags: {{build: allow{flags}}}}}"


REGIONS = f"""regions:
{chr(10).join(deaths())}
  shop: {{{box(SHOP)}, flags: {{chat-prefix: '&c[Shop] ', chat-suffix: ' &7(open)'}}}}
  old: {{{box(OLD)}, flags: {{chat-prefix: '§6[Old§6] §r'}}}}
  named: {{{box(NAMED)}, flags: {{chat-prefix: '`g%name% 100% %neighbour_nine% '}}}}
  behind: {{{box(BEHIND)}, flags: {{chat-suffix: '!'}}}}
"""
# Ten levels let 70 points fall.
LEVEL, POINTS = 10, 70
SLOTS = {"hotbar.0": "stick 5", "container.20": "dirt 64", "armor.head": "iron_helmet", "weapon.offhand": "torch 3"}
OWN = {"stick": 5, "dirt": 64, "iron_helmet": 1, "torch": 3}
GONE = "stone[enchantments={'minecraft:vanishing_curse':1}]"


class Dying(Trial):
    def run(self):
        self.server = self.new_server(self.wasm, trial="-dying")
        self.config = next((self.server.folder / "plugins").rglob("config.toml"))
        self.server.stop()
        self.config.write_text(SETTINGS)
        install(self.server.folder / "plugins")
        world = self.config.parent / "worlds/world"
        world.mkdir(parents=True, exist_ok=True)
        (world / "regions.yml").write_text(REGIONS)
        self.begin()
        wrong = [line for line in self.server.lines if "regions.yml:" in line and "from now on" not in line]
        self.check(not wrong, f"all values are read: {wrong}")
        self.server.say(f"forceload add 0 0 {END} 19")
        while not self.is_so(f"if loaded {END} 0 19"):
            time.sleep(0.1)
        self.mode("survival")
        for rule in (False, True):
            self.server.ask(f"gamerule keep_inventory {str(rule).lower()}", "keep_inventory|Gamerule")
            for quits in (False, True):
                self.all_deaths(rule, quits)
        self.earlier_death()
        self.spectator()
        self.restart()
        self.chat()
        self.at_rest(world / "regions.yml", ("Dying", "ChatLine"))
        self.server.stop()
        if self.failed:
            raise SystemExit(f"{len(self.failed)} of dying and chat: {self.failed}")

    def begin(self):
        self.server = self.new_server(self.wasm, again=True, trial="-dying")
        self.ben = self.new_player(self.server, "Ben")

    def data(self, what):
        return self.server.ask(f"data get entity Ben {what}", "entity data: |Found no elements").partition("data: ")[2]

    def has(self):
        """What Ben has, worn things and the other hand included."""
        found = {}
        for item in (*OWN, "stone"):
            answer = self.server.ask(f"clear Ben {item} 0", r"Found \d+ matching|No items were found")
            if count := re.search(r"Found (\d+)", answer):
                found[item] = int(count[1])
        return found

    @staticmethod
    def summed(found):
        """Only of what Ben got: slimes drop things, too."""
        total = {}
        for item, count in found:
            if item in OWN or item == "stone":
                total[item] = total.get(item, 0) + int(count)
        return total

    def every(self, kind, path, pattern):
        """What the data of all beings of a kind say."""
        start = len(self.server.lines)
        self.server.say(f"execute as @e[type={kind}] run data get entity @s{path}")
        self.server.ask("tick query", "[Pp]ercentiles")
        return [found for line in self.server.lines[start:] if "entity data: " in line for found in re.findall(pattern, line)]

    def lying(self):
        items = self.every("item", " Item", r'count: (\d+), id: "minecraft:(\w+)"|id: "minecraft:(\w+)", count: (\d+)')
        orbs = 0
        for data in self.every("experience_orb", "", r"data: (.*)"):
            count = re.search(r"\bCount: (\d+)", data)
            orbs += int(re.search(r"\bValue: (\d+)", data)[1]) * (int(count[1]) if count else 1)
        return self.summed((item or other, count or more) for count, item, other, more in items), orbs

    def dies(self, x):
        self.server.say("kill @e[type=!player]")
        self.server.say("clear Ben")
        self.stand(x + 5.5)
        for slot, item in SLOTS.items():
            self.server.say(f"item replace entity Ben {slot} with {item}")
        self.server.say(f"item replace entity Ben container.30 with {GONE}")
        self.server.say("xp set Ben 0 points")
        self.server.ask(f"xp set Ben {LEVEL} levels", "experience levels")
        self.server.ask("kill Ben", "Killed")
        return self.lying()

    def again(self):
        """Ben quits and comes back."""
        since = len(self.server.lines)
        self.ben.leave()
        self.server.wait_for("Ben lost connection", 10, since)
        self.ben = self.new_player(self.server, "Ben")

    def respawns(self):
        dead = "if entity @a[name=Ben,nbt={Health:0f}]"
        if not self.is_so(dead):
            raise SystemExit("Ben is not dead")
        self.ben.do("respawn")
        while self.is_so(dead):
            time.sleep(0.05)
        self.ben.settle()
        return self.has(), int(self.data("XpLevel"))

    def all_deaths(self, rule, quits):
        """All combinations at once, so that a mistake shows which."""
        wrong = []
        for (items, levels), x in WHERE.items():
            lies, orbs = self.dies(x)
            if quits:
                self.again()
            has, level = self.respawns()
            wanted = self.wanted(rule if items is None else items, rule if levels is None else levels)
            if (done := (has, lies, level, orbs)) != wanted:
                wrong.append(f"{items}, {levels}: {done} instead of {wanted}")
        how = f"keep_inventory {rule}{', quitting while dead' if quits else ''}"
        self.check(not wrong, f"{len(WHERE)} combinations with {how}: {wrong}")

    @staticmethod
    def wanted(keeps, keeps_levels):
        # What vanishes is neither on the ground nor with the player.
        has, lies = ({**OWN, "stone": 1}, {}) if keeps else ({}, OWN)
        return has, lies, LEVEL if keeps_levels else 0, 0 if keeps_levels else POINTS

    def earlier_death(self):
        """What an earlier death chose does not count for the next one, also not for who comes back dead."""
        self.server.ask("gamerule keep_inventory false", "keep_inventory|Gamerule")
        self.dies(WHERE[True, True])
        self.respawns()
        lies, orbs = self.dies(WHERE[None, None])
        self.again()
        has, level = self.respawns()
        done = has, lies, level, orbs
        self.check(done == self.wanted(False, False), f"quitting while dead after a death with both flags: {done}")

    def spectator(self):
        self.server.ask("gamerule keep_inventory false", "keep_inventory|Gamerule")
        self.mode("spectator")
        lies, orbs = self.dies(WHERE[False, False])
        has, level = self.respawns()
        self.check((has, lies, level, orbs) == self.wanted(True, True), f"spectators keep everything: {has}, {lies}, {level}, {orbs}")
        self.mode("survival")

    def restart(self):
        for keeps, keeps_levels in ((True, False), (False, True)):
            lies, orbs = self.dies(WHERE[keeps, keeps_levels])
            self.ben.leave()
            self.server.stop()
            self.begin()
            has, level = self.respawns()
            done = has, lies, level, orbs
            self.check(done == self.wanted(keeps, keeps_levels), f"a restart while Ben is dead, {keeps}, {keeps_levels}: {done}")

    def says(self, x, text="hi %name% &cthere"):
        """The line readers get, `None` for the server's own, and the one in the log."""
        self.stand(x + 5.5)
        start, since = len(self.ben.heard), len(self.server.lines)
        self.ben.send(f"say {text}")
        self.ben.wait_for("heard", start)
        self.ben.settle()
        lines = [line[5:] for line in self.ben.heard[start:] if line.startswith("line ")]
        log = self.server.wait_for(r"\[Not Secure\]", 10, since).split("[Not Secure] ")[1]
        return json.loads(lines[0]) if lines else None, log

    @staticmethod
    def flat(part, color=None):
        """Every text of a component with its colour, in the order they are read."""
        if isinstance(part, str):
            return [(part, color)] if part else []
        if isinstance(part, list):
            return [one for each in part for one in Dying.flat(each, color)]
        color = {"reset": None}.get(part.get("color"), part.get("color", color))
        own = [("<", color), *Dying.flat(part["with"][0], color), ("> ", color), *Dying.flat(part["with"][1], color)] if "translate" in part else Dying.flat(part.get("text", ""), color)
        return own + Dying.flat(part.get("extra", []), color)

    def reads(self, x, wanted, log, what):
        line, logged = self.says(x)
        found = []
        for text, color in self.flat(line) if line else []:
            if found and found[-1][1] == color:
                found[-1] = (found[-1][0] + text, color)
            else:
                found.append((text, color))
        self.check((found, logged) == (wanted, log), f"{what}: {found}, {logged!r}")

    def chat(self):
        said = "hi %name% &cthere"
        line, log = self.says(OPEN)
        self.check((line, log) == (None, f"<Ben> {said}"), f"outside the line stays the server's: {line}, {log}")
        shop = [(f"[Shop] <Ben> {said} ", "red"), ("(open)", "gray")]
        self.reads(SHOP, shop, f"[Shop] <Ben> {said} (open)", "prefix and suffix")
        self.reads(OLD, [("[Old] ", "gold"), (f"<Ben> {said}", None)], f"[Old] <Ben> {said}", "codes as the add-on writes them")
        self.reads(NAMED, [(f"Ben 100% 9 <Ben> {said}", "green")], f"Ben 100% 9 <Ben> {said}", "names and those of other plugins")
        self.reads(BEHIND, [(f"<Ben> {said}!", None)], f"<Ben> {said}!", "a suffix alone")
        for command in ("team add trial", "team modify trial color blue", 'team modify trial prefix "* "', "team join trial Ben"):
            self.server.say(command)
        self.reads(SHOP, [("[Shop] <", "red"), ("* Ben", "blue"), (f"> {said} ", "red"), ("(open)", "gray")], f"[Shop] <* Ben> {said} (open)", "the name in the format of the team")
        self.server.say("team remove trial")
        end = [(" ", "red"), ("(open)", "gray")]
        for how, line in (("line", "a line of its own"), ("renderer", "rendered"), ("words", "<Ben> ***")):
            self.server.ask(f"neighbour speak {how}", f"neighbour: speaks {how}")
            self.reads(SHOP, [("[Shop] ", "red"), (line, None), *end], f"[Shop] {line} (open)", f"another plugin replaces the {how}")
            self.reads(BEHIND, [(f"{line}!", None)], f"{line}!", f"another plugin replaces the {how}, with a suffix alone")
        self.server.ask("neighbour speak around", "neighbour: speaks around")
        self.reads(SHOP, [("[Clan] ", None), (f"[Shop] <Ben> {said}", "red"), (" *", None), *end], f"[Clan] [Shop] <Ben> {said} * (open)", "another plugin adds something, too")
        self.server.ask("neighbour speak", "neighbour: ")
        self.reads(SHOP, shop, f"[Shop] <Ben> {said} (open)", "and stops doing so")
        self.config.write_text(SETTINGS + "extra-flags.chat-texts-around-lines = false\n")
        self.server.ask("soulguard reload", "Settings and texts are up to date")
        done = self.says(SHOP)
        self.check(done == (None, f"<Ben> {said}"), f"a setting keeps them off the line: {done}")
        placeholder = self.server.ask("neighbour read Ben %soulguard_flag_chat-prefix%", "neighbour: ")
        self.check("[Shop]" in placeholder, f"for a plugin with placeholders: {placeholder}")
        self.config.write_text(SETTINGS)
        self.server.ask("soulguard reload", "Settings and texts are up to date")
        self.reads(SHOP, shop, f"[Shop] <Ben> {said} (open)", "and with it again")
        self.server.ask("rg flag -w world shop send-chat deny", "is now")
        self.stand(SHOP + 5.5)
        start = len(self.ben.heard)
        self.ben.do("say no")
        heard = [text for text in self.ben.heard[start:] if text.startswith("heard")]
        self.check(not heard, f"send-chat deny still counts: {heard}")
