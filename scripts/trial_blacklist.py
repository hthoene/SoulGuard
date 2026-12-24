"""What blacklist.txt does. Part of `server.py test`, on a server of its own."""

import re
import time

from project import ID

CONFIG = """blacklist.repeat-after-ms = 500
blacklist.logging.file.enable = true
blacklist.logging.file.path = "logs/%u.log"
refusals.repeat-after-ms = 0
"""
LIST = """# Also with names of old.
[enchantment_table]
on-interact=deny,tell

[TNT, lava_bucket, lava]
on-place=deny,tell,log,notify
message=&cNo %s, %name%!
comment=Look there.

[diamond_pickaxe]
on-destroy-with=deny,tell

[#logs]
ignore-perms=my.staff
on-break=deny,tell,log

[ender_pearl]
on-use=deny,tell

[gold_ingot]
on-drop=deny,tell
on-acquire=deny,tell

[iron_helmet]
on-equip=deny,tell

[arrow]
on-dispense=deny,log

[bedrock]
on-place=log,kick
message=Not here.

[no_such_block]
on-use=deny
"""
WHITELIST = """[dirt]
on-use=allow
on-place=allow
[grass_block]
on-interact=allow
"""
X, Y, Z = 5, -60, 5
THERE = f"{X} {Y} {Z + 2}"


