//! The extra flags admins know from an add-on, see `docs/extra-flags.md`. The setting
//! `extra-flags.switched-off` takes them, and `/rg flag <region> <flag> clear` takes them away.

use super::list::{About, Default, flags};
use super::{Flag, Kind};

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
    /// Wear of tools, weapons and armour.
    ITEM_DURABILITY = About::allow("item-durability");
    /// Damage to players by lightning.
    LIGHTNING_DAMAGE = About::allow("lightning-damage");
    /// Allow: no damage of any kind. Deny: takes `/god` away.
    GODMODE = About::new("godmode", Kind::State, Default::Nothing);
}

/// Those this version does not have yet. Settings take them already. Whoever adds one above takes
/// it out here.
const LATER: &[&str] = &[
    "allow-block-break",
    "allow-block-place",
    "blocked-effects",
    "chambered-enderpearl",
    "chat-prefix",
    "chat-suffix",
    "chunk-unload",
    "command-on-entry",
    "command-on-exit",
    "console-command-on-entry",
    "console-command-on-exit",
    "console-command-repeat",
    "console-command-timer",
    "deny-block-break",
    "deny-block-place",
    "deny-item-drops",
    "deny-item-pickup",
    "deny-mobspawn",
    "disable-collision",
    "disable-completely",
    "disable-throw",
    "entry-deny-permission",
    "entry-max-level",
    "entry-min-level",
    "entry-permission",
    "fly",
    "fly-speed",
    "give-effects",
    "glide",
    "hide-players",
    "inventory-craft",
    "join-location",
    "keep-exp",
    "keep-inventory",
    "permit-workbenches",
    "play-sounds",
    "player-count-limit",
    "respawn-location",
    "teleport-on-entry",
    "teleport-on-exit",
    "walk-speed",
    "worldedit",
];

impl Flag {
    /// Whether it is one of the extra flags.
    pub const fn is_extra(self) -> bool {
        let number = self.number();
        super::players::END <= number && number < END
    }

    /// The names of all extra flags, also of those that come with later versions.
    pub fn extra_names() -> impl Iterator<Item = &'static str> {
        let present = Self::all().filter(|flag| flag.is_extra());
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
