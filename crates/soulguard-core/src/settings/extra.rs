//! The extra flags as a whole, and what single ones of them do.

use soulkit::config::{List, Rule, Switch, Text, Value};
use soulkit::message::Message;
use soulkit::settings;

use crate::flag::{Flag, FlagSet};

settings! {
    /// Only here, not for single worlds. The flags many servers know from an add-on, such as
    /// villager-trade and godmode; docs/extra-flags.md describes them.
    pub struct ExtraFlags {
        /// These flags do nothing. They can still be set, and regions keep them. Any of the extra flags
        /// may stand here, also one that this version does not have yet.
        switched_off: SwitchedOff = SwitchedOff::default() => Names,
        /// Whether teleport-on-exit leaves whoever is teleported out of the region or comes back to
        /// life elsewhere where they are.
        teleport_on_exit_ignores_teleports: bool = true => Switch,
        /// Whether nobody and nothing goes through nether portals either where nether-portals is deny.
        /// Otherwise that only stops new ones.
        nether_portals_also_using: bool = false => Switch,
        /// Whether somebody who had god mode gets it back on leaving regions where godmode is deny.
        godmode_returns: bool = false => Switch,
    }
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
    use crate::flag::{FROSTWALKER, GODMODE};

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
        assert_eq!(*off.flags(), FlagSet::of(&[GODMODE, FROSTWALKER]));
        assert_eq!(read("'pvp'"), (SwitchedOff::default(), 1));
    }
}
