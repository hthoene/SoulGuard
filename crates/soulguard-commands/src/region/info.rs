//! `/rg info`: everything about one region.

use std::sync::Arc;

use soulguard_core::flag::Flag;
use soulguard_core::region::{People, Person, RegionId, Shape};
use soulguard_core::view::World as Around;
use soulkit::arguments;
use soulkit::command::{Caller, Optional, Outcome, Sender, Setting, Switch};
use soulkit::message::{Click, Message, Tone};

use super::kind::{Known, World};
use super::{REGION, area, people};
use crate::access::{self, On};
use crate::value::Told;
use crate::{Command, Effect, SoulGuard, look};

/// Also what `/rg flags` needs.
pub const NODE: &str = "soulguard.region.info";
const SELECT: &str = "soulguard.region.select";
/// Together with a world's name: regions hold nobody up who has it.
pub const BYPASS: &str = "soulguard.region.bypass";

/// People of one list that are shown.
const SHOWN: usize = 50;
/// Players of one list Mojang is asked for, if the server does not know their names.
const ASKED: usize = 10;

/// How players are shown.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Names {
    /// By UUID.
    Uuids,
    /// By name if the server knows it.
    Known,
    /// By name, for which Mojang may be asked. Waits.
    LookedUp,
}

arguments! {
    struct Input for SoulGuard {
        id: Option<RegionId> = Optional(Known(&[NODE])),
        world: Option<Arc<str>> = Setting('w', World),
        uuids: bool = Switch('u'),
        select: bool = Switch('s'),
    }
}

pub const COMMAND: Command = Command::new(&["info", "i"], NODE, |given, call| {
    let input = Input::read(given)?;
    let on = access::region_or_here(call, input.world.as_ref(), input.id.as_ref())?;
    let caller = call.caller();
    let names = if input.uuids {
        Names::Uuids
    } else {
        Names::Known
    };
    if input.select {
        call.player()?;
        if !on.may(caller, SELECT) {
            return Err(access::no_permission(on.id()));
        }
        if on.region.shape == Shape::Nowhere {
            let name = look::said(on.id().as_str());
            return Err(Message::new("region.info.no-place").arg(name).into());
        }
        return Ok(Outcome::Own(Effect::Select {
            world: on.world.key,
            shape: on.region.shape.clone(),
            lines: lines(caller, &on, names),
        }));
    }
    let server = &caller.own().server;
    let mut players = on.region.owners.players().chain(on.region.members.players());
    if input.uuids || players.all(|player| server.player_name(player).is_some()) {
        return Ok(lines(caller, &on, names).into());
    }
    let (key, id) = (on.world.key, on.id().clone());
    Ok(Outcome::later(move |caller: &dyn Caller<SoulGuard>| {
        let world = caller.own().open(key)?;
        let on = On::find(world, &id);
        let on = on.ok_or_else(|| Message::new("region.unknown").arg(id.as_str()))?;
        Ok(lines(caller, &on, Names::LookedUp).into())
    }))
})
.within(&REGION)
.asks_itself()
.text("region.info")
.takes(Input::PARAMS);

fn lines(caller: &dyn Caller<SoulGuard>, on: &On<'_>, names: Names) -> Vec<Message> {
    let (region, regions) = (&on.region, &on.world.regions);
    let line = |label: &'static str, value: Message| {
        Message::new("region.info.line")
            .arg(look::label(Message::new(label)))
            .arg(value)
            .tone(Tone::Neutral)
    };
    let title = Message::new("region.info.title").arg(look::value(on.id().as_str()));
    let mut lines = vec![look::heading(title)];
    let size = area::size(&region.shape);
    lines.push(line(
        "region.info.place",
        match region.shape.bounds() {
            Some(bounds) => Message::new("region.info.from-to")
                .arg(size)
                .arg(area::block(bounds.min()))
                .arg(area::block(bounds.max())),
            None if on.id().is_global() => Message::new("region.info.world"),
            None => size,
        },
    ));
    lines.push(line(
        "region.info.priority",
        look::value(region.priority),
    ));
    let parents = on.number.into_iter().flat_map(|number| regions.line(number));
    let mut parents = parents.skip(1).peekable();
    if parents.peek().is_some() {
        let parents = parents.map(|(_, parent)| {
            let id = parent.id.as_str();
            let info = access::typed(caller, on.world, &format!("info {id}"));
            look::parent(id).click(Click::Run(info))
        });
        let parents = look::list(parents, "region.nobody");
        lines.push(line("region.info.parents", parents));
    }
    lines.push(line(
        "region.info.owners",
        list(caller, &region.owners, names),
    ));
    lines.push(line(
        "region.info.members",
        list(caller, &region.members, names),
    ));
    lines.push(line("region.info.flags", flags(caller, on)));
    if is_not_held_up(caller, on.world) {
        let node = format!("{BYPASS}.{}", on.world.name);
        lines.push(look::hint(Message::new("region.info.bypass").arg(node)));
    }
    lines
}

