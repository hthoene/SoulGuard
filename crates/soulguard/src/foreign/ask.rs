//! What holds at a place.

use std::collections::BTreeMap;

use soulguard_api::{self as api, At, Flags, MOST_PLACES, Names, Tested, Values, Worth};
use soulguard_commands::value;
use soulguard_core::decide::{Acting, Identity};
use soulguard_core::flag::{Flag, Kind, Standing};
use soulguard_core::rule::movement;
use soulguard_core::{outside, view::World};
use soulkit::pos::BlockPos;
use soulkit_api::{Fault, Refused, Value, Wrong};
use soulkit_protect::Subject;
use soulkit_server::sdk;

use super::limit;

/// How many bytes an answer about many places has at most, half of what the server lets through.
const MOST_BYTES: usize = 512 * 1024;

/// The names of the regions at a place, or at each of many.
pub fn regions_at(world: &World, asked: &At) -> Result<Names, Fault> {
    let set = &world.regions;
    let names = |at| {
        let numbers = set.containing(at).into_iter();
        let regions = numbers.filter_map(|number| set.get(number));
        regions
            .map(|region| region.id.as_str().to_owned())
            .collect()
    };
    each((asked.at, asked.places.as_deref()), names).map(|answer| match answer {
        Answer::One(names) => Names::at(names),
        Answer::Many(places) => Names::of_places(places),
    })
}

/// What flags come to at a place, or at each of many.
pub fn flags_at(world: &World, identity: &dyn Identity, asked: &Flags) -> Result<Worth, Fault> {
    let flags = asked.flags.iter();
    let flags = flags.map(|name| Ok::<_, Refused>((name, find(name)?)));
    // Each once, however often it is named.
    let flags: BTreeMap<_, _> = flags.collect::<Result<_, _>>()?;
    let player = asked.player.map(sdk::Uuid::to_u128);
    let values = |block| -> Values {
        let worth = outside::Worth::new(&movement::At { world, block }, player, identity);
        let flags = flags.iter();
        let values = flags.map(|(name, flag)| {
            let value = worth.of(*flag);
            let text = value.map(|value| value::text(&value, &world.name));
            ((*name).clone(), text)
        });
        values.collect()
    };
    each((asked.at, asked.places.as_deref()), values).map(|answer| match answer {
        Answer::One(flags) => Worth::at(flags),
        Answer::Many(places) => Worth::of_places(places),
    })
}

pub fn find(name: &str) -> Result<Flag, Refused> {
    let flag = Flag::find(name).or_else(|| Flag::renamed(name));
    flag.ok_or_else(|| Refused::not_found(&format!("flag {name}")))
}

/// Whether flags permit something at a place, or at each of many.
pub fn flags_test(
    world: &World,
    identity: &dyn Identity,
    asked: &api::Test,
) -> Result<Tested, Fault> {
    let flags = asked.flags.iter().enumerate();
    let flags = flags.map(|(index, name)| match find(name)? {
        flag if flag.kind() == Kind::State => Ok(flag),
        _ => {
            let wrong = Wrong::new("this flag does not say allow or deny");
            Err(Fault::from(wrong.at(index).within("flags")))
        }
    });
    let otherwise = asked.otherwise.as_ref().map(|otherwise| match otherwise {
        api::Otherwise::Allow => outside::Otherwise::Allow,
        api::Otherwise::Deny => outside::Otherwise::Deny,
        // There is no other: a request with an unknown word is refused.
        _ => outside::Otherwise::Build,
    });
    let test = outside::Test::new(flags.collect::<Result<_, _>>()?, otherwise);
    let acting = match (asked.player, &asked.standing, asked.from) {
        (None, None, None) => Acting::nature(),
        (Some(player), None, None) => Acting::player(player.to_u128(), identity),
        (None, Some(standing), None) => Acting::everywhere(match standing {
            api::Standing::Owner => Standing::Owner,
            api::Standing::Member => Standing::Member,
            _ => Standing::Stranger,
        }),
        (None, None, Some(at)) => {
            let place = Subject::Place(BlockPos::new(at.x, at.y, at.z));
            Acting::new(place, world, identity)
        }
        (_, Some(_), _) => return Err(one_only("standing")),
        _ => return Err(one_only("from")),
    };
    let is_allowed = |block| {
        let here = movement::At { world, block }.here();
        test.is_permitted(&here, &acting)
    };
    each((asked.at, asked.places.as_deref()), is_allowed).map(|answer| match answer {
        Answer::One(allowed) => Tested::at(allowed),
        Answer::Many(places) => Tested::of_places(places),
    })
}

fn one_only(field: &str) -> Fault {
    let wrong = Wrong::new("only one of `player`, `standing` and `from` is possible");
    wrong.within(field).into()
}

/// What is said of a place, or of each of many.
enum Answer<T> {
    One(T),
    Many(Vec<T>),
}

fn each<T: Value>(
    (at, places): (Option<sdk::BlockPos>, Option<&[sdk::BlockPos]>),
    say: impl Fn(BlockPos) -> T,
) -> Result<Answer<T>, Fault> {
    let say = |at: &sdk::BlockPos| say(BlockPos::new(at.x, at.y, at.z));
    let places = match (at, places) {
        (Some(at), None) => return Ok(Answer::One(say(&at))),
        (None, Some(places)) => places,
        (Some(_), Some(_)) => {
            let wrong = Wrong::new("there is `at` already, only one of them is possible");
            return Err(wrong.within("places").into());
        }
        (None, None) => {
            return Err(Wrong::new("it is missing, and so is `places`")
                .within("at")
                .into());
        }
    };
    if places.len() > MOST_PLACES {
        let text = format!("one call is about at most {MOST_PLACES} places");
        return Err(limit(MOST_PLACES, text).into());
    }
    let (mut all, mut bytes) = (Vec::with_capacity(places.len()), 0);
    for at in places {
        let one = say(at);
        bytes += one.size();
        if bytes > MOST_BYTES && !all.is_empty() {
            let text = format!("the answer would be too large, {} places fit", all.len());
            return Err(limit(all.len(), text).into());
        }
        all.push(one);
    }
    Ok(Answer::Many(all))
}
