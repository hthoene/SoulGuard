//! The extra flags admins know from an add-on, see `docs/extra-flags.md`. The setting
//! `extra-flags.switched-off` takes them, and `/rg flag <region> <flag> clear` takes them away.

use super::list::{About, Default, flags};
use super::{Entries, Flag, FlagSet, Kind};

flags! {
    after super::players::END;
    /// Trading with villagers and wandering traders.
    VILLAGER_TRADE = About::allow("villager-trade");
    /// Opening ender chests.
    ENDERCHEST_ACCESS = About::allow("enderchest-access");
    /// Ice below boots with frost walker.
    FROSTWALKER = About::allow("frostwalker");
    /// Lighting nether portals.
    NETHER_PORTALS = About::allow("nether-portals");
    /// Whether the chunks of the region may be unloaded; deny keeps them loaded as long as the
    /// server runs.
    CHUNK_UNLOAD = About::allow("chunk-unload");
    /// Wear of tools, weapons and armour.
    ITEM_DURABILITY = About::allow("item-durability");
    /// Damage to players by lightning.
    LIGHTNING_DAMAGE = About::allow("lightning-damage");
    /// True: whoever dies here keeps their items. False: they drop, whatever the game rule says.
    KEEP_INVENTORY = About::new("keep-inventory", Kind::Switch, Default::Nothing);
    /// The same for experience.
    KEEP_EXP = About::new("keep-exp", Kind::Switch, Default::Nothing);
    /// Allow: no damage of any kind. Deny: takes `/god` away.
    GODMODE = About::new("godmode", Kind::State, Default::Nothing);
    /// Where whoever enters is teleported.
    TELEPORT_ON_ENTRY = About::new("teleport-on-entry", Kind::Place, Default::Nothing);
    /// Where whoever leaves is teleported.
    TELEPORT_ON_EXIT = About::new("teleport-on-exit", Kind::Place, Default::Nothing);
    /// Where whoever joins the server in here appears.
    JOIN_LOCATION = About::new("join-location", Kind::Place, Default::Nothing);
    /// Where whoever dies here comes back to life, unless `spawn` holds for them.
    RESPAWN_LOCATION = About::new("respawn-location", Kind::Place, Default::Nothing);
    /// Commands whoever enters runs, with their own permissions.
    COMMAND_ON_ENTRY = About::new("command-on-entry", LINES, Default::Nothing);
    /// Commands whoever leaves runs, with their own permissions.
    COMMAND_ON_EXIT = About::new("command-on-exit", LINES, Default::Nothing);
    /// Commands the console runs when somebody enters.
    CONSOLE_COMMAND_ON_ENTRY = About::new("console-command-on-entry", LINES, Default::Nothing);
    /// Commands the console runs when somebody leaves.
    CONSOLE_COMMAND_ON_EXIT = About::new("console-command-on-exit", LINES, Default::Nothing);
    /// Commands the console runs every so many seconds for whoever is inside.
    CONSOLE_COMMAND_REPEAT = About::new(
        "console-command-repeat", Kind::List(Entries::Repeats { most: 60 }), Default::Nothing,
    );
    /// The same, but the time starts afresh whenever somebody comes in.
    CONSOLE_COMMAND_TIMER = About::new(
        "console-command-timer", Kind::List(Entries::Repeats { most: 300 }), Default::Nothing,
    );
    /// The level of experience one needs to enter, or the number a placeholder has to have.
    ENTRY_MIN_LEVEL = About::new("entry-min-level", Kind::Level, Default::Nothing);
    /// The highest level of experience with which one may enter, or the highest number of a
    /// placeholder.
    ENTRY_MAX_LEVEL = About::new("entry-max-level", Kind::Level, Default::Nothing);
    /// The permission one needs to enter.
    ENTRY_PERMISSION = About::new("entry-permission", Kind::Permission, Default::Nothing);
    /// The permission that keeps one out, unless `entry-permission` is set as well.
    ENTRY_DENY_PERMISSION = About::new("entry-deny-permission", Kind::Permission, Default::Nothing);
    /// How many players may be inside before nobody else gets in; 0 for any number.
    PLAYER_COUNT_LIMIT = About::new("player-count-limit", Kind::Count, Default::Nothing);
    /// Sounds for whoever is inside.
    PLAY_SOUNDS = About::new("play-sounds", Kind::List(Entries::Sounds), Default::Nothing);
    /// Allow: whoever is inside can fly. Deny: they cannot, whoever lets them otherwise.
    FLY = About::new("fly", Kind::State, Default::Nothing);
    /// How fast one walks inside; the game's own speed is 0.2.
    WALK_SPEED = About::new("walk-speed", Kind::Decimal, Default::Nothing);
    /// How fast one flies inside; the game's own speed is 0.1.
    FLY_SPEED = About::new("fly-speed", Kind::Decimal, Default::Nothing);
    /// Deny: elytra do not work. Force: whoever is in the air glides, without elytra too.
    GLIDE = About::new("glide", Kind::Glide, Default::Nothing);
    /// Stands before the chat lines of whoever is inside, before their name.
    CHAT_PREFIX = About::new("chat-prefix", Kind::Text, Default::Nothing);
    /// Stands behind them.
    CHAT_SUFFIX = About::new("chat-suffix", Kind::Text, Default::Nothing);
    /// Status effects one has while inside.
    GIVE_EFFECTS = About::new("give-effects", Kind::List(Entries::Effects), Default::Nothing);
    /// Status effects that do not work inside.
    BLOCKED_EFFECTS = About::new(
        "blocked-effects", Kind::List(Entries::EffectNames), Default::Nothing,
    );
    /// Blocks players may place although `build` or `block-place` say no.
    ALLOW_BLOCK_PLACE = About::new("allow-block-place", BLOCKS, Default::Nothing);
    /// Blocks nobody may place, members included.
    DENY_BLOCK_PLACE = About::new("deny-block-place", BLOCKS, Default::Nothing);
    /// Blocks players may break although `build` or `block-break` say no.
    ALLOW_BLOCK_BREAK = About::new("allow-block-break", BLOCKS, Default::Nothing);
    /// Blocks nobody may break, members included.
    DENY_BLOCK_BREAK = About::new("deny-block-break", BLOCKS, Default::Nothing);
    /// Beings that do not appear.
    DENY_MOBSPAWN = About::new("deny-mobspawn", Kind::List(Entries::Mobs), Default::Nothing).nature();
    /// Items that cannot be dropped.
    DENY_ITEM_DROPS = About::new("deny-item-drops", ITEMS, Default::Nothing);
    /// Items that cannot be picked up.
    DENY_ITEM_PICKUP = About::new("deny-item-pickup", ITEMS, Default::Nothing);
    /// Items that do nothing: no use, no hit, no throw, no saving from death.
    DISABLE_COMPLETELY = About::new(
        "disable-completely", Kind::List(Entries::Disabled), Default::Nothing,
    );
    /// Items that cannot be thrown.
    DISABLE_THROW = About::new("disable-throw", Kind::List(Entries::Thrown), Default::Nothing);
    /// Workstations that do **not** open, in spite of its name.
    PERMIT_WORKBENCHES = About::new(
        "permit-workbenches", Kind::List(Entries::Benches), Default::Nothing,
    );
    /// Crafting in the inventory.
    INVENTORY_CRAFT = About::allow("inventory-craft");
    /// Deny: ender pearls thrown before entering vanish on entering.
    CHAMBERED_ENDERPEARL = About::allow("chambered-enderpearl");
    /// Deny: SoulEdit and other editing tools change nothing here, for members either.
    WORLDEDIT = About::allow("worldedit");
    /// True: nobody else sees whoever is inside, not even in the list of players.
    HIDE_PLAYERS = About::new("hide-players", Kind::Switch, Default::Nothing);
}

