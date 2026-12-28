//! Coming, going and being there: whether a player may, what is said on the way, and what holds
//! for them inside.

use std::cell::LazyCell;
use std::sync::Arc;

use soulkit::pos::BlockPos;
use soulkit_protect::effect::{Given, Status, Steps, Time, Wants};

use super::{entering, passing};
use crate::decide::{Acting, Here, Why};
use crate::flag::{
    BLOCKED_EFFECTS, CHORUS_FRUIT_TELEPORT, DISABLE_COLLISION, DISABLE_COMPLETELY, ENDERPEARL,
    ENTRY, EXIT, EXIT_OVERRIDE, EXIT_VIA_TELEPORT, Effect, FAREWELL, FAREWELL_TITLE, FEED_AMOUNT,
    FEED_DELAY, FEED_MAX_HUNGER, FEED_MIN_HUNGER, FLY, FLY_SPEED, Flag, FlagSet, GAME_MODE,
    GIVE_EFFECTS, GLIDE, GODMODE, GREETING, GREETING_TITLE, Glide, HEAL_AMOUNT, HEAL_DELAY,
    HEAL_MAX_HEALTH, HEAL_MIN_HEALTH, HIDE_PLAYERS, INVINCIBLE, NOTIFY_ENTER, NOTIFY_LEAVE,
    PLAYER_COUNT_LIMIT, State, TIME_LOCK, Value, WALK_SPEED, WEATHER_LOCK,
};
use crate::region::RegionId;
use crate::set::RegionNo;
use crate::view::World;

/// The flags that can refuse a step.
pub static REFUSES: FlagSet = FlagSet::of(&[ENTRY, EXIT]).union(&entering::ALL);
/// Those that only teleports ask besides.
pub static REFUSES_TELEPORTS: FlagSet = FlagSet::of(&[ENDERPEARL, CHORUS_FRUIT_TELEPORT]);
/// The flags whose value matters to whoever stands somewhere. All others change nothing about a
/// player who comes or goes.
pub static CHANGES: FlagSet = SAYS
    .union(&HOLDS)
    .union(&passing::ALL)
    .with(PLAYER_COUNT_LIMIT)
    .with(HIDE_PLAYERS)
    .with(DISABLE_COLLISION)
    // Whoever comes in stops using such an item.
    .with(DISABLE_COMPLETELY);

const SAYS: FlagSet = FlagSet::of(&[
    GREETING,
    FAREWELL,
    GREETING_TITLE,
    FAREWELL_TITLE,
    NOTIFY_ENTER,
    NOTIFY_LEAVE,
]);
const HOLDS: FlagSet = FlagSet::of(&[
    GAME_MODE,
    TIME_LOCK,
    WEATHER_LOCK,
    HEAL_DELAY,
    FEED_DELAY,
    GODMODE,
    FLY,
    WALK_SPEED,
    FLY_SPEED,
    GLIDE,
    GIVE_EFFECTS,
    BLOCKED_EFFECTS,
]);
/// The flags that give status effects or take them.
pub static EFFECTS: FlagSet = FlagSet::of(&[GIVE_EFFECTS, BLOCKED_EFFECTS]);

/// A block of a world.
#[derive(Clone, Copy, Debug)]
pub struct At<'a> {
    /// The world.
    pub world: &'a World,
    /// The block.
    pub block: BlockPos,
}

/// How somebody comes to another block, as far as flags tell it apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// Step by step, also riding.
    Step,
    /// All at once.
    Teleport,
    /// By an ender pearl.
    Pearl,
    /// By a chorus fruit.
    Fruit,
}

/// Why somebody may not come from one place to another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refused {
    /// Why.
    pub why: Why,
    /// Whether the new place says no, not the old one.
    pub is_there: bool,
}

