//! The extra flags as a whole, and what single ones of them do.

use soulkit::config::{Choice, List, Rule, Switch, Text, Value, Whole};
use soulkit::message::Message;
use soulkit::settings;

use crate::flag::{Flag, FlagSet};
use crate::kept;

settings! {
    /// Only here, not for single worlds. The flags many servers know from an add-on, such as
    /// villager-trade and godmode; docs/extra-flags.md describes them.
    pub struct ExtraFlags {
        /// These flags do nothing. They can still be set, and regions keep them. Any of the extra flags
        /// may stand here.
        switched_off: SwitchedOff = SwitchedOff::default() => Names; mark(careful),
        /// Whether teleport-on-exit leaves whoever is teleported out of the region or comes back to
        /// life elsewhere where they are.
        teleport_on_exit_ignores_teleports: bool = true => Switch; mark(normal),
        /// What counts for a block that both allow-block-place and deny-block-place name, or both
        /// allow-block-break and deny-block-break: "allow-first" permits it, "deny-first" refuses it.
        check_order: Order = Order::AllowFirst => Choice(&[
            ("allow-first", Order::AllowFirst),
            ("deny-first", Order::DenyFirst),
        ]); mark(normal),
        /// Whether allow-block-place helps only owners and members of the region.
        allow_block_place_needs_membership: bool = false => Switch; mark(normal),
        /// Whether allow-block-break helps only owners and members of the region.
        allow_block_break_needs_membership: bool = false => Switch; mark(normal),
        /// Which name these four flags look for where a block stands in water or takes it in from a
        /// bucket: "host" (the block), "liquid" (water) or "both" (one of them is enough).
        waterlogged_check: Soaked = Soaked::Both => Choice(&[
            ("host", Soaked::Host),
            ("liquid", Soaked::Liquid),
            ("both", Soaked::Both),
        ]); mark(normal),
        /// Whether the workstations permit-workbenches forbids cannot be placed there either.
        permit_workbenches_also_placing: bool = false => Switch; mark(normal),
        /// Whether ALL in permit-workbenches means ender chests as well.
        permit_all_includes_enderchest: bool = false => Switch; mark(normal),
        /// Whether nobody and nothing goes through nether portals either where nether-portals is deny.
        /// Otherwise that only stops new ones.
        nether_portals_also_using: bool = false => Switch; mark(normal),
        /// How many chunks of a world regions with chunk-unload deny keep loaded at most. A region that
        /// would go beyond that is not kept at all; those with the highest priority come first. 0: no
        /// limit but the memory of the server, up to 1000000.
        max_kept_chunks: u32 = 1024 => Whole(0, kept::MOST); mark(careful) unit "chunks",
        /// Whether chat-prefix and chat-suffix stand around the chat lines by themselves. Set it to false
        /// if your chat plugin puts them into its line with the placeholders
        /// %soulguard_flag_chat-prefix% and %soulguard_flag_chat-suffix%; they would be there twice.
        chat_texts_around_lines: bool = true => Switch; mark(normal),
        /// Whether somebody who had god mode gets it back on leaving regions where godmode is deny.
        godmode_returns: bool = false => Switch; mark(careful),
    }
}

/// Which of two lists that name the same block counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// The one that permits.
    AllowFirst,
    /// The one that refuses.
    DenyFirst,
}

/// What a list has to name of a block with water in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Soaked {
    /// The block.
    Host,
    /// Water.
    Liquid,
    /// One of them.
    Both,
}

/// Extra flags that do nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SwitchedOff {
    names: Vec<&'static str>,
    /// Those of them that this version has.
    flags: FlagSet,
}

impl SwitchedOff {
    /// These, in this order.
    pub fn new(names: impl IntoIterator<Item = &'static str>) -> Self {
        let names: Vec<_> = names.into_iter().collect();
        let flags = names.iter().filter_map(|name| Flag::find(name)).collect();
        Self { names, flags }
    }

    /// Their names.
    pub fn names(&self) -> &[&'static str] {
        &self.names
    }

    /// The ones this version has.
    #[inline]
    pub const fn flags(&self) -> &FlagSet {
        &self.flags
    }
}

impl Default for SwitchedOff {
    fn default() -> Self {
        Self::new([
            "hide-players",
            "console-command-repeat",
            "console-command-timer",
        ])
    }
}

/// A list of extra flags.
#[derive(Clone, Copy, Debug)]
pub(super) struct Names;

impl Rule for Names {
    type Value = SwitchedOff;

    fn read(&self, value: &Value<'_>) -> Result<SwitchedOff, Message> {
        let names = List(Text, 256).read(value)?;
        let known = |name: &String| {
            let found = Flag::extra_names().find(|known| known.eq_ignore_ascii_case(name));
            found.ok_or_else(|| Message::new("region.flag.not-extra").arg(name.as_str()))
        };
        let names: Result<Vec<_>, _> = names.iter().map(known).collect();
        names.map(SwitchedOff::new)
    }

    fn write(&self, value: &SwitchedOff) -> String {
        let names = value.names.iter().map(|&name| name.to_owned()).collect();
        List(Text, 256).write(&names)
    }
}

#[cfg(test)]
mod tests {
    use soulkit::config::Section as _;

    use super::*;
    use crate::flag::{FLY, FROSTWALKER, GODMODE};

    #[test]
    fn only_extra_flags_can_be_switched_off() {
        let read = |list: &str| {
            let text = format!("switched-off = [{list}]");
            let (extra, problems) = ExtraFlags::parse("", &text);
            (extra.switched_off, problems.len())
        };
        let (off, problems) = read("'GodMode', 'fly', 'frostwalker'");
        assert_eq!(
            (off.names(), problems),
            (&["godmode", "fly", "frostwalker"][..], 0)
        );
        assert_eq!(*off.flags(), FlagSet::of(&[GODMODE, FLY, FROSTWALKER]));
        assert_eq!(read("'pvp'"), (SwitchedOff::default(), 1));
    }
}