class Trial:
    def __init__(self, wasm, server, player, report):
        self.build, self.wasm = "WASM" if wasm else "native", wasm
        self.new_server, self.new_player, self.report = server, player, report
        self.failed = []

    def check(self, is_right, what):
        """Goes on after a mistake, so that all of them are seen."""
        self.report("ok " if is_right else "NOT", self.build, what)
        if not is_right:
            self.failed.append(what)

    def run(self):
        self.server = self.new_server(self.wasm, trial="-blacklist")
        plugins = self.server.folder / "plugins"
        self.config = next(plugins.rglob("config.toml"))
        self.server.stop()

        self.list = self.config.parent / "worlds/world/blacklist.txt"
        self.list.parent.mkdir(parents=True, exist_ok=True)
        self.list.write_text(LIST)
        self.config.write_text(CONFIG)
        if self.wasm:
            (plugins / "wasm/permissions.toml").write_text("")
        self.start()
        self.saw(r"worlds/world/blacklist\.txt:34: This server has no block, item or tag no_such_block")
        if self.wasm:
            self.saw(r"kick needs the grant players\.kick")
            self.server.stop()
            (plugins / "wasm/permissions.toml").write_text(f'[grants]\n{ID} = ["players.kick"]\n')
            self.start()
        self.server.ask("op Anna", "operator")
        self.anna, self.ben = self.new_player(self.server, "Anna"), self.new_player(self.server, "Ben")
        for player in (self.anna, self.ben):
            self.server.ask(f"gamemode survival {player.name}", "game mode")
            player.go(X + 0.5, Y, Z + 0.5)
            player.do("look 0 45")
        self.anna.go(X + 9.5, Y, Z + 0.5)
        self.blocks()
        self.items()
        self.reload()
        self.kick()
        self.server.stop()
        if self.failed:
            raise SystemExit(f"{len(self.failed)} of the blacklist: {self.failed}")

    def start(self):
        self.server = self.new_server(self.wasm, again=True, trial="-blacklist")
        self.server.ask("forceload add 0 0 15 15", "force loaded|No chunks")
        while "failed" in self.server.ask("execute if loaded 15 0 15", r"Test (passed|failed)"):
            time.sleep(0.1)

    def saw(self, pattern):
        self.report("ok ", self.build, self.server.wait_for(pattern, 10))

    def is_so(self, condition):
        return "passed" in self.server.ask(f"execute {condition}", r"Test (passed|failed)")

    def holds(self, item, slot="hotbar.0"):
        self.server.ask(f"item replace entity Ben {slot} with {item}", "Replaced")

    def put(self, block):
        self.server.ask(f"setblock {THERE} {block}", "Changed|Could not")

    def has(self, item, player="Ben"):
        return self.is_so(f"if items entity {player} container.* {item}")

    def refused(self, line, wanted):
        # The game congratulates on the first bucket of lava.
        told = [text for text in self.ben.told(line) if "advancement" not in text]
        self.check(told == [wanted], f"{line}: {told}")

    def blocks(self):
        server, ben = self.server, self.ben
        self.holds("tnt")
        start = len(self.anna.heard)
        self.refused("click main 0 -1 2", "No TNT, Ben!")
        self.check(self.is_so(f"if block {THERE} air"), "TNT is not placed")
        self.saw(r"Ben tried to place TNT in world at 5, -60, 7\. Look there\.")
        time.sleep(0.1)
        heard = [text for text in self.anna.heard[start:] if "tried to place" in text]
        self.check(heard == ["chat Ben tried to place TNT in world at 5, -60, 7. Look there."], f"staff: {heard}")
        self.holds("lava_bucket")
        self.refused("use main", "No Lava, Ben!")
        self.check(self.is_so(f"unless block {THERE} lava") and self.has("lava_bucket"), "nor is lava")
        self.holds("dirt")
        self.check(ben.told("click main 0 -1 2") == [] and self.is_so(f"if block {THERE} dirt"), "dirt is")

        self.put("oak_log")
        log = "Protected! You may not break this here: Oak Log."
        self.holds("netherite_axe[enchantments={efficiency:255}]")
        self.refused("break 0 0 2", log)
        self.check(self.is_so(f"if block {THERE} oak_log"), "a log cannot be broken")
        self.put("stone")
        self.holds("diamond_pickaxe[enchantments={efficiency:255}]")
        self.refused("break 0 0 2", "Protected! You may not break anything with this here: Diamond Pickaxe.")
        self.holds("netherite_pickaxe[enchantments={efficiency:255}]")
        ben.do("break 0 0 2")
        self.check(self.is_so(f"if block {THERE} air"), "stone can be broken with another tool")
        self.put("enchanting_table")
        start = len(ben.heard)
        self.refused("click main 0 0 2", "Protected! You may not use this here: Enchanting Table.")
        self.check("screen" not in ben.heard[start:], "an enchanting table stays closed")
        self.put("air")

        # An operator has every permission, so also that of the staff.
        server.ask("item replace entity Anna hotbar.0 with netherite_axe[enchantments={efficiency:255}]", "Replaced")
        server.ask(f"setblock {X + 9} {Y} {Z + 2} oak_log", "Changed|Could not")
        self.anna.do("break 0 0 2")
        self.check(self.is_so(f"if block {X + 9} {Y} {Z + 2} air"), "ignore-perms leaves Anna alone")

        server.say(f'setblock 12 -60 12 dispenser[facing=up]{{Items:[{{Slot:0b,id:"arrow",count:1}}]}}')
        server.say("setblock 13 -60 12 redstone_block")
        self.saw(r"A dispenser was kept from giving out Arrow in world at 12, -60, 12\.")
        self.check("arrow" in server.ask("data get block 12 -60 12 Items", "data:"), "the arrow is still there")

    def items(self):
        server, ben = self.server, self.ben
        self.holds("ender_pearl")
        self.refused("use main", "Protected! You may not use this here: Ender Pearl.")
        self.check(self.has("ender_pearl"), "a pearl is not thrown")
        # A door is opened, whatever is in the hand.
        self.put("lever[face=floor]")
        told = ben.told("click main 0 0 2")
        self.check(told == [] and self.is_so(f"if block {THERE} lever[powered=true]"), f"a lever is: {told}")

        self.holds("gold_ingot")
        self.refused("drop", "Protected! You may not drop this here: Gold Ingot.")
        self.check(self.has("gold_ingot"), "gold is not dropped")
        self.holds("air")
        start = len(ben.heard)
        server.say(f'summon item {X}.5 {Y} {Z}.5 {{Item:{{id:"gold_ingot",count:1}},PickupDelay:0s}}')
        # Not in the first seconds after the last refusal, and then once in a while.
        time.sleep(4)
        told = [text for text in ben.heard[start:] if "Gold Ingot" in text]
        is_right = told == ["chat Protected! You may not take this here: Gold Ingot."]
        self.check(is_right and not self.has("gold_ingot"), f"nor picked up, and Ben is told once: {told}")
        server.say("kill @e[type=item]")
        self.put('chest{Items:[{Slot:0b,id:"gold_ingot",count:1},{Slot:1b,id:"coal",count:1}]}')
        ben.do("click main 0 0 2")
        for slot in (0, 1):
            ben.do(f"take {slot}")
        self.check(self.has("coal") and not self.has("gold_ingot"), "nor taken out of a chest, but coal is")
        self.put("air")
        server.say("kill @e[type=item]")

        self.holds("iron_helmet")
        told = ben.told("use main")
        time.sleep(0.3)
        self.check(self.is_so("unless items entity Ben armor.head *"), f"a helmet is not worn: {told}")
        self.check(self.has("iron_helmet"), "and is back in the inventory")
        self.holds("diamond_helmet")
        ben.do("use main")
        time.sleep(0.3)
        self.check(self.is_so("if items entity Ben armor.head diamond_helmet"), "another one is")

    def reload(self):
        server = self.server
        self.list.write_text("[dirt]\non-braek=deny\n")
        server.ask("soulguard reload", r"The settings have errors, so the old ones stay in force")
        self.saw(r"worlds/world/blacklist\.txt:2: on-braek: There is no such event or option\.")
        self.holds("tnt")
        self.refused("click main 0 -1 2", "No TNT, Ben!")

        before = self.config.read_text()
        self.list.write_text(WHITELIST)
        self.config.write_text(before.replace("use-as-whitelist = false", "use-as-whitelist = true"))
        server.ask("soulguard reload", r"Settings and texts are up to date")
        self.refused("click main 0 -1 2", "Protected! You may not use this here: TNT.")
        self.holds("dirt")
        self.check(self.ben.told("click main 0 -1 2") == [], "dirt is in the whitelist")
        self.check(self.is_so(f"if block {THERE} dirt"), "and can be placed")
        self.put("air")
        self.config.write_text(before)
        self.list.unlink()
        start = len(server.lines)
        server.ask("soulguard reload", r"Settings and texts are up to date")
        rest = server.wait_for(r"handlers that rest: \[", 10, start)
        self.check("Blacklist(Break)" in rest and "Blacklist(Equip)" in rest, "without a list all handlers rest")

    def kick(self):
        self.list.write_text(LIST)
        self.server.ask("soulguard reload", r"Settings and texts are up to date")
        self.holds("bedrock")
        self.ben.send("click main 0 -1 2")
        why = self.ben.wait_for("kicked")
        self.check("Not here." in why, f"Ben is sent away: {why}")
        self.saw(r"Ben placed Bedrock in world at 5, -60, 7\.")
        lines = (self.config.parent / "logs/Ben.log").read_text().splitlines()
        is_dated = all(re.match(r"\[\d{4}-\d\d-\d\d \d\d:\d\d:\d\d\] Ben ", line) for line in lines)
        self.check(is_dated and "tried to place TNT" in lines[0], f"the log file has {len(lines)} lines: {lines[0]}")
