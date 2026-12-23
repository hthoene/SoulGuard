//! Commands and chat, by section 8.6 of the specification.

use crate::decide::{Acting, Here};
use crate::flag::{ALLOWED_CMDS, BLOCKED_CMDS, FlagSet};

/// The flags that stop commands.
pub static COMMANDS: FlagSet = FlagSet::of(&[BLOCKED_CMDS, ALLOWED_CMDS]);

/// Commands of our own that a list never stops for whoever has the permission for them:
/// otherwise admins could lock themselves out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Own {
    /// `/soulguard` with everything below it.
    Main,
    /// `/rg bypass`.
    Bypass,
}

/// Whether this command does not work here. `typed` is everything after the slash.
pub fn is_blocked(here: &Here<'_>, acting: &Acting<'_>, typed: &str) -> bool {
    let typed = Typed::new(typed);
    let lists = |flag| {
        let mut is_in = false;
        let is_set = here.list(flag, acting, |entry| is_in |= typed.starts_with(entry));
        (is_set, is_in)
    };
    lists(BLOCKED_CMDS).1 || lists(ALLOWED_CMDS) == (true, false)
}

/// Which of our own commands this is, if it is one that no list stops.
pub fn own(typed: &str) -> Option<Own> {
    let typed = Typed::new(typed);
    let is = |commands: &[&str]| commands.iter().any(|command| typed.starts_with(command));
    if is(&["/soulguard", "/worldguard", "/wg"]) {
        Some(Own::Main)
    } else if is(&[
        "/rg bypass",
        "/region bypass",
        "/rg toggle-bypass",
        "/region toggle-bypass",
    ]) {
        Some(Own::Bypass)
    } else {
        None
    }
}

/// A command as it was typed: in lower case and without the namespace in front.
struct Typed(String);

impl Typed {
    fn new(typed: &str) -> Self {
        let mut typed = typed.trim_start().to_lowercase();
        let end = typed.find(char::is_whitespace).unwrap_or(typed.len());
        if let Some(colon) = typed[..end].find(':') {
            typed.drain(..=colon);
        }
        Self(typed)
    }

    /// Whether it begins with the words of this entry, which has a slash.
    fn starts_with(&self, entry: &str) -> bool {
        let mut typed = self.0.split_whitespace();
        let entry = entry.strip_prefix('/').unwrap_or(entry);
        entry
            .split_whitespace()
            .all(|word| typed.next() == Some(word))
    }
}

#[cfg(test)]
mod tests {
    use soulkit::pos::BlockPos;

    use super::*;
    use crate::decide::Nobody;
    use crate::flag::Value;
    use crate::region::{Region, RegionId, Shape};
    use crate::view::{World, WorldKey};

    /// Flags, what is typed, whether it is stopped.
    type Row<'a> = (&'a [(&'a str, &'a str)], &'a str, bool);

    #[test]
    fn entries_match_whole_words_from_the_beginning() {
        let both = [("blocked-cmds", "tp,Region Flag,minecraft:msg")];
        let allowed = [("allowed-cmds", "/spawn,/tp"), ("blocked-cmds", "/tp")];
        let cases: &[Row<'_>] = &[
            (&both, "tp", true),
            (&both, "TP Kim", true),
            (&both, "minecraft:tp Kim", true),
            (&both, " tp Kim", true),
            (&both, "tpa Kim", false),
            (&both, "region flag spawn", true),
            (&both, "region  info", false),
            (&both, "region", false),
            (&both, "msg Kim", false),
            (&both, "minecraft:msg Kim", false),
            (&allowed, "spawn", false),
            (&allowed, "home", true),
            (&allowed, "tp", true),
            (&[], "tp", false),
        ];
        for (flags, typed, is_stopped) in cases {
            let key = WorldKey {
                index: 0,
                generation: 0,
            };
            let mut world = World::closed(key, "world");
            let mut region = Region::new(RegionId::global(), Shape::Nowhere);
            for (flag, value) in *flags {
                let flag = crate::flag::Flag::find(flag).unwrap();
                let value = Value::parse(flag.kind(), value, "world").unwrap();
                assert!(region.flags.set(flag, value));
            }
            world.regions.insert(region).unwrap();
            let here = Here::new(&world, BlockPos::new(0, 0, 0));
            let acting = Acting::player(1, &Nobody);
            assert_eq!(is_blocked(&here, &acting, typed), *is_stopped, "{typed}");
        }
    }

    #[test]
    fn admins_keep_their_way_out() {
        assert_eq!(own("wg reload"), Some(Own::Main));
        assert_eq!(own("soulguard:soulguard"), Some(Own::Main));
        assert_eq!(own("RG bypass on"), Some(Own::Bypass));
        assert_eq!(own("rg flag spawn pvp deny"), None);
        assert_eq!(own("wgx"), None);
    }
}
