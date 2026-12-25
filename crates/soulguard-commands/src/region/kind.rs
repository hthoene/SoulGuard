//! The types of arguments of the region commands.

use std::sync::Arc;

use soulguard_core::flag::{Flag, Group};
use soulguard_core::region::{Person, RegionId, WrongId};
use soulkit::command::kind::Rest;
use soulkit::command::{Caller, Fault, Kind, Offers};
use soulkit::message::Message;
use soulkit::pos::{BlockBox, BlockPos};

use crate::{SoulGuard, access, look, similar, value};

/// Region names that are suggested at once.
const OFFERED: usize = 200;

type Sender<'a> = &'a dyn Caller<SoulGuard>;

/// A world by the name SoulGuard and its files give it.
#[derive(Clone, Copy, Debug)]
pub struct World;

impl Kind<SoulGuard> for World {
    type Value = Arc<str>;

    fn parse(&self, text: &str, caller: Sender<'_>) -> Result<Arc<str>, Fault> {
        let world = caller.own().view.find(text);
        world
            .map(|world| Arc::clone(&world.name))
            .ok_or_else(|| Fault::all(text, Message::new("common.unknown-world")))
    }

    fn suggest(&self, caller: Sender<'_>, offers: &mut Offers<'_>) {
        for world in caller.own().view.worlds() {
            offers.add(&world.name);
        }
    }

    fn explain(&self) -> Message {
        Message::new("common.kind.world")
    }
}

fn region_id(text: &str) -> Result<RegionId, Fault> {
    RegionId::parse(text).map_err(|wrong| match wrong {
        WrongId::Empty => Fault::all(text, Message::new("region.name.empty")),
        WrongId::TooLong => {
            let most = soulguard_core::region::MAX_ID;
            Fault::all(text, Message::new("region.name.too-long").arg(most))
        }
        WrongId::Character(c) => {
            let at = text.find(c).unwrap_or(0);
            let what = Message::new("region.name.character").arg(c.to_string());
            Fault::new(at..at + c.len_utf8(), what)
        }
    })
}

/// The name of a region that exists. Suggests those on which the sender may do
/// what one of the permissions stands for.
#[derive(Clone, Copy, Debug)]
pub struct Known(pub &'static [&'static str]);

impl Kind<SoulGuard> for Known {
    type Value = RegionId;

    fn parse(&self, text: &str, _: Sender<'_>) -> Result<RegionId, Fault> {
        region_id(text)
    }

    fn suggest(&self, caller: Sender<'_>, offers: &mut Offers<'_>) {
        let Some(world) = access::world_so_far(caller, offers.earlier("world")) else {
            return;
        };
        let typed = offers.typed.to_ascii_lowercase();
        let is_like = |id: &RegionId| {
            let id = id.as_str().to_ascii_lowercase();
            id.starts_with(&typed)
                || id
                    .match_indices(['_', '/'])
                    .any(|(at, _)| id[at + 1..].starts_with(&typed))
        };
        let regions = world.regions.iter();
        let mut found: Vec<_> = regions.filter(|(_, region)| is_like(&region.id)).collect();
        found.sort_by_key(|(_, region)| &region.id);
        let may = |number, id| {
            let standing = || access::standing(caller, world, number);
            let mut nodes = self.0.iter();
            nodes.any(|node| access::may(caller, node, id, standing))
        };
        for (number, region) in found.into_iter().take(OFFERED) {
            if may(number, &region.id) {
                offers.add(region.id.as_str());
            }
        }
    }

    fn explain(&self) -> Message {
        Message::new("region.kind.region")
    }
}

/// The name of a region that shall exist.
#[derive(Clone, Copy, Debug)]
pub struct New;

impl Kind<SoulGuard> for New {
    type Value = RegionId;

    fn parse(&self, text: &str, _: Sender<'_>) -> Result<RegionId, Fault> {
        let id = region_id(text)?;
        if id.is_global() {
            return Err(Fault::all(text, Message::new("region.global").arg(text)));
        }
        Ok(id)
    }

    fn suggest(&self, _: Sender<'_>, _: &mut Offers<'_>) {}

    fn explain(&self) -> Message {
        Message::new("region.kind.new")
    }
}

/// Somebody who can own a region or be a member of it, as typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Typed {
    /// A UUID or a permission group.
    Person(Person),
    /// The name of a player.
    Name(String),
}

/// A player by name or UUID, or `g:` and a permission group.
#[derive(Clone, Copy, Debug)]
pub struct Somebody;

impl Kind<SoulGuard> for Somebody {
    type Value = Typed;

    fn parse(&self, text: &str, _: Sender<'_>) -> Result<Typed, Fault> {
        /// More has no name and no group.
        const MOST: usize = 255;
        let group = text.strip_prefix("g:").or_else(|| text.strip_prefix("G:"));
        let name = group.unwrap_or(text);
        if name.is_empty() || name.len() > MOST || name.chars().any(char::is_control) {
            return Err(Fault::all(text, Message::new("region.people.wrong")));
        }
        if group.is_some() {
            return Ok(Typed::Person(Person::Group(name.into())));
        }
        Ok(uuid(text).map_or_else(
            || Typed::Name(text.to_owned()),
            |uuid| Typed::Person(Person::Player(uuid)),
        ))
    }

    fn suggest(&self, caller: Sender<'_>, offers: &mut Offers<'_>) {
        if offers.typed.starts_with("g:") {
            for group in caller.own().server.groups().unwrap_or_default() {
                offers.add(&format!("g:{group}"));
            }
            return;
        }
        for player in caller.players() {
            offers.add(&player.name);
        }
        offers.add("g:");
    }

