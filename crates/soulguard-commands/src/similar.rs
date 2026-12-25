//! Names that somebody could have meant.

use soulkit::message::Message;

use crate::look;

/// How many are offered.
const OFFERED: usize = 3;

/// Characters that may differ.
const DIFFERENT: usize = 2;

/// The message, with what else could have been meant if there is anything.
pub fn unknown<'a>(what: Message, typed: &str, names: impl Iterator<Item = &'a str>) -> Message {
    let found = find(typed, names);
    if found.is_empty() {
        return what;
    }
    let found = look::list(found.into_iter().map(look::name), "region.nobody");
    let perhaps = look::hint(Message::new("region.similar").arg(found));
    Message::join([what, Message::text(" "), perhaps])
}

/// The names most like the typed one, the best first.
///
/// A mistyped name usually still begins or ends right; asking for that first makes this fast
/// enough for all regions of a world.
fn find<'a>(typed: &str, names: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let typed = typed.to_ascii_lowercase();
    let typed = typed.as_bytes();
    let (Some(first), Some(last)) = (typed.first(), typed.last()) else {
        return Vec::new();
    };
    let most = DIFFERENT.min(typed.len() / 2);
    let mut found: Vec<(usize, &str)> = Vec::new();
    for name in names {
        let bytes = name.as_bytes();
        let is_like =
            |own: Option<&u8>, other: &u8| own.is_some_and(|c| c.eq_ignore_ascii_case(other));
        if bytes.len().abs_diff(typed.len()) > most
            || !is_like(bytes.first(), first) && !is_like(bytes.last(), last)
        {
            continue;
        }
        let differ = distance(typed, bytes);
        if differ > most {
            continue;
        }
        let place = found.partition_point(|&(other, _)| other <= differ);
        if place < OFFERED {
            found.insert(place, (differ, name));
            found.truncate(OFFERED);
        }
    }
    found.into_iter().map(|(_, name)| name).collect()
}

/// How many characters have to be put in, taken out, replaced or swapped with the next one to get
/// from one name to the other. Upper and lower case do not matter.
fn distance(typed: &[u8], name: &[u8]) -> usize {
    let same = |a: Option<&u8>, b: &u8| a.is_some_and(|a| a.eq_ignore_ascii_case(b));
    let mut above: Vec<usize> = Vec::new();
    let mut last: Vec<usize> = (0..=name.len()).collect();
    for (index, one) in typed.iter().enumerate() {
        let mut row = vec![index + 1];
        for (place, other) in name.iter().enumerate() {
            let replaced = last[place] + usize::from(!one.eq_ignore_ascii_case(other));
            let mut least = replaced.min(last[place + 1] + 1).min(row[place] + 1);
            if index > 0
                && place > 0
                && same(typed.get(index - 1), other)
                && same(name.get(place - 1), one)
            {
                least = least.min(above[place - 1] + 1);
            }
            row.push(least);
        }
        above = std::mem::replace(&mut last, row);
    }
    last.last().copied().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mistyped_names_are_found_the_nearest_first() {
        let names = ["Town", "town2", "tow", "castle", "gown", "market"];
        let find = |typed| find(typed, names.into_iter());
        assert_eq!(find("town"), ["Town", "town2", "tow"]);
        assert_eq!(find("tonw"), ["Town", "tow", "town2"]);
        assert_eq!(find("castel"), ["castle"]);
        assert_eq!(find("x"), Vec::<&str>::new());
        assert_eq!(find(""), Vec::<&str>::new());
    }

    #[test]
    fn a_distance_counts_changed_characters() {
        let distance = |a: &str, b: &str| distance(a.as_bytes(), b.as_bytes());
        assert_eq!(distance("greet", "greeting"), 3);
        assert_eq!(distance("Pvp", "pVP"), 0);
        assert_eq!(distance("tonw", "Town"), 1);
        assert_eq!(distance("", "abc"), 3);
        assert_eq!(distance("abc", ""), 3);
    }
}