/// What is said on the way, each only if it is not the same as before.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Said<'a> {
    /// The chat line of the old place.
    pub farewell: Option<&'a str>,
    /// Its title.
    pub farewell_title: Option<&'a str>,
    /// The chat line of the new place.
    pub greeting: Option<&'a str>,
    /// Its title.
    pub greeting_title: Option<&'a str>,
    /// The staff wants to know who leaves the old place.
    pub notifies_leave: bool,
    /// The staff wants to know who enters the new one.
    pub notifies_enter: bool,
}

impl<'a> At<'a> {
    /// The regions here.
    pub fn here(&self) -> Here<'a> {
        Here::new(self.world, self.block)
    }

    pub(super) fn uses(&self, flag: Flag) -> bool {
        self.world.used().has(flag)
    }

    /// Whether any region of the world sets one of these flags.
    pub fn uses_any(&self, flags: &FlagSet) -> bool {
        self.world.used().meets(flags)
    }

    /// Whether a flag whose default is allow says no here.
    pub fn refuses(&self, flag: Flag, acting: &Acting<'_>) -> bool {
        self.uses(flag) && self.here().permits(flag, acting).is_err()
    }

    /// The names of the regions here that are not at the other place.
    pub fn names_without(&self, other: Option<&At<'_>>) -> Vec<&'a RegionId> {
        let set = &self.world.regions;
        let other = other.filter(|other| other.world.key == self.world.key);
        let there: Vec<RegionNo> = other.map_or_else(Vec::new, |other| {
            let there = other.here();
            there.regions().collect()
        });
        let here = self.here();
        let new = here.regions().filter(|region| !there.contains(region));
        new.filter_map(|region| Some(&set.get(region)?.id))
            .collect()
    }
}

/// Whether a player may come from one place to another, by section 8.1 of the specification.
/// `from` is `None` if nobody knows it.
pub fn enter(
    from: Option<&At<'_>>,
    to: &At<'_>,
    how: How,
    acting: &Acting<'_>,
) -> Result<(), Refused> {
    let refused = |is_there| move |why| Refused { why, is_there };
    let is_teleport = how != How::Step;
    if is_teleport && !to.world.settings.use_player_teleports {
        return Ok(());
    }
    let extra = match how {
        How::Pearl => Some(ENDERPEARL),
        How::Fruit => Some(CHORUS_FRUIT_TELEPORT),
        How::Step | How::Teleport => None,
    };
    if to.uses(ENTRY) || extra.is_some_and(|flag| to.uses(flag)) {
        let here = to.here();
        let permits = |flag| here.permits(flag, acting).map_err(refused(true));
        permits(ENTRY)?;
        extra.map_or(Ok(()), permits)?;
    }
    let Some(from) = from else {
        return Ok(());
    };
    if from.uses(EXIT) || extra.is_some_and(|flag| from.uses(flag)) {
        let here = from.here();
        let permits = |flag| here.permits(flag, acting).map_err(refused(false));
        extra.map_or(Ok(()), permits)?;
        let Err(why) = permits(EXIT) else {
            return Ok(());
        };
        let holds = !is_teleport || here.state(EXIT_VIA_TELEPORT, acting) == Some(State::Deny);
        let leaves = || {
            from.world.key != to.world.key && here.regions().len() > 0
                || !from.world.regions.has_all_of(to.block, from.block)
        };
        let is_open = || to.uses(EXIT_OVERRIDE) && switch(&to.here(), EXIT_OVERRIDE, acting);
        if holds && leaves() && !is_open() {
            return Err(why);
        }
    }
    Ok(())
}

