//! Owners and members of a region.

use std::sync::Arc;

/// Players, names and groups in one list of a region.
pub const MAX_PEOPLE: usize = 1024;

/// Players and permission groups, each at most once. One player stands in it directly, everything
/// else needs memory of its own; copies share it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct People {
    players: Players,
    others: Option<Arc<Others>>,
}

/// Somebody who can own a region or be a member of it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Person {
    /// A player by UUID.
    Player(u128),
    /// A player by name, for servers without online mode and old data. Kept in lower case.
    Name(Arc<str>),
    /// Everybody in a permission group. Kept in lower case.
    Group(Arc<str>),
}

/// The list already has [`MAX_PEOPLE`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooManyPeople;

/// UUIDs in ascending order. They are kept as halves, whose smaller alignment saves room.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum Players {
    #[default]
    None,
    One([u64; 2]),
    Many(Arc<[[u64; 2]]>),
}

/// In ascending order, both.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Others {
    names: Vec<Arc<str>>,
    groups: Vec<Arc<str>>,
}

#[allow(clippy::cast_possible_truncation, reason = "the lower half is meant")]
const fn halves(uuid: u128) -> [u64; 2] {
    [(uuid >> 64) as u64, uuid as u64]
}

const fn whole([high, low]: [u64; 2]) -> u128 {
    (high as u128) << 64 | low as u128
}

impl Players {
    fn as_slice(&self) -> &[[u64; 2]] {
        match self {
            Self::None => &[],
            Self::One(player) => std::slice::from_ref(player),
            Self::Many(players) => players,
        }
    }

    fn from(players: Vec<[u64; 2]>) -> Self {
        match *players {
            [] => Self::None,
            [player] => Self::One(player),
            _ => Self::Many(players.into()),
        }
    }
}

impl People {
    /// Whether nobody is in it.
    #[inline]
    pub const fn is_empty(&self) -> bool {
        matches!(self.players, Players::None) && self.others.is_none()
    }

    /// How many players, names and groups it has.
    pub fn len(&self) -> usize {
        self.players.as_slice().len() + self.names().len() + self.groups().len()
    }

    /// The players known by UUID, ascending.
    pub fn players(&self) -> impl ExactSizeIterator<Item = u128> {
        self.players.as_slice().iter().map(|&player| whole(player))
    }

    /// The players known by name, in the order of the alphabet.
    pub fn names(&self) -> &[Arc<str>] {
        self.others.as_ref().map_or(&[], |others| &others.names)
    }

    /// The permission groups, in the order of the alphabet.
    pub fn groups(&self) -> &[Arc<str>] {
        self.others.as_ref().map_or(&[], |others| &others.groups)
    }

    /// Whether there are names or groups, for which a player's UUID does not suffice.
    #[inline]
    pub const fn has_others(&self) -> bool {
        self.others.is_some()
    }

    /// Whether this player is in it by UUID.
    #[inline]
    pub fn has_player(&self, uuid: u128) -> bool {
        match &self.players {
            Players::None => false,
            Players::One(player) => *player == halves(uuid),
            Players::Many(players) => players.binary_search(&halves(uuid)).is_ok(),
        }
    }

    /// Puts somebody in; `false` if they are in it already.
    pub fn add(&mut self, person: Person) -> Result<bool, TooManyPeople> {
        let is_full = self.len() >= MAX_PEOPLE;
        let place = match &person {
            Person::Player(uuid) => self.players.as_slice().binary_search(&halves(*uuid)),
            Person::Name(name) => search(self.names(), name),
            Person::Group(group) => search(self.groups(), group),
        };
        let Err(at) = place else {
            return Ok(false);
        };
        if is_full {
            return Err(TooManyPeople);
        }
        match person {
            Person::Player(uuid) => {
                let mut players = self.players.as_slice().to_vec();
                players.insert(at, halves(uuid));
                self.players = Players::from(players);
            }
            Person::Name(name) => {
                let name = name.to_lowercase().into();
                Arc::make_mut(self.others.get_or_insert_default())
                    .names
                    .insert(at, name);
            }
            Person::Group(group) => {
                let group = group.to_lowercase().into();
                Arc::make_mut(self.others.get_or_insert_default())
                    .groups
                    .insert(at, group);
            }
        }
        Ok(true)
    }

    /// Takes somebody out; `false` if they are not in it.
    pub fn remove(&mut self, person: &Person) -> bool {
        let place = match person {
            Person::Player(uuid) => self.players.as_slice().binary_search(&halves(*uuid)),
            Person::Name(name) => search(self.names(), name),
            Person::Group(group) => search(self.groups(), group),
        };
        let Ok(at) = place else {
            return false;
        };
        if let Person::Player(_) = person {
            let mut players = self.players.as_slice().to_vec();
            players.remove(at);
            self.players = Players::from(players);
        } else if let Some(others) = &mut self.others {
            let others = Arc::make_mut(others);
            if let Person::Name(_) = person {
                others.names.remove(at);
            } else {
                others.groups.remove(at);
            }
        }
        self.others.take_if(|others| **others == Others::default());
        true
    }

    /// Everybody: players, then names, then groups.
    pub fn iter(&self) -> impl Iterator<Item = Person> {
        let names = self.names().iter().cloned().map(Person::Name);
        let groups = self.groups().iter().cloned().map(Person::Group);
        self.players()
            .map(Person::Player)
            .chain(names)
            .chain(groups)
    }
}

/// Where a name stands in a list of names in lower case.
fn search(list: &[Arc<str>], name: &str) -> Result<usize, usize> {
    let name = name.to_lowercase();
    list.binary_search_by(|entry| (**entry).cmp(&name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(name: &str) -> Person {
        Person::Name(name.into())
    }

    #[test]
    fn everybody_is_in_it_once() {
        let mut people = People::default();
        let group = Person::Group("staff".into());
        for person in [
            Person::Player(5),
            name("Kim"),
            group.clone(),
            Person::Player(3),
        ] {
            assert_eq!(people.add(person.clone()), Ok(true));
            assert_eq!(people.add(person), Ok(false));
        }
        assert_eq!(people.add(name("KIM")), Ok(false));
        assert!(people.has_player(3) && people.has_player(5) && !people.has_player(4));
        let all: Vec<_> = people.iter().collect();
        assert_eq!(
            all,
            [Person::Player(3), Person::Player(5), name("kim"), group]
        );
        assert_eq!(people.len(), 4);
    }

    #[test]
    fn an_emptied_list_equals_a_new_one() {
        let mut people = People::default();
        let all = [
            Person::Player(5),
            name("kim"),
            Person::Player(3),
            Person::Group("a".into()),
        ];
        for person in all.clone() {
            assert_eq!(people.add(person), Ok(true));
        }
        for person in all {
            assert!(people.remove(&person) && !people.remove(&person));
        }
        assert!(people.is_empty() && !people.has_others());
        assert_eq!(people, People::default());
    }

    #[test]
    fn a_list_has_a_limit() {
        let mut people = People::default();
        for uuid in 0..MAX_PEOPLE as u128 {
            assert_eq!(people.add(Person::Player(uuid)), Ok(true));
        }
        assert_eq!(people.add(name("kim")), Err(TooManyPeople));
        assert_eq!(people.add(Person::Player(7)), Ok(false));
        assert_eq!(people.len(), MAX_PEOPLE);
    }

    #[test]
    fn a_list_of_people_stays_small() {
        assert!(size_of::<People>() <= 32);
    }
}