fn list(caller: &dyn Caller<SoulGuard>, people: &People, names: Names) -> Message {
    let server = &caller.own().server;
    let mut asked = 0;
    let shown = people.iter().take(SHOWN).map(|person| {
        let Person::Player(player) = person else {
            return look::value(people::shown(caller, &person));
        };
        let id = people::hyphened(player);
        let mut name = None;
        if names != Names::Uuids {
            name = server.player_name(player);
        }
        if names == Names::LookedUp && name.is_none() && asked < ASKED {
            asked += 1;
            name = server.look_up_name(player);
        }
        look::value(name.unwrap_or_else(|| id.clone())).click(Click::Copy(id))
    });
    let mut shown: Vec<_> = shown.collect();
    if let more @ 1.. = people.len().saturating_sub(SHOWN) {
        shown.push(look::hint(Message::new("region.info.more").arg(more)));
    }
    look::list(shown, "region.nobody")
}

fn flags(caller: &dyn Caller<SoulGuard>, on: &On<'_>) -> Message {
    let regions = &on.world.regions;
    let told = |flag: Flag| {
        let number = on.number?;
        let told = Told::find(regions, number, flag)?;
        let words = format!("flag {} {flag}", on.id());
        let click = Click::Suggest(format!("{} ", access::typed(caller, on.world, &words)));
        let line = Message::new("region.flags.line")
            .arg(look::name(flag.name()))
            .arg(told.shown(regions, number));
        Some(line.click(click))
    };
    let unread = on.region.flags.unread().iter().map(|unread| {
        Message::new("region.flags.line")
            .arg(look::name(&*unread.key))
            .arg(look::warning(Message::new("region.info.unread")))
    });
    look::list(
        Flag::all().filter_map(told).chain(unread),
        "region.info.no-flags",
    )
}

/// Operators have all permissions and so notice no protection, which looks as if it did not work.
fn is_not_held_up(caller: &dyn Caller<SoulGuard>, world: &Around) -> bool {
    let world = world.name.to_ascii_lowercase();
    matches!(caller.sender(), Sender::Player(_)) && caller.may(&format!("{BYPASS}.{world}"))
}

#[cfg(test)]
mod tests {
    use soulguard_core::region::Shape;
    use soulkit::pos::BlockPos;

    use crate::Effect;
    use crate::testing::{Town, effect, lines};

    #[test]
    fn everything_about_a_region_is_told() {
        let town = Town::new();
        town.region("town", 0, 99);
        town.region("inn", 0, 9);
        for line in [
            "setparent inn town",
            "addowner inn Kim",
            "addmember inn Ben g:staff",
            "flag town pvp deny",
            "flag inn greeting Hi",
        ] {
            lines(&format!("/rg {line}"), &town.anna());
        }
        let anna = town.anna().without("soulguard.region.bypass.world");
        let answer = [
            "Region inn",
            "Place: 10 × 10 × 10 blocks, 1000 in all, from 0,0,0 to 9,9,9",
            "Priority: 0",
            "Parents: town",
            "Owners: Kim",
            "Members: Ben, g:staff",
            "Flags: pvp: deny (from town), greeting: Hi",
        ];
        assert_eq!(lines("/rg info inn", &anna), answer);
        let by_id = lines("/rg i inn -u", &anna);
        assert_eq!(by_id[5], "Members: 00000000-0000-0000-0000-000000000002, g:staff");
        let operator = lines("/rg info inn", &town.anna());
        assert_eq!(operator.len(), 8);
        let other = lines("/rg info __global__ -w world_nether", &anna);
        assert_eq!(other[1..3], ["Place: the whole world", "Priority: 0"]);
    }

    #[test]
    fn without_a_name_it_is_the_region_around_the_player() {
        let town = Town::new();
        let none = lines("/rg info", &town.anna());
        assert_eq!(none, ["You are in no region here. Name one."]);
        // Anna stands at 10, 64, -5.
        for (id, parent) in [("town", None), ("inn", Some("town")), ("moat", None)] {
            lines(&format!("/rg define {id} -b 0,0,-9,20,99,9"), &town.anna());
            if let Some(parent) = parent {
                lines(&format!("/rg setparent {id} {parent}"), &town.anna());
                assert_eq!(lines("/rg info", &town.anna())[0], "Region inn");
            }
        }
        let several = lines("/rg info", &town.anna());
        assert_eq!(several, ["Several regions are here, choose one: inn, moat"]);
        let anna = town.anna_with(&["soulguard.region.info.moat"]);
        assert_eq!(lines("/rg info", &anna)[0], "Region moat");
        let console = lines("/rg info -w world", &town.console());
        assert_eq!(console, ["You are in no region here. Name one."]);
        let console = lines("/rg info inn", &town.console());
        assert_eq!(console, ["Which world? Name it with -w."]);
        assert_eq!(lines("/rg info inn -w world", &town.console())[0], "Region inn");
    }

    #[test]
    fn it_can_be_selected() {
        let town = Town::new();
        town.region("inn", 0, 9);
        let Some(Effect::Select { shape, lines, .. }) = effect("/rg info inn -s", &town.anna())
        else {
            panic!("nothing is selected");
        };
        assert!(matches!(shape, Shape::Box(area) if area.max() == BlockPos::new(9, 9, 9)));
        assert_eq!(lines.len(), 7);
        let anna = town.anna_with(&["soulguard.region.info"]);
        assert!(effect("/rg info inn -s", &anna).is_none());
    }
}