/// What is said to and about a player who has come from one place to another, by section 8.2 of
/// the specification.
pub fn said<'a>(from: Option<&At<'a>>, to: &At<'a>, acting: &Acting<'_>) -> Said<'a> {
    let has = |at: &At<'_>| at.uses_any(&SAYS);
    if !has(to) && !from.is_some_and(has) {
        return Said::default();
    }
    let (old, new) = (from.map(At::here), to.here());
    let texts = |flag| {
        let old = old.as_ref().and_then(|here| text(here, flag, acting));
        (old, text(&new, flag, acting))
    };
    let farewell = |flag| {
        let (old, new) = texts(flag);
        old.filter(|old| new != Some(*old))
    };
    let greeting = |flag| {
        let (old, new) = texts(flag);
        new.filter(|new| old != Some(*new))
    };
    let notifies = |flag| {
        let old = old.as_ref().is_some_and(|here| switch(here, flag, acting));
        (old, switch(&new, flag, acting))
    };
    Said {
        farewell: farewell(FAREWELL),
        farewell_title: farewell(FAREWELL_TITLE),
        greeting: greeting(GREETING),
        greeting_title: greeting(GREETING_TITLE),
        notifies_leave: notifies(NOTIFY_LEAVE) == (true, false),
        notifies_enter: notifies(NOTIFY_ENTER) == (false, true),
    }
}

/// What holds for a player at a place, by section 8.3 of the specification and sections 2.3 and 2.5
/// of `docs/extra-flags.md`. `is_held_up` is asked only where something holds that leaves alone
/// whoever passes regions.
pub fn wants(at: &At<'_>, acting: &Acting<'_>, is_held_up: impl FnOnce() -> bool) -> Wants {
    if !at.uses_any(&HOLDS) {
        return Wants::default();
    }
    let here = at.here();
    let is_held_up = LazyCell::new(is_held_up);
    let speed = |flag| {
        let speed = number(&here, flag, acting).filter(|_| *is_held_up)?;
        // The scale is twice that of the game.
        #[allow(
            clippy::cast_possible_truncation,
            reason = "the game stores it as short"
        )]
        Some((speed.clamp(-1.0, 1.0) / 2.0) as f32)
    };
    let mut status = status(&here, acting);
    if !status.is_empty() && !*is_held_up {
        status.clear();
    }
    let steps = |[every, by, min, max]: [Flag; 4]| {
        let Some(&Value::Whole(seconds @ 1..)) = here.value(every, acting) else {
            return None;
        };
        Some(Steps {
            every: seconds.unsigned_abs(),
            by: number(&here, by, acting).unwrap_or(0.0),
            min: number(&here, min, acting).unwrap_or(0.0),
            max: number(&here, max, acting).unwrap_or(f64::MAX),
        })
    };
    Wants {
        mode: match here.value(GAME_MODE, acting) {
            Some(&Value::GameMode(mode)) if *is_held_up => Some(mode),
            _ => None,
        },
        flight: here
            .state(FLY, acting)
            .filter(|_| *is_held_up)
            .map(|state| state == State::Allow),
        walk_speed: speed(WALK_SPEED),
        fly_speed: speed(FLY_SPEED),
        status,
        time: text(&here, TIME_LOCK, acting).and_then(time),
        weather: match here.value(WEATHER_LOCK, acting) {
            Some(&Value::Weather(weather)) => Some(weather),
            _ => None,
        },
        heal: steps([HEAL_DELAY, HEAL_AMOUNT, HEAL_MIN_HEALTH, HEAL_MAX_HEALTH]),
        feed: steps([FEED_DELAY, FEED_AMOUNT, FEED_MIN_HUNGER, FEED_MAX_HUNGER]),
        is_safe: safety(&here, acting) == Some(State::Allow),
    }
}

/// The status effects that hold at a place, each once. One that is both given and blocked is
/// blocked, and of one that is given twice the stronger one holds.
fn status(here: &Here<'_>, acting: &Acting<'_>) -> Vec<Status> {
    let mut all: Vec<Status> = Vec::new();
    here.list(BLOCKED_EFFECTS, acting, |name| {
        if !all.iter().any(|one| one.name == *name) {
            all.push(Status {
                name: Arc::clone(name),
                given: None,
            });
        }
    });
    here.list(GIVE_EFFECTS, acting, |entry| {
        let Some(effect) = Effect::parse(entry) else {
            return;
        };
        let given = Given {
            level: effect.level,
            has_particles: effect.has_particles,
        };
        let name = entry.split(' ').next().unwrap_or_default();
        match all.iter_mut().find(|one| *one.name == *name) {
            Some(Status {
                given: Some(other), ..
            }) if other.level < given.level => *other = given,
            Some(_) => {}
            None => all.push(Status {
                name: name.into(),
                given: Some(given),
            }),
        }
    });
    all
}