    fn explain(&self) -> Message {
        Message::new("region.kind.somebody")
    }
}

/// A UUID with or without hyphens.
fn uuid(text: &str) -> Option<u128> {
    let digits = match text.len() {
        32 => text.to_owned(),
        36 if [8, 13, 18, 23]
            .iter()
            .all(|&at| text.as_bytes().get(at) == Some(&b'-')) =>
        {
            text.replace('-', "")
        }
        _ => return None,
    };
    let is_uuid = digits.len() == 32 && digits.bytes().all(|c| c.is_ascii_hexdigit());
    is_uuid
        .then(|| u128::from_str_radix(&digits, 16).ok())
        .flatten()
}

/// For whom a flag holds.
#[derive(Clone, Copy, Debug)]
pub struct Whom;

impl Kind<SoulGuard> for Whom {
    type Value = Group;

    fn parse(&self, text: &str, _: Sender<'_>) -> Result<Group, Fault> {
        Group::find(text).ok_or_else(|| {
            let names = Group::ALL.map(Group::name).join(", ");
            Fault::all(text, Message::new("common.not-in-list").arg(names))
        })
    }

    fn suggest(&self, _: Sender<'_>, offers: &mut Offers<'_>) {
        for group in Group::ALL {
            offers.add(group.name());
        }
    }

    fn explain(&self) -> Message {
        Message::new("common.kind.choice").arg(Group::ALL.map(Group::name).join(", "))
    }
}

/// The name of a flag.
#[derive(Clone, Copy, Debug)]
pub struct OneFlag;

impl Kind<SoulGuard> for OneFlag {
    type Value = Flag;

    fn parse(&self, text: &str, _: Sender<'_>) -> Result<Flag, Fault> {
        Flag::find(text).ok_or_else(|| {
            let what = Message::new("region.flag.unknown").arg(look::faulty(text));
            Fault::all(
                text,
                similar::unknown(what, text, Flag::all().map(Flag::name)),
            )
        })
    }

    fn suggest(&self, _: Sender<'_>, offers: &mut Offers<'_>) {
        for flag in Flag::all() {
            offers.add(flag.name());
        }
    }

    fn explain(&self) -> Message {
        Message::new("region.kind.flag")
    }
}

/// Instead of a value it takes an extra flag away, as admins know it from the add-on.
pub const CLEAR: &str = "clear";

/// The value of the flag before it: the rest of the line.
#[derive(Clone, Copy, Debug)]
pub struct FlagValue;

impl Kind<SoulGuard> for FlagValue {
    type Value = String;

    fn parse(&self, text: &str, _: Sender<'_>) -> Result<String, Fault> {
        Ok(text.to_owned())
    }

    fn suggest(&self, _: Sender<'_>, offers: &mut Offers<'_>) {
        if let Some(flag) = offers.earlier("flag").and_then(Flag::find) {
            for text in value::offered(flag.kind()) {
                offers.add(text);
            }
            if flag.is_extra() {
                offers.add(CLEAR);
            }
        }
    }

    fn explain(&self) -> Message {
        Message::new("region.kind.value")
    }

    fn rest(&self) -> Rest {
        Rest::ButFlags
    }
}

/// Two corners of a box: `x1,y1,z1,x2,y2,z2`.
#[derive(Clone, Copy, Debug)]
pub struct Corners;

impl Kind<SoulGuard> for Corners {
    type Value = BlockBox;

    fn parse(&self, text: &str, _: Sender<'_>) -> Result<BlockBox, Fault> {
        let numbers: Option<Vec<i32>> = text.split(',').map(whole).collect();
        let Some(&[a, b, c, d, e, f]) = numbers.as_deref() else {
            return Err(Fault::all(text, Message::new("region.not-corners")));
        };
        let corners = [BlockPos::new(a, b, c), BlockPos::new(d, e, f)];
        Ok(BlockBox::new(corners[0], corners[1]))
    }

    fn suggest(&self, _: Sender<'_>, _: &mut Offers<'_>) {}

    fn explain(&self) -> Message {
        Message::new("region.kind.corners")
    }
}

/// A coordinate of a block, also if it is written as a decimal number. No world is larger than
/// this.
fn whole(text: &str) -> Option<i32> {
    const FAR: f64 = 30_000_000.0;
    let number: f64 = text.trim().parse().ok()?;
    #[allow(clippy::cast_possible_truncation, reason = "checked to be in range")]
    (number.abs() <= FAR).then(|| number.floor() as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuids_are_read_in_both_forms() {
        let id = 0x1234_5678_9abc_def0_1234_5678_9abc_def0;
        assert_eq!(uuid("12345678-9abc-def0-1234-56789abcdef0"), Some(id));
        assert_eq!(uuid("123456789ABCDEF0123456789abcdef0"), Some(id));
        assert_eq!(uuid("12345678-9abc-def0-1234-56789abcdefg"), None);
        assert_eq!(uuid("+2345678-9abc-def0-1234-56789abcdef0"), None);
        assert_eq!(uuid("Kim"), None);
    }

    #[test]
    fn coordinates_are_whole_blocks() {
        assert_eq!(whole("1730.0"), Some(1730));
        assert_eq!(whole("-0.5"), Some(-1));
        for wrong in ["", "x", "NaN", "inf", "30000001"] {
            assert_eq!(whole(wrong), None, "{wrong}");
        }
    }
}
