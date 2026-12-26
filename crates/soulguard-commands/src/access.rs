//! Which region a command is about, and whether the sender may use it on that region.
//!
//! A permission for a command holds for all regions, or for one with the region's name behind it:
//! `node.<region>`, `node.own.<region>` for its owners and `node.member.<region>` for its members.

use std::borrow::Cow;
use std::sync::Arc;

use soulguard_core::decide::Acting;
use soulguard_core::flag::Standing;
use soulguard_core::region::{Region, RegionId, Shape};
use soulguard_core::set::RegionNo;
use soulguard_core::view::{World, WorldKey};
use soulkit::command::{Caller, Failure, Fault, Sender};
use soulkit::message::{Click, Message};

use crate::{Call, SoulGuard, look, similar};

/// Region names in one answer; more are only counted.
const SHOWN: usize = 20;

/// A region a command is about.
#[derive(Clone, Debug)]
pub struct On<'a> {
    /// Its world.
    pub world: &'a World,
    /// The region as it was when the line was typed. That for the whole world is there for every
    /// command, also before anybody has changed it.
    pub region: Cow<'a, Region>,
    /// Its number, if it exists.
    pub number: Option<RegionNo>,
}

/// The world a command is about: that of `-w`, else the one the player has chosen, else the
/// sender's.
pub fn world<'a>(call: &Call<'a>, named: Option<&Arc<str>>) -> Result<&'a World, Message> {
    let own = call.own();
    if let Some(name) = named {
        let world = own.view.find(name);
        let world = world.ok_or_else(|| Message::new("common.unknown-world"))?;
        return own.open(world.key);
    }
    let id = usual_world(call.caller());
    let id = id.ok_or_else(|| Message::new("region.needs-world"))?;
    let key = own.server.world(&id);
    own.open(key.ok_or_else(|| Message::new("region.no-world"))?)
}

/// The world that counts without a name, also if its regions are not known.
pub fn world_here(caller: &dyn Caller<SoulGuard>) -> Option<WorldKey> {
    caller.own().server.world(&usual_world(caller)?)
}

/// The id of the world that counts without `-w`.
fn usual_world(caller: &dyn Caller<SoulGuard>) -> Option<String> {
    let chosen = match caller.sender() {
        Sender::Player(player) => caller.own().server.chosen_world(player),
        _ => None,
    };
    chosen.or_else(|| caller.world())
}

/// The world a line means as far as it is typed, for suggestions.
pub fn world_so_far<'a>(
    caller: &'a dyn Caller<SoulGuard>,
    named: Option<&str>,
) -> Option<&'a World> {
    let own = caller.own();
    if let Some(name) = named {
        return own.view.find(name);
    }
    own.view.world(world_here(caller)?)
}

/// A command as it has to be typed for this world by this sender.
pub fn typed(caller: &dyn Caller<SoulGuard>, world: &World, words: &str) -> String {
    if world_here(caller) == Some(world.key) {
        format!("/rg {words}")
    } else {
        typed_anywhere(world, words)
    }
}

/// The same for somebody of whom only the player is known.
pub fn typed_anywhere(world: &World, words: &str) -> String {
    let name = &world.name;
    if name.contains(char::is_whitespace) {
        format!("/rg {words} -w \"{name}\"")
    } else {
        format!("/rg {words} -w {name}")
    }
}

/// How the sender belongs to a region. The console is a stranger everywhere, but may everything.
pub fn standing(caller: &dyn Caller<SoulGuard>, world: &World, number: RegionNo) -> Standing {
    let Sender::Player(player) = caller.sender() else {
        return Standing::Stranger;
    };
    let server = &*caller.own().server;
    Acting::player(player, server).standing(&world.regions, number)
}

/// Whether the sender has a permission, of a command or any other.
pub fn holds(caller: &dyn Caller<SoulGuard>, node: &str) -> bool {
    caller.own().server.know(node);
    caller.may(node)
}

/// Whether the sender may do on a region what `node` stands for.
pub fn may(
    caller: &dyn Caller<SoulGuard>,
    node: &str,
    id: &RegionId,
    standing: impl FnOnce() -> Standing,
) -> bool {
    may_by(&|node| holds(caller, node), node, id, standing)
}

/// The same for whoever `holds` tells the permissions of.
pub fn may_by(
    holds: &dyn Fn(&str) -> bool,
    node: &str,
    id: &RegionId,
    standing: impl FnOnce() -> Standing,
) -> bool {
    if holds(node) {
        return true;
    }
    let id = id.as_str().to_ascii_lowercase();
    if holds(&format!("{node}.{id}")) {
        return true;
    }
    let standing = standing();
    let through = |standing| holds(&format!("{node}.{standing}.{id}"));
    standing == Standing::Owner && through("own")
        || standing >= Standing::Member && through("member")
}

impl<'a> On<'a> {
    /// A region that is to be made.
    pub fn new(world: &'a World, id: RegionId) -> Self {
        Self {
            world,
            region: Cow::Owned(Region::new(id, Shape::Nowhere)),
            number: None,
        }
    }

    /// The region with this name.
    pub fn find(world: &'a World, id: &RegionId) -> Option<Self> {
        let number = world.regions.find(id);
        let region = match number.and_then(|number| world.regions.get(number)) {
            Some(region) => Cow::Borrowed(region),
            None if id.is_global() => Cow::Owned(Region::new(RegionId::global(), Shape::Nowhere)),
            None => return None,
        };
        Some(Self {
            world,
            region,
            number,
        })
    }

