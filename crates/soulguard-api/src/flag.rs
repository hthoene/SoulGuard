//! Flags of a plugin's own, which `SoulGuard` treats like its own ones.

use std::fmt;
use std::marker::PhantomData;

use soulkit_api::extension::{Description, extend};
use soulkit_api::sdk::{BlockPos, Ctx, Error, Load, Result as SdkResult, Uuid};
use soulkit_api::{Fault, Threading, record, words};

use crate::here::flag_at;

/// The version of the interface `<your id>:soulguard`, by which plugins add flags.
pub const FLAGS_VERSION: (u32, u32) = (1, 0);

words! {
    /// What values a flag has.
    pub enum Kind {
        /// `allow` or `deny`. Where several regions of the same priority say something, `deny` wins.
        State = "state",
        /// `true` or `false`.
        Switch = "switch",
        /// A whole number.
        Whole = "whole",
        /// A number, `0.5`.
        Decimal = "decimal",
        /// Any text.
        Text = "text",
        /// Any words with commas between them. All regions that count are taken together.
        List = "list",
        /// A place in the world of the region: `x,y,z` or `x,y,z,yaw,pitch`.
        Place = "place",
    }
}

record! {
    /// A flag another plugin adds. [`Flag`] makes one.
    pub struct NewFlag {
        /// Its name: 1 to 64 ASCII letters, digits, `-` and `_`, a letter first, and not ending in
        /// `-group`. Begin it with the name of your plugin.
        name: String,
        /// What values it has.
        kind: Kind,
        /// What holds where no region says anything, as players type it. Lists and places have none.
        default: Option<String>,
        /// For whom a value holds if the region does not say it: `all`, `members`, `owners`,
        /// `nonmembers` or `nonowners`. Missing: `all`.
        group: Option<String>,
        /// What it is about, in one sentence for admins, at most 256 letters.
        help: String = String::new(),
    }
}

record! {
    /// The flags a plugin adds.
    pub struct NewFlags {
        /// The flags, at most 256. All plugins together can add about 110.
        flags: Vec<NewFlag>,
    }
}

impl Description for NewFlags {
    fn names(&self) -> Vec<&str> {
        self.flags.iter().map(|flag| flag.name.as_str()).collect()
    }
}

/// Adds flags to `SoulGuard`, from the plugin with this id, which is the one that calls. In `load`;
/// works without `SoulGuard` as well, and whichever of the two starts first.
pub fn add_flags<P: Send + 'static, M: Threading<P>>(
    load: &mut Load<P, M>,
    plugin: &str,
    flags: impl IntoIterator<Item = NewFlag>,
) -> SdkResult<()> {
    let flags = flags.into_iter().collect();
    extend(load, plugin, "soulguard", FLAGS_VERSION, NewFlags { flags }).register()?;
    Ok(())
}

/// Whether something may be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// It may.
    Allow,
    /// It may not.
    Deny,
}

/// A place somebody can be sent to.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Place {
    /// The name of the world, if it is not the one that was asked about.
    pub world: Option<String>,
    /// Where in it.
    pub at: [f64; 3],
    /// The direction one looks, in degrees.
    pub yaw: f32,
    /// How far down one looks, in degrees.
    pub pitch: f32,
}

/// What a flag can hold: [`State`], `bool`, `i32`, `f64`, `String`, a list as `Vec<String>` and
/// [`Place`].
pub trait FlagValue: Sized {
    /// The word for it.
    const KIND: Kind;

    /// Reads what [`FLAGS_AT`](crate::FLAGS_AT) answers.
    fn of_text(text: &str) -> Option<Self>;
}

impl FlagValue for State {
    const KIND: Kind = Kind::State;

    fn of_text(text: &str) -> Option<Self> {
        match text {
            "allow" => Some(Self::Allow),
            "deny" => Some(Self::Deny),
            _ => None,
        }
    }
}

impl FlagValue for bool {
    const KIND: Kind = Kind::Switch;