/// What happens to a player in the air here. `is_held_up` is asked only where a region says
/// something about it.
pub fn glide(at: &At<'_>, acting: &Acting<'_>, is_held_up: impl FnOnce() -> bool) -> Option<Glide> {
    if !at.uses(GLIDE) {
        return None;
    }
    match at.here().value(GLIDE, acting) {
        Some(&Value::Glide(glide)) if is_held_up() => Some(glide),
        _ => None,
    }
}

/// Whether nobody else sees a player here. `is_held_up` is asked only where a region says so.
pub fn hides(at: &At<'_>, acting: &Acting<'_>, is_held_up: impl FnOnce() -> bool) -> bool {
    at.uses(HIDE_PLAYERS) && switch(&at.here(), HIDE_PLAYERS, acting) && is_held_up()
}

/// Whether a player here pushes nobody and is not pushed. `is_held_up` is asked only where a region
/// says so.
pub fn passes_through(at: &At<'_>, acting: &Acting<'_>, is_held_up: impl FnOnce() -> bool) -> bool {
    at.uses(DISABLE_COLLISION) && switch(&at.here(), DISABLE_COLLISION, acting) && is_held_up()
}

/// Whether anything hurts a player here, by `invincible` and `godmode`: a deny in one of them comes
/// first, then an allow.
pub fn safety(here: &Here<'_>, acting: &Acting<'_>) -> Option<State> {
    let states = [INVINCIBLE, GODMODE].map(|flag| here.state(flag, acting));
    let has = |state| states.contains(&Some(state)).then_some(state);
    has(State::Deny).or_else(|| has(State::Allow))
}

fn text<'a>(here: &Here<'a>, flag: Flag, acting: &Acting<'_>) -> Option<&'a str> {
    match here.value(flag, acting) {
        Some(Value::Text(text)) if !text.is_empty() => Some(text),
        _ => None,
    }
}

fn switch(here: &Here<'_>, flag: Flag, acting: &Acting<'_>) -> bool {
    here.value(flag, acting) == Some(&Value::Switch(true))
}

fn number(here: &Here<'_>, flag: Flag, acting: &Acting<'_>) -> Option<f64> {
    match here.value(flag, acting)? {
        Value::Whole(number) => Some(f64::from(*number)),
        Value::Decimal(number) => Some(*number),
        _ => None,
    }
}