    /// Its name.
    pub fn id(&self) -> &RegionId {
        &self.region.id
    }

    /// Whether the sender may do on it what `node` stands for.
    pub fn may(&self, caller: &dyn Caller<SoulGuard>, node: &str) -> bool {
        let standing = || {
            self.number.map_or(Standing::Stranger, |number| {
                standing(caller, self.world, number)
            })
        };
        may(caller, node, self.id(), standing)
    }
}

/// The region with this name, if the sender may use the command on it.
pub fn region<'a>(call: &Call<'a>, world: &'a World, id: &RegionId) -> Result<On<'a>, Failure> {
    region_for(call, world, id, call.command().permission)
}

/// The region with this name, if the sender may do on it what `node` stands for.
pub fn region_for<'a>(
    call: &Call<'a>,
    world: &'a World,
    id: &RegionId,
    node: &str,
) -> Result<On<'a>, Failure> {
    let on = On::find(world, id).ok_or_else(|| unknown(call, world, id))?;
    if on.may(call.caller(), node) {
        Ok(on)
    } else {
        Err(no_permission(on.id()))
    }
}

/// What somebody without the permission is told.
pub fn no_permission(id: &RegionId) -> Failure {
    Message::new("region.no-permission").arg(id.as_str()).into()
}

fn unknown(call: &Call<'_>, world: &World, id: &RegionId) -> Failure {
    let names = world.regions.iter().map(|(_, region)| region.id.as_str());
    let what = similar::unknown(
        Message::new("region.unknown").arg(look::faulty(id.as_str())),
        id.as_str(),
        names,
    );
    at(call, id.as_str(), what)
}

/// A mistake in a piece of the line, which is marked if it is found there.
pub fn at(call: &Call<'_>, typed: &str, what: Message) -> Failure {
    match call.line().rfind(typed) {
        Some(start) if !typed.is_empty() => Fault::new(start..start + typed.len(), what).into(),
        _ => what.into(),
    }
}

/// The region with this name, or without one the only one where the player stands.
pub fn region_or_here<'a>(
    call: &Call<'a>,
    named: Option<&Arc<str>>,
    id: Option<&RegionId>,
) -> Result<On<'a>, Failure> {
    let world = world(call, named)?;
    if let Some(id) = id {
        return region(call, world, id);
    }
    let own = call.own();
    let here = call.caller().world().and_then(|id| own.server.world(&id));
    let position = call.position().ok().filter(|_| here == Some(world.key));
    let position = position.ok_or_else(|| Message::new("region.needs-region"))?;
    let regions = &world.regions;
    let hits = regions.containing(position);
    // The parent of a region here says nothing the region itself does not.
    let is_above = |number: RegionNo| {
        let mut others = hits.iter().filter(|&&other| other != number);
        others.any(|&other| regions.line(other).any(|(above, _)| above == number))
    };
    let found = hits.iter().copied().filter(|&number| !is_above(number));
    let found: Vec<_> = found
        .filter_map(|number| On::find(world, &regions.get(number)?.id))
        .collect();
    let node = call.command().permission;
    let mut allowed = found.iter().filter(|on| on.may(call.caller(), node));
    let Some(first) = allowed.next() else {
        return Err(match found.first() {
            Some(on) => no_permission(on.id()),
            None => Message::new("region.none-here").into(),
        });
    };
    if allowed.next().is_none() {
        return Ok(first.clone());
    }
    let command = call.command().names.first().copied().unwrap_or_default();
    let allowed = found.iter().filter(|on| on.may(call.caller(), node));
    let shown = allowed.take(SHOWN).map(|on| {
        let id = on.id().as_str();
        let line = typed(call.caller(), world, &format!("{command} {id}"));
        // Only what shows something runs at once.
        look::name(id).click(if node == crate::region::SHOWS {
            Click::Run(line)
        } else {
            Click::Suggest(line)
        })
    });
    let all = look::list(shown, "region.nobody");
    Err(Message::new("region.several-here").arg(all).into())
}

#[cfg(test)]
mod tests {
    use crate::testing::{Town, lines};

    #[test]
    fn a_closed_world_shows_and_changes_nothing() {
        let town = Town::new();
        town.region("inn", 0, 9);
        town.close();
        let closed = "The regions of world could not be read, so they cannot be shown or changed. Repair the file and type /rg load.";
        for line in ["info inn", "list", "define mill -g", "flag inn pvp deny"] {
            assert_eq!(
                lines(&format!("/rg {line}"), &town.anna()),
                [closed],
                "{line}"
            );
        }
    }

    #[test]
    fn members_may_what_is_permitted_to_members() {
        let town = Town::new();
        town.region("inn", 0, 9);
        let anna = || town.anna_with(&["soulguard.region.info.member.inn"]);
        assert_eq!(
            lines("/rg info inn", &anna()),
            ["You may not do this with the region inn."]
        );
        for role in ["owner", "member"] {
            lines(&format!("/rg add{role} inn Anna"), &town.anna());
            assert_eq!(lines("/rg info inn", &anna())[0], "Region inn", "{role}");
            lines(&format!("/rg remove{role} inn Anna"), &town.anna());
        }
    }
}
