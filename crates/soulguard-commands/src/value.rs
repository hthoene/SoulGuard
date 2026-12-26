//! Values of flags as players type and see them.

use soulguard_core::decide::Identity;
use soulguard_core::flag::{Default, Entries, Flag, Group, Kind, OF_TYPES, Value, Wrong};
use soulguard_core::region::Region;
use soulguard_core::set::{RegionNo, RegionSet};
use soulguard_core::types::{BENCH_WORDS, CATEGORIES, DISABLED, THROWN, Types};
use soulguard_core::view::{View, World};
use soulkit::message::Message;

use crate::look;

/// Characters of a text or list that are shown in one line.
const SHOWN: usize = 100;

/// What can be typed for a kind, as far as it can be named.
pub fn offered(kind: Kind) -> &'static [&'static str] {
    match kind {
        Kind::State => &["allow", "deny"],
        Kind::Switch => &["true", "false"],
        Kind::GameMode => &["survival", "creative", "adventure", "spectator"],
        Kind::Weather => &["clear", "rain"],
        Kind::Place => &["here"],
        Kind::List(Entries::Mobs) => &CATEGORIES,
        Kind::List(Entries::Disabled) => &DISABLED,
        Kind::List(Entries::Thrown) => &THROWN,
        Kind::List(Entries::Benches) => &BENCH_WORDS,
        Kind::Glide => &["allow", "deny", "force"],
        Kind::Whole
        | Kind::Decimal
        | Kind::Text
        | Kind::Time
        | Kind::Level
        | Kind::Permission
        | Kind::Count
        | Kind::List(_) => &[],
    }
}

/// Reads what a player has typed for a flag.
pub fn read(flag: Flag, text: &str, world: &str) -> Result<Value, Message> {
    let kind = flag.kind();
    let text = if kind == Kind::Text {
        text.replace("\\n", "\n")
    } else {
        text.to_owned()
    };
    Value::parse(kind, &text, world).map_err(|wrong| match wrong {
        Wrong::Form(kind) => Message::new("region.value.wrong")
            .arg(flag.name())
            .arg(expected(flag, kind)),
        Wrong::TooMany => {
            Message::new("region.value.too-many").arg(soulguard_core::flag::MAX_ENTRIES)
        }
    })
}

/// Reads what a flag of a region in `world` is given, a place in another world and lists of types
/// included, which the server has to know. An error names the part of the text it is about.
pub fn given<'t>(
    flag: Flag,
    text: &'t str,
    world: &str,
    (view, identity): (&View, &dyn Identity),
) -> Result<Value, (&'t str, Message)> {
    let (world, place) = match elsewhere(flag, text) {
        Some((name, place)) => {
            let unknown = || (name, Message::new("common.unknown-world"));
            (&*view.find(name).ok_or_else(unknown)?.name, place)
        }
        None => (world, text),
    };
    let value = read(flag, place, world).map_err(|what| (text, what))?;
    if let (Kind::List(of), Value::List(list)) = (flag.kind(), &value)
        && OF_TYPES.has(flag)
    {
        let types = list.types(|names| identity.find_types(of, names));
        let unknown = types.map_or(&[][..], Types::unknown);
        if !unknown.is_empty() {
            let what = Message::new("region.flag.unknown-types").arg(unknown.join(", "));
            return Err((text, what));
        }
    }
    Ok(value)
}

/// The world in front of a place, and the place: only an extra flag can lead to another world.
pub fn elsewhere(flag: Flag, text: &str) -> Option<(&str, &str)> {
    if flag.kind() != Kind::Place || !flag.is_extra() {
        return None;
    }
    let (world, place) = text.split_once(',')?;
    let world = world.trim();
    // One that is called like a number is only known by the rest being a whole place.
    let is_world = world.parse::<f64>().is_err() || place.split(',').count() == 5;
    is_world.then_some((world, place))
}

