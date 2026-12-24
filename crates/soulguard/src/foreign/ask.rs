//! What holds at a place.

use std::collections::BTreeMap;

use soulguard_api::{At, Flags, MOST_PLACES, Names, Values, Worth};
use soulguard_commands::value;
use soulguard_core::decide::Identity;
use soulguard_core::flag::Flag;
use soulguard_core::rule::movement;
use soulguard_core::{outside, view::World};
use soulkit::pos::BlockPos;
use soulkit_api::{Fault, Refused, Value, Wrong};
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
    let flags = flags.map(|name| {
        let flag = Flag::find(name).or_else(|| Flag::renamed(name));
        let flag = flag.ok_or_else(|| Refused::not_found(&format!("flag {name}")))?;
        Ok::<_, Refused>((name, flag))
    });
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