    fn of_text(text: &str) -> Option<Self> {
        text.parse().ok()
    }
}

impl FlagValue for i32 {
    const KIND: Kind = Kind::Whole;

    fn of_text(text: &str) -> Option<Self> {
        text.parse().ok()
    }
}

impl FlagValue for f64 {
    const KIND: Kind = Kind::Decimal;

    fn of_text(text: &str) -> Option<Self> {
        text.parse().ok()
    }
}

impl FlagValue for String {
    const KIND: Kind = Kind::Text;

    fn of_text(text: &str) -> Option<Self> {
        Some(text.to_owned())
    }
}

impl FlagValue for Vec<String> {
    const KIND: Kind = Kind::List;

    fn of_text(text: &str) -> Option<Self> {
        let (mut entries, mut rest) = (Self::new(), text);
        while !rest.is_empty() {
            // An entry with a comma in it stands between quotation marks.
            let quoted = rest.strip_prefix('"').and_then(|inside| {
                let (entry, behind) = inside.split_once('"')?;
                let next = behind.strip_prefix(',');
                let next = next.or_else(|| behind.is_empty().then_some(""))?;
                entry.contains(',').then_some((entry, next))
            });
            let (entry, next) =
                quoted.unwrap_or_else(|| rest.split_once(',').unwrap_or((rest, "")));
            entries.push(entry.to_owned());
            rest = next;
        }
        Some(entries)
    }
}

impl FlagValue for Place {
    const KIND: Kind = Kind::Place;

    fn of_text(text: &str) -> Option<Self> {
        let mut parts = text.rsplitn(6, ',');
        let (pitch, yaw) = (parts.next()?, parts.next()?);
        let [z, y, x] = [parts.next()?, parts.next()?, parts.next()?];
        Some(Self {
            world: parts.next().map(str::to_owned),
            at: [x.parse().ok()?, y.parse().ok()?, z.parse().ok()?],
            yaw: yaw.parse().ok()?,
            pitch: pitch.parse().ok()?,
        })
    }
}

/// A flag of this plugin, with the kind of values it has.
///
/// ```no_run
/// use soulguard_api::sdk::{BlockPos, prelude::*};
/// use soulguard_api::{Fault, Flag, State, add_flags};
///
/// const PAY: Flag<State> = Flag::new("jobs-pay", "Whether work is paid here.").default("allow");
/// const BONUS: Flag<f64> = Flag::new("jobs-bonus", "How many times the usual pay there is here.");
///
/// struct Jobs;
///
/// impl Plugin for Jobs {
///     fn load(load: &mut Load<Self>) -> Result<Self> {
///         add_flags(load, "jobs", [PAY.describe(), BONUS.describe()])?;
///         Ok(Self)
///     }
/// }
///
/// /// What somebody gets for a piece of work. Without SoulGuard the usual.
/// fn pay(ctx: &Ctx<'_>, player: Uuid, at: BlockPos) -> Result<f64, Fault> {
///     let world = "minecraft:overworld";
///     match PAY.at(ctx, world, at, Some(player)) {
///         Ok(Some(State::Deny)) => Ok(0.0),
///         Ok(_) => Ok(BONUS.at(ctx, world, at, Some(player))?.unwrap_or(1.0)),
///         Err(Fault::Missing(_)) => Ok(1.0),
///         Err(fault) => Err(fault),
///     }
/// }
/// # fn main() {}
/// ```
pub struct Flag<T> {
    name: &'static str,
    help: &'static str,
    default: Option<&'static str>,
    group: Option<&'static str>,
    holds: PhantomData<fn() -> T>,
}

impl<T> Flag<T> {
    /// A flag with this name; `help` says in one sentence what it is about.
    pub const fn new(name: &'static str, help: &'static str) -> Self {
        Self {
            name,
            help,
            default: None,
            group: None,
            holds: PhantomData,
        }
    }