/// What a kind of values looks like.
pub fn expected(flag: Flag, kind: Kind) -> Message {
    let key = match kind {
        Kind::State | Kind::Switch | Kind::GameMode | Kind::Weather | Kind::Glide => {
            return Message::new("common.kind.choice").arg(offered(kind).join(", "));
        }
        Kind::Whole => "region.value.whole",
        Kind::Decimal => "region.value.decimal",
        Kind::Text => "common.kind.words",
        Kind::Time => "region.value.time",
        Kind::Place if flag.is_extra() => "region.value.place-anywhere",
        Kind::Place => "region.value.place",
        Kind::Level => "region.value.level",
        Kind::Permission => "region.value.permission",
        Kind::Count => "region.value.count",
        Kind::List(Entries::Lines) => "region.value.lines",
        Kind::List(Entries::Repeats { most }) => {
            return Message::new("region.value.repeats").arg(most);
        }
        Kind::List(Entries::Sounds) => "region.value.sounds",
        Kind::List(Entries::Blocks) => "region.value.blocks",
        Kind::List(Entries::Items) => "region.value.items",
        Kind::List(Entries::Mobs) => {
            return Message::new("region.value.mobs").arg(CATEGORIES.join(", "));
        }
        Kind::List(Entries::Disabled | Entries::Thrown | Entries::Benches) => {
            return Message::new("region.value.words").arg(offered(kind).join(", "));
        }
        Kind::List(Entries::Effects) => "region.value.effects",
        Kind::List(Entries::EffectNames) => "region.value.effect-names",
        Kind::List(Entries::Names | Entries::Beings | Entries::Commands) => "region.value.list",
    };
    Message::new(key)
}

/// A value as [`given`] reads it, that of a region in `world`. A place in another one begins with its
/// name.
pub fn text(value: &Value, world: &str) -> String {
    match value {
        Value::Place(place) if !place.world.eq_ignore_ascii_case(world) => {
            format!("{},{value}", place.world)
        }
        _ => value.to_string(),
    }
}

/// The same in one line for players.
pub fn shown(value: &Value, world: &str) -> Message {
    let text = text(value, world).replace('\n', "\\n");
    if text.is_empty() {
        return look::hint(Message::new("region.value.empty"));
    }
    if text.chars().count() <= SHOWN {
        return text.into();
    }
    text.chars()
        .take(SHOWN)
        .chain(['…'])
        .collect::<String>()
        .into()
}

/// What holds for a flag where nobody has set it.
pub fn default(flag: Flag) -> Message {
    look::hint(match flag.default() {
        Default::Text(text) => return look::hint(shown(&Value::Text(text.into()), "")),
        Default::Build => Message::new("region.value.default-build"),
        Default::State(state) => Message::text(state.name()),
        Default::Switch(on) => Message::text(on.to_string()),
        Default::Whole(number) => number.into(),
        Default::Decimal(number) => number.into(),
        Default::OurText => Message::new("region.value.default-text"),
        Default::Nothing => Message::new("region.value.default-nothing"),
    })
}

/// What a region says about a flag, by itself or through a parent.
#[derive(Debug)]
pub struct Told {
    /// The value; `None` if only the group is set.
    pub value: Option<Value>,
    /// Whose value it is.
    pub region: RegionNo,
    /// For whom it holds, if that is not as usual for this flag.
    pub group: Option<&'static str>,
}

impl Told {
    /// What a region and its parents say about a flag.
    pub fn find(regions: &RegionSet, number: RegionNo, flag: Flag) -> Option<Self> {
        let told = |(region, about): (RegionNo, &Region)| {
            let flags = &about.flags;
            let is_own = region == number && flags.own_group(flag).is_some();
            (flags.has(flag) || is_own).then(|| Self {
                value: flags.get(flag),
                region,
                group: flags.own_group(flag).map(Group::name),
            })
        };
        regions.line(number).find_map(told)
    }

    /// The value with its group and, for that of a parent, whose it is.
    pub fn shown(&self, world: &World, number: RegionNo) -> Message {
        let regions = &world.regions;
        let mut parts = vec![match &self.value {
            Some(value) => shown(value, &world.name),
            None => look::hint(Message::new("region.value.none")),
        }];
        if let Some(group) = self.group {
            parts.push(look::hint(Message::new("region.value.for").arg(group)));
        }
        if self.region != number
            && let Some(parent) = regions.get(self.region)
        {
            let from = Message::new("region.value.from").arg(parent.id.as_str());
            parts.push(look::hint(from));
        }
        Message::join(parts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use soulguard_core::flag;

    #[test]
    fn everything_offered_is_a_value() {
        for flag in Flag::all() {
            for text in offered(flag.kind()) {
                assert!(
                    *text == "here" || read(flag, text, "world").is_ok(),
                    "{flag} {text}"
                );
            }
        }
    }

    #[test]
    fn a_text_can_have_several_lines() {
        let value = read(flag::GREETING, "Hi\\nyou", "world").unwrap();
        assert_eq!(value, Value::Text("Hi\nyou".into()));
        assert_eq!(shown(&value, "world").render(&|_| None), "Hi\\nyou");
    }
}
