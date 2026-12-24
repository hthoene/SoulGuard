//! `/rg list`: the regions of a world.

use std::sync::Arc;

use soulguard_core::decide::{Acting, Identity};
use soulguard_core::flag::Standing;
use soulguard_core::region::{Person, RegionId};
use soulguard_core::view::{World as Around, WorldKey};
use soulkit::arguments;
use soulkit::command::kind::{PAGE, Word};
use soulkit::command::page::page_turned;
use soulkit::command::{Caller, Optional, Sender, Setting, Switch};
use soulkit::message::{Click, Message};
use soulkit::pos::BlockBox;

use super::kind::{Somebody, Typed, World};
use super::people::{Named, known};
use super::{REGION, area};
use crate::{later, Answer, Command, SoulGuard, access, look};

/// All regions.
const NODE: &str = "soulguard.region.list";
/// Only those the sender belongs to.
const OWN: &str = "soulguard.region.list.own";

arguments! {
    struct Input for SoulGuard {
        page: Option<usize> = Optional(PAGE),
        world: Option<Arc<str>> = Setting('w', World),
        player: Option<Typed> = Setting('p', Somebody),
        text: Option<String> = Setting('i', Word),
        selected: bool = Switch('s'),
    }
}

/// Which regions somebody wants to see.
struct Wanted {
    world: WorldKey,
    /// The player they belong to, with their name.
    of: Option<(u128, String)>,
    /// What their names contain, in lower case.
    text: Option<String>,
    /// What they touch.
    area: Option<BlockBox>,
    page: Option<usize>,
    /// The flags as typed, to turn the pages with.
    flags: String,
}

pub const COMMAND: Command = Command::new(&["list"], NODE, |given, call| {
    let input = Input::read(given)?;
    let caller = call.caller();
    let me = match caller.sender() {
        Sender::Player(player) => Some(player),
        _ => None,
    };
    let is_own_only = !access::holds(call.caller(), NODE);
    if is_own_only && !access::holds(call.caller(), OWN) {
        return Err(Message::new("common.unknown-command").into());
    }
    let world = access::world(call, input.world.as_ref())?;
    let area = if input.selected {
        area::selected(call, world.key)?.bounds()
    } else {
        None
    };
    let mut flags = String::new();
    if let Some(player) = &input.player {
        let name = match player {
            Typed::Name(name) => name.clone(),
            Typed::Person(person) => super::people::shown(caller, person),
        };
        flags.extend([" -p ", &*quoted(&name)]);
    }
    if let Some(text) = &input.text {
        flags.extend([" -i ", &*quoted(text)]);
    }
    if input.selected {
        flags.push_str(" -s");
    }
    let wanted = Wanted {
        world: world.key,
        of: None,
        text: input.text.map(|text| text.to_ascii_lowercase()),
        area,
        page: input.page,
        flags,
    };
    let of = input.player.into_iter().collect();
    known(caller, of, Named::ByUuid, move |meant, caller| {
        let mut wanted = wanted;
        wanted.of = match meant.into_iter().next() {
            Some((Person::Player(player), name)) => Some((player, name)),
            Some(_) => return Err(Message::new("region.list.players-only").into()),
            None if is_own_only => {
                let me = me.map(|me| (me, String::new()));
                Some(me.ok_or_else(|| Message::new("common.players-only"))?)
            }
            None => None,
        };
        let player = wanted.of.as_ref().map(|(player, _)| *player);
        if is_own_only && player != me {
            return Err(Message::new("region.list.own-only").into());
        }
        // A world can have 100,000 regions.
        let work = Message::new("admin.running.list");
        Ok(later(caller.own(), work, move |caller| wanted.show(caller)))
    })
})
.within(&REGION)
.asks_itself()
.text("region.list")
.takes(Input::PARAMS);

/// A text as one argument.
fn quoted(text: &str) -> String {
    if text.contains(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '\\')) {
        format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        text.to_owned()
    }
}

/// A player who may be offline, with the name they were asked for by.
struct Known<'a> {
    name: String,
    server: &'a dyn Identity,
}

impl Identity for Known<'_> {
    fn is_named(&self, player: u128, name: &str) -> bool {
        self.name == name || self.server.is_named(player, name)
    }

    fn is_in_group(&self, player: u128, group: &str) -> bool {
        self.server.is_in_group(player, group)
    }
}