    /// What holds where no region says anything, as players type it. Lists and places have none.
    #[must_use]
    pub const fn default(mut self, typed: &'static str) -> Self {
        self.default = Some(typed);
        self
    }

    /// For whom a value holds if the region does not say it: `members`, `nonmembers` and so on.
    #[must_use]
    pub const fn group(mut self, group: &'static str) -> Self {
        self.group = Some(group);
        self
    }

    /// Its name.
    pub const fn name(&self) -> &'static str {
        self.name
    }
}

impl<T: FlagValue> Flag<T> {
    /// For [`add_flags`].
    pub fn describe(&self) -> NewFlag {
        NewFlag {
            name: self.name.to_owned(),
            kind: T::KIND,
            default: self.default.map(str::to_owned),
            group: self.group.map(str::to_owned),
            help: self.help.to_owned(),
        }
    }

    /// What it comes to at a block for a player, or for a stranger: its value or its default, `None`
    /// if it has neither. [Refused](Fault::Refused) with `not-found` if `SoulGuard` has not taken it in.
    pub fn at(
        &self,
        ctx: &Ctx<'_>,
        world: &str,
        at: BlockPos,
        player: Option<Uuid>,
    ) -> Result<Option<T>, Fault> {
        let text = flag_at(ctx, self.name, world, at, player)?;
        text.map(|text| self.read(&text)).transpose()
    }

    fn read(&self, text: &str) -> Result<T, Fault> {
        T::of_text(text).ok_or_else(|| {
            // Another plugin was first with this name.
            let (name, kind) = (self.name, T::KIND);
            let kind = kind.word();
            Error::msg(format!("the flag {name} holds {text:?}, not a {kind}")).into()
        })
    }
}

impl<T> Clone for Flag<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Flag<T> {}

impl<T> fmt::Debug for Flag<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Flag").field(&self.name).finish()
    }
}

#[cfg(test)]
mod tests {
    use soulkit_api::sdk::data;
    use soulkit_api::{Unknown, Value as _};

    use super::*;

    #[test]
    fn a_flag_says_only_what_is_known_of_it() {
        let pay: Flag<State> = Flag::new("jobs-pay", "Pay.").group("members");
        let sent =
            data!({ "name": "jobs-pay", "kind": "state", "group": "members", "help": "Pay." });
        assert_eq!(pay.describe().into_data(), sent);
        // What a later version of this crate sends is the matter of the plugin that reads it.
        let later = data!({ "name": "jobs-day", "kind": "weekday", "colour": "red" });
        let later = NewFlag::read(&later, Unknown::Skipped).unwrap();
        assert_eq!(
            (later.kind, &*later.help),
            (Kind::Other("weekday".to_owned()), "")
        );
    }

    #[test]
    fn values_are_read_as_players_type_them() {
        assert_eq!(State::of_text("deny"), Some(State::Deny));
        assert_eq!(
            (bool::of_text("true"), i32::of_text("-3")),
            (Some(true), Some(-3))
        );
        assert_eq!((f64::of_text("2.5"), f64::of_text("x")), (Some(2.5), None));
        let list = |text| Vec::<String>::of_text(text).unwrap();
        assert_eq!(list("a,\"b, c\",d e"), ["a", "b, c", "d e"]);
        assert_eq!(list("\"a,b"), ["\"a", "b"]);
        assert_eq!(list(""), [""; 0]);
        let place = Place {
            world: None,
            at: [1.5, 64.0, -3.0],
            yaw: 90.0,
            pitch: 0.0,
        };
        assert_eq!(Place::of_text("1.5,64,-3,90,0"), Some(place.clone()));
        let world = Some("a,b".to_owned());
        assert_eq!(
            Place::of_text("a,b,1.5,64,-3,90,0"),
            Some(Place { world, ..place })
        );
        assert_eq!(Place::of_text("1,2,3"), None);
        let level: Flag<i32> = Flag::new("level", "");
        assert!(level.read("many").is_err() && level.read("7").is_ok());
    }
}
