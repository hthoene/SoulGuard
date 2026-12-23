//! `/rg migrateuuid`: names in regions become UUIDs.

use std::collections::BTreeMap;
use std::sync::Arc;

use soulguard_core::region::{People, Person, Region};
use soulguard_core::set::RegionSet;
use soulguard_core::view::World;
use soulkit::arguments;
use soulkit::message::Message;

use super::REGION;
use crate::seen::{NoPlayer, Seen, refused};
use crate::{later, Command, SoulGuard, look};

/// Names in one answer; more are only counted.
const SHOWN: usize = 20;

arguments! {
    struct Input for SoulGuard {}
}

pub const COMMAND: Command = Command::new(
    &["migrateuuid"],
    "soulguard.region.migrateuuid",
    |given, call| {
        Input::read(given)?;
        let work = Message::new("admin.running.uuids");
        Ok(later(call.own(), work, |caller| {
            Ok(migrate_uuids(caller.own()).lines.into())
        }))
    },
)
.within(&REGION)
.text("region.migrateuuid")
.takes(Input::PARAMS);

/// How it went.
#[derive(Debug)]
pub struct Migrated {
    /// What there is to say.
    pub lines: Vec<Message>,
    /// Whether nothing is left that could work another time.
    pub is_complete: bool,
}

type Found = BTreeMap<Arc<str>, Result<u128, NoPlayer>>;

/// Replaces the names of owners and members in all worlds by UUIDs. Asks Mojang and touches
/// files, so only for work off the tick.
pub fn migrate_uuids(seen: &Seen) -> Migrated {
    let mut lines = Vec::new();
    let mut is_complete = true;
    let mut found = Found::new();
    let mut is_any = false;
    for world in seen.view.worlds() {
        if !world.is_open {
            lines.push(look::warning(
                Message::new("region.closed").arg(&*world.name),
            ));
            is_complete = false;
            continue;
        }
        let regions = world.regions.iter();
        let mut names = regions
            .flat_map(|(_, region)| names(region))
            .cloned()
            .peekable();
        if names.peek().is_none() {
            continue;
        }
        is_any = true;
        for name in names {
            found
                .entry(name)
                .or_insert_with_key(|name| seen.server.find_player(name));
        }
        match replace_in(seen, world, &found) {
            Ok(count) => lines.push(
                Message::new("region.migrateuuid.done")
                    .arg(look::said(&*world.name))
                    .arg(count),
            ),
            Err(why) => {
                lines.push(look::warning(why));
                is_complete = false;
            }
        }
    }
    let missing = |why| {
        let missing = found.iter().filter(move |(_, found)| **found == Err(why));
        missing.map(|(name, _)| &**name).collect::<Vec<_>>()
    };
    let unknown = missing(NoPlayer::Unknown);
    if !unknown.is_empty() {
        let key = if keeps_names(seen) {
            "region.migrateuuid.kept"
        } else {
            "region.migrateuuid.removed"
        };
        lines.push(look::warning(told(key, &unknown)));
    }
    let unanswered = missing(NoPlayer::NoAnswer);
    if !unanswered.is_empty() {
        lines.push(look::warning(told("region.migrateuuid.no-answer", &unanswered)));
        is_complete = false;
    }
    if !is_any {
        lines.push(Message::new("region.migrateuuid.none"));
    }
    Migrated { lines, is_complete }
}

/// How many names, and the first of them.
fn told(key: &'static str, names: &[&str]) -> Message {
    let mut shown: Vec<_> = names.iter().take(SHOWN).map(|&name| look::said(name)).collect();
    if names.len() > SHOWN {
        shown.push(Message::text("…"));
    }
    Message::new(key)
        .arg(names.len())
        .arg(look::list(shown, "region.nobody"))
}

/// The setting is the same for all worlds.
fn keeps_names(seen: &Seen) -> bool {
    let mut worlds = seen.view.worlds();
    worlds.all(|world| {
        let settings = &world.settings.regions.uuid_migration;
        settings.keep_names_that_lack_uuids
    })
}

fn names(region: &Region) -> impl Iterator<Item = &Arc<str>> {
    region.owners.names().iter().chain(region.members.names())
}

/// Answers how many entries have become UUIDs.
fn replace_in(seen: &Seen, world: &World, found: &Found) -> Result<usize, Message> {
    let keeps = keeps_names(seen);
    // What happens to a name: replaced, removed or kept.
    let next = |name: &str| match found.get(name) {
        Some(Ok(player)) => Some(Some(*player)),
        Some(Err(NoPlayer::Unknown)) if !keeps => Some(None),
        _ => None,
    };
    let changes = |region: &Region| names(region).any(|name| next(name).is_some());
    if !world.regions.iter().any(|(_, region)| changes(region)) {
        return Ok(0);
    }
    seen.server.back_up(world.key)?;
    seen.change(world.key, |regions: &mut RegionSet| {
        let old = regions.iter().filter(|(_, region)| changes(region));
        let old: Vec<_> = old.map(|(number, _)| number).collect();
        let mut count = 0;
        for number in old {
            let change = |region: &mut Region| {
                count += replace(&mut region.owners, next) + replace(&mut region.members, next);
            };
            regions
                .change(number, change)
                .map_err(|why| refused(why, ""))?;
        }
        Ok(count)
    })
}

fn replace(people: &mut People, next: impl Fn(&str) -> Option<Option<u128>>) -> usize {
    let mut count = 0;
    for name in people.names().to_vec() {
        let Some(next) = next(&name) else {
            continue;
        };
        people.remove(&Person::Name(name));
        // There is room, since the name is gone.
        if let Some(player) = next
            && people.add(Person::Player(player)).is_ok()
        {
            count += 1;
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use crate::testing::{Town, lines};

    fn town() -> Town {
        let town = Town::new();
        town.region("inn", 0, 9);
        town.region("mill", 20, 29);
        lines("/rg addowner inn -n Anna Kim Nobody g:staff", &town.anna());
        lines("/rg addmember inn -n Anna", &town.anna());
        lines("/rg addmember inn Ben", &town.anna());
        lines("/rg addmember mill -n Mojang", &town.anna());
        town
    }

    #[test]
    fn names_become_uuids() {
        let town = town();
        assert_eq!(
            lines("/rg migrateuuid", &town.console()),
            [
                "Names in regions of world that are UUIDs now: 3.",
                "No player has these names (1), so they stay as they are: nobody",
                "Mojang does not say at the moment who these are (1), so they stay as they are. Try again later: mojang",
            ]
        );
        assert_eq!(
            town.show("inn"),
            "inn 0,0,0 9,9,9 owners [1, 7, nobody, staff] members [1, 2]"
        );
        assert_eq!(town.show("mill"), "mill 20,20,20 29,29,29 members [mojang]");
        assert_eq!(town.backups(), 1);
    }

    #[test]
    fn names_of_nobody_can_be_removed() {
        let town = town();
        town.settings(|settings| {
            settings.regions.uuid_migration.keep_names_that_lack_uuids = false;
        });
        let answer = lines("/rg migrateuuid", &town.anna());
        assert_eq!(
            answer[1],
            "No player has these names (1), so they are removed: nobody"
        );
        // Without an answer nobody is removed.
        assert_eq!(town.show("mill"), "mill 20,20,20 29,29,29 members [mojang]");
        lines("/rg removemember mill -a", &town.anna());
        assert_eq!(
            lines("/rg migrateuuid", &town.anna()),
            ["No region names anybody by name."]
        );
    }
}