impl Wanted {
    fn show(self, caller: &dyn Caller<SoulGuard>) -> Answer {
        let world = caller.own().open(self.world)?;
        let ids = self.find(caller, world);
        if ids.is_empty() {
            return Ok(Message::new("region.list.none").into());
        }
        let title = Message::new("region.list.title")
            .arg(look::said(&*world.name))
            .arg(look::said(ids.len()));
        let turn = |page| access::typed(caller, world, &format!("list {page}{}", self.flags));
        let lines = page_turned(title, &ids, self.page, turn, |id| {
            let info = access::typed(caller, world, &format!("info {id}"));
            look::name(*id).click(Click::Run(info))
        })?;
        Ok(lines.into())
    }

    /// The names of the regions, by the alphabet.
    fn find<'a>(&self, caller: &dyn Caller<SoulGuard>, world: &'a Around) -> Vec<&'a str> {
        let server = &*caller.own().server;
        let player = self.of.as_ref().map(|(player, name)| {
            let name = name.to_lowercase();
            (*player, Known { name, server })
        });
        let acting = player.as_ref().map(|(id, known)| Acting::player(*id, known));
        let fits = self.text.as_ref();
        let found = world.regions.iter().filter(|&(number, region)| {
            fits.is_none_or(|text| region.id.as_str().to_ascii_lowercase().contains(text))
                && self.area.is_none_or(|area| region.shape.meets(&area))
                && acting.as_ref().is_none_or(|acting| {
                    acting.standing(&world.regions, number) != Standing::Stranger
                })
        });
        let mut ids: Vec<_> = found.map(|(_, region)| &region.id).collect();
        ids.sort_unstable();
        ids.into_iter().map(RegionId::as_str).collect()
    }
}

#[cfg(test)]
mod tests {
    use soulkit::command::run::{self, Outcome};
    use soulkit::message::{Click, Content};

    use super::COMMAND;
    use crate::testing::{Town, lines};

    fn town() -> Town {
        let town = Town::new();
        for (id, at) in [("mill", 0), ("Inn", 20), ("market", 40), ("shop", 60)] {
            town.region(id, at, at + 9);
        }
        lines("/rg addowner mill Kim", &town.anna());
        lines("/rg addmember inn Anna g:staff", &town.anna());
        town
    }

    #[test]
    fn regions_are_listed_by_name_and_can_be_narrowed_down() {
        let town = town();
        let all = lines("/rg list", &town.anna());
        assert_eq!(all, ["Regions of world: 4", "Inn", "market", "mill", "shop"]);
        let some = |flags| lines(&format!("/rg list {flags}"), &town.anna())[1..].join(" ");
        assert_eq!(some("-i M"), "market mill");
        assert_eq!(some("-p kim"), "mill");
        assert_eq!(some("-p Anna"), "Inn");
        town.select(Some("cuboid minecraft:overworld 0,0,0 25,25,25"));
        assert_eq!(some("-s"), "Inn mill");
        let none = lines("/rg list -w world_nether", &town.console());
        assert_eq!(none, ["There are no such regions."]);
        let wrong = lines("/rg list 2", &town.anna());
        assert_eq!(wrong[0], "The last page is 1.");
    }

    #[test]
    fn some_may_see_only_their_own() {
        let town = town();
        let anna = || town.anna_with(&["soulguard.region.list.own"]);
        assert_eq!(lines("/rg list", &anna()), ["Regions of world: 1", "Inn"]);
        assert_eq!(lines("/rg list -p Anna", &anna()).len(), 2);
        let other = lines("/rg list -p Kim", &anna());
        assert_eq!(other, ["You may only see regions of your own."]);
        assert_eq!(lines("/rg list", &town.anna_with(&[])), ["Unknown command."]);
    }

    #[test]
    fn pages_are_turned_with_the_same_flags() {
        let town = Town::new();
        for number in 0..9 {
            town.region(&format!("r{number}"), number * 20, number * 20 + 9);
        }
        let console = town.console();
        let mut outcome = run::run(&COMMAND, "-w world -i r", &console);
        while let Outcome::Later(job) = outcome {
            outcome = job(&console).unwrap();
        }
        let Outcome::Reply(lines) = outcome else {
            panic!("no answer");
        };
        let last = lines.last().unwrap();
        let mut clicks = Vec::new();
        let mut open = vec![last];
        while let Some(message) = open.pop() {
            if let Some(Click::Run(command)) = &message.click {
                clicks.push(command.clone());
            }
            if let Content::Key(_, parts) | Content::Parts(parts) = &message.content {
                open.extend(parts);
            }
        }
        assert_eq!(clicks, ["/rg list 2 -i r -w world"]);
    }
}