const LINES: Kind = Kind::List(Entries::Lines);
const BLOCKS: Kind = Kind::List(Entries::Blocks);
const ITEMS: Kind = Kind::List(Entries::Items);

/// Those whose lists name types of blocks, items or beings.
pub const OF_TYPES: FlagSet = FlagSet::of(&[
    super::DENY_SPAWN,
    ALLOW_BLOCK_PLACE,
    DENY_BLOCK_PLACE,
    ALLOW_BLOCK_BREAK,
    DENY_BLOCK_BREAK,
    DENY_MOBSPAWN,
    DENY_ITEM_DROPS,
    DENY_ITEM_PICKUP,
    DISABLE_COMPLETELY,
    DISABLE_THROW,
    PERMIT_WORKBENCHES,
]);

/// Those that run commands. Whoever sets them can make operators or the console do something, so
/// the permission for all flags of a region is not enough.
const RUN_COMMANDS: FlagSet = FlagSet::of(&[
    COMMAND_ON_ENTRY,
    COMMAND_ON_EXIT,
    CONSOLE_COMMAND_ON_ENTRY,
    CONSOLE_COMMAND_ON_EXIT,
    CONSOLE_COMMAND_REPEAT,
    CONSOLE_COMMAND_TIMER,
]);

/// Those this version does not have yet. Settings take them already. Whoever adds one above takes
/// it out here.
const LATER: &[&str] = &["disable-collision"];

/// Names a flag had before, the old one first. Files with them are written back with the new one.
const RENAMED: &[(&str, Flag)] = &[("permit-completely", DISABLE_COMPLETELY)];

impl Flag {
    /// The flag that had this name before.
    pub fn renamed(name: &str) -> Option<Self> {
        let mut renamed = RENAMED.iter();
        let found = renamed.find(|(old, _)| old.eq_ignore_ascii_case(name));
        found.map(|(_, flag)| *flag)
    }

    /// Whether it is one of the extra flags.
    pub const fn is_extra(self) -> bool {
        let number = self.number();
        super::players::END <= number && number < END
    }

    /// Whether it makes players or the console run commands.
    pub const fn runs_commands(self) -> bool {
        RUN_COMMANDS.has(self)
    }

    /// Whether it is or was the name of one of our flags, or will be.
    pub(super) fn is_ours(name: &str) -> bool {
        // Placeholders take both for the same.
        let name = name.replace('_', "-");
        let mut names = Self::ours().map(Self::name).chain(LATER.iter().copied());
        names.any(|ours| ours.eq_ignore_ascii_case(&name)) || Self::renamed(&name).is_some()
    }

    /// The names of all extra flags, also of those that come with later versions.
    pub fn extra_names() -> impl Iterator<Item = &'static str> {
        let present = Self::ours().filter(|flag| flag.is_extra());
        present.map(Self::name).chain(LATER.iter().copied())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn there_are_as_many_extra_flags_as_the_document_says() {
        let names: BTreeSet<_> = Flag::extra_names().collect();
        assert_eq!((names.len(), Flag::extra_names().count()), (49, 49));
        for name in LATER {
            assert_eq!(Flag::find(name), None);
        }
        assert!(GODMODE.is_extra() && !super::super::POTION_SPLASH.is_extra());
    }
}