/// The value of `time-lock`.
fn time(text: &str) -> Option<Time> {
    let ticks = text.parse().ok()?;
    let is_ahead = text.starts_with(['+', '-']);
    Some(if is_ahead {
        Time::Ahead(ticks)
    } else {
        Time::Fixed(ticks)
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use soulkit::pos::BlockBox;
    use soulkit_protect::effect::GameMode;

    use super::*;
    use crate::decide::Nobody;
    use crate::flag::PVP;
    use crate::region::{Person, Region, Shape};
    use crate::settings::{ExtraFlags, Settings, SwitchedOff};
    use crate::view::WorldKey;

    const ANNA: u128 = 1;
    const BEN: u128 = 2;

    /// A world with a town at x 0 to 9 and Anna's house in it at x 5 to 7. Each flag is given
    /// as the region, its name and its value.
    fn world(index: u32, flags: &[(&str, &str, &str)]) -> World {
        let key = WorldKey {
            index,
            generation: 0,
        };
        let mut world = World::closed(key, "world");
        world.is_open = true;
        for (name, from, to) in [("town", 0, 9), ("house", 5, 7)] {
            let (min, max) = (BlockPos::new(from, 0, 0), BlockPos::new(to, 100, 9));
            let shape = Shape::Box(BlockBox::new(min, max));
            let mut region = Region::new(RegionId::parse(name).unwrap(), shape);
            region.priority = i32::from(name == "house");
            region.members.add(Person::Player(ANNA)).unwrap();
            for (_, flag, value) in flags.iter().filter(|(region, ..)| *region == name) {
                let flag = Flag::find(flag).unwrap();
                let value = Value::parse(flag.kind(), value, "world").unwrap();
                assert!(region.flags.set(flag, value));
            }
            world.regions.insert(region).unwrap();
        }
        world
    }

    fn at(world: &World, x: i32) -> At<'_> {
        let block = BlockPos::new(x, 64, 5);
        At { world, block }
    }

    /// Flags, from x, to x, how, whether Ben may. The town begins at 0, the house at 5.
    type Row<'a> = (&'a [(&'a str, &'a str, &'a str)], i32, i32, How, bool);

    #[test]
    fn who_may_enter_and_leave() {
        use How::{Fruit, Pearl, Step, Teleport};
        let entry = ("house", "entry", "deny");
        let exit = ("house", "exit", "deny");
        let strict = ("house", "exit-via-teleport", "deny");
        let opens = ("town", "exit-override", "true");
        let town_exit = ("town", "exit", "deny");
        let pearl = ("house", "enderpearl", "deny");
        let fruit = ("house", "chorus-fruit-teleport", "deny");
        let cases: &[Row<'_>] = &[
            (&[], 4, 5, Step, true),
            (&[entry], 4, 5, Step, false),
            (&[entry], 4, 5, Teleport, false),
            // Already inside: only the step out works.
            (&[entry], 5, 6, Step, false),
            (&[entry], 5, 4, Step, true),
            (&[exit], 5, 6, Step, true),
            (&[exit], 5, 4, Step, false),
            (&[exit], 5, 4, Teleport, true),
            (&[exit, strict], 5, 4, Teleport, false),
            (&[exit, strict], 5, 6, Teleport, true),
            (&[exit, opens], 5, 4, Step, true),
            // A region that stays around is not left.
            (&[town_exit], 4, 5, Step, true),
            (&[town_exit], 4, 10, Step, false),
            (&[pearl], 4, 5, Pearl, false),
            (&[pearl], 5, 4, Pearl, false),
            (&[pearl], 4, 5, Fruit, true),
            (&[pearl], 4, 5, Step, true),
            (&[fruit], 5, 4, Fruit, false),
        ];
        for case in cases {
            let (flags, from, to, how, may) = *case;
            let world = world(0, flags);
            let may_enter = |player| {
                let acting = Acting::player(player, &Nobody);
                enter(Some(&at(&world, from)), &at(&world, to), how, &acting).is_ok()
            };
            assert_eq!(may_enter(BEN), may, "{case:?}");
            let is_for_all = matches!(how, Pearl | Fruit);
            assert!(may_enter(ANNA) || is_for_all, "members may: {case:?}");
        }
    }

    #[test]
    fn players_are_hidden_where_regions_say_so_and_the_flag_is_on() {
        let flags = [
            ("town", "hide-players", "true"),
            ("house", "hide-players", "false"),
        ];
        let mut world = world(0, &flags);
        let acting = Acting::player(BEN, &Nobody);
        let hidden = |world: &World, is_held_up: bool| {
            [2, 6, 20].map(|x| hides(&at(world, x), &acting, || is_held_up))
        };
        // Switched off unless an admin wants it.
        assert_eq!(hidden(&world, true), [false; 3]);
        world.settings = Arc::new(Settings {
            extra_flags: ExtraFlags {
                switched_off: SwitchedOff::new([]),
                ..ExtraFlags::default()
            },
            ..Settings::default()
        });
        assert_eq!(hidden(&world, true), [true, false, false]);
        assert_eq!(hidden(&world, false), [false; 3]);
    }

    #[test]
    fn worlds_and_the_setting_for_teleports_count() {
        let entry = [("house", "entry", "deny")];
        let exit = [
            ("house", "exit", "deny"),
            ("house", "exit-via-teleport", "deny"),
        ];
        let (mut closed, locked) = (world(0, &entry), world(1, &exit));
        let acting = Acting::player(BEN, &Nobody);
        let may =
            |from: &At<'_>, to: &At<'_>| enter(Some(from), to, How::Teleport, &acting).is_ok();
        assert!(!may(&at(&locked, 20), &at(&closed, 5)));
        assert!(!may(&at(&locked, 5), &at(&closed, 20)));
        assert!(may(&at(&locked, 20), &at(&closed, 20)));
        assert!(enter(None, &at(&locked, 5), How::Teleport, &acting).is_ok());
        closed.settings = Arc::new(Settings {
            use_player_teleports: false,
            ..Settings::default()
        });
        assert!(may(&at(&locked, 20), &at(&closed, 5)));
        let step = enter(Some(&at(&closed, 4)), &at(&closed, 5), How::Step, &acting);
        assert!(step.is_err());
    }

    #[test]
    fn only_what_differs_is_said() {
        let world = world(
            0,
            &[
                ("town", "greeting", "Hello"),
                ("town", "farewell", "Bye"),
                ("house", "greeting", "Hello"),
                ("house", "farewell", "Come again"),
                ("house", "greeting-title", "Home"),
                ("house", "notify-enter", "true"),
                ("town", "notify-leave", "true"),
            ],
        );
        let acting = Acting::player(BEN, &Nobody);
        let said = |from, to| said(Some(&at(&world, from)), &at(&world, to), &acting);
        let enters_town = Said {
            greeting: Some("Hello"),
            ..Said::default()
        };
        assert_eq!(said(-1, 0), enters_town);
        assert_eq!(said(0, 1), Said::default());
        let enters_house = Said {
            farewell: Some("Bye"),
            greeting_title: Some("Home"),
            notifies_enter: true,
            ..Said::default()
        };
        assert_eq!(said(4, 5), enters_house);
        let leaves_both = Said {
            farewell: Some("Come again"),
            notifies_leave: true,
            ..Said::default()
        };
        assert_eq!(said(5, 10), leaves_both);
        let names = |from, to| {
            let (from, to) = (at(&world, from), at(&world, to));
            let names = to.names_without(Some(&from));
            names.iter().map(ToString::to_string).collect::<Vec<_>>()
        };
        assert_eq!(names(4, 5), ["house"]);
        assert_eq!(names(10, 5), ["house", "town"]);
    }

    #[test]
    fn what_holds_inside() {
        let world = world(
            0,
            &[
                ("town", "time-lock", "+600"),
                ("town", "weather-lock", "rain"),
                ("town", "heal-delay", "2"),
                ("town", "heal-amount", "3"),
                ("town", "heal-max-health", "12.5"),
                ("house", "time-lock", "6000"),
                ("house", "game-mode", "creative"),
                ("house", "feed-delay", "0"),
                ("house", "invincible", "allow"),
            ],
        );
        let acting = Acting::player(BEN, &Nobody);
        assert_eq!(wants(&at(&world, 10), &acting, || true), Wants::default());
        let town = wants(&at(&world, 0), &acting, || true);
        let heals = Steps {
            every: 2,
            by: 3.0,
            min: 0.0,
            max: 12.5,
        };
        assert_eq!((town.mode, town.time), (None, Some(Time::Ahead(600))));
        assert_eq!((town.heal, town.feed), (Some(heals), None));
        let house = wants(&at(&world, 5), &acting, || true);
        assert_eq!(house.mode, Some(GameMode::Creative));
        assert_eq!(house.time, Some(Time::Fixed(6000)));
        assert!(house.weather.is_some() && house.is_safe && !town.is_safe);
        assert_eq!(wants(&at(&world, 5), &acting, || false).mode, None);
    }

    #[test]
    fn regions_let_players_fly_change_speeds_and_effects() {
        let world = world(
            0,
            &[
                ("town", "fly", "allow"),
                ("town", "walk-speed", "3"),
                ("town", "glide", "force"),
                ("town", "give-effects", "speed 1 true, speed, haste, jump:2"),
                ("house", "blocked-effects", "speed, poison"),
                ("house", "fly", "deny"),
                ("house", "fly-speed", "0.3"),
                ("house", "glide", "allow"),
            ],
        );
        let acting = Acting::player(BEN, &Nobody);
        let town = wants(&at(&world, 0), &acting, || true);
        assert_eq!((town.flight, town.walk_speed), (Some(true), Some(0.5)));
        assert_eq!(town.fly_speed, None);
        let names = |wants: &Wants| {
            let all = wants.status.iter().map(|one| {
                let given = one.given.map(|given| (given.level, given.has_particles));
                (one.name.trim_start_matches("minecraft:").to_owned(), given)
            });
            all.collect::<Vec<_>>()
        };
        let is = |name: &str, given| (name.to_owned(), given);
        let given = [
            is("speed", Some((1, true))),
            is("haste", Some((0, false))),
            is("jump_boost", Some((2, false))),
        ];
        assert_eq!(names(&town), given);
        let house = wants(&at(&world, 5), &acting, || true);
        assert_eq!((house.flight, house.walk_speed), (Some(false), Some(0.5)));
        assert_eq!(house.fly_speed, Some(0.15));
        let [_, haste, jump] = given;
        let both = [is("speed", None), is("poison", None), haste, jump];
        assert_eq!(names(&house), both);
        assert_eq!(wants(&at(&world, 5), &acting, || false), Wants::default());
        let glides = |x, is_held_up| glide(&at(&world, x), &acting, || is_held_up);
        assert_eq!(
            [glides(0, true), glides(5, true), glides(0, false)],
            [Some(Glide::Force), Some(Glide::Allow), None]
        );
    }

    #[test]
    fn a_deny_in_one_of_both_flags_about_god_mode_counts_first() {
        let says = |flags: &[(&str, &str, &str)]| {
            let world = world(0, flags);
            safety(&at(&world, 5).here(), &Acting::player(BEN, &Nobody))
        };
        let (allow, deny) = (Some(State::Allow), Some(State::Deny));
        let (invincible, godmode) = (
            ("house", "invincible", "allow"),
            ("house", "godmode", "deny"),
        );
        assert_eq!((says(&[]), says(&[invincible])), (None, allow));
        assert_eq!(
            (says(&[godmode]), says(&[invincible, godmode])),
            (deny, deny)
        );
        assert_eq!(says(&[("house", "godmode", "allow")]), allow);
    }

    #[test]
    fn a_flag_that_is_switched_off_does_nothing() {
        let mut world = world(0, &[("house", "godmode", "deny"), ("house", "pvp", "deny")]);
        let settings = |names: &[&'static str]| {
            let mut settings = Settings::default();
            settings.extra_flags.switched_off = SwitchedOff::new(names.iter().copied());
            Arc::new(settings)
        };
        let godmode = |world: &World| safety(&at(world, 5).here(), &Acting::player(BEN, &Nobody));
        world.settings = settings(&["frostwalker"]);
        assert_eq!(godmode(&world), Some(State::Deny));
        assert!(world.used().has(GODMODE) && world.needs(false).moves.follows);
        world.settings = settings(&["godmode"]);
        assert_eq!(godmode(&world), None);
        assert!(!world.used().has(GODMODE) && !world.needs(false).moves.follows);
        assert!(world.used().has(PVP));
    }
}
