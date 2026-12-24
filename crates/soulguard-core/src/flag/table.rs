//! The flags of one region.

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use super::{Flag, FlagSet, Group, State, Value};

/// The flags of one region with their groups. A copy shares the content until one of them
/// changes; without flags it needs no memory.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Flags(Option<Arc<Table>>);

#[derive(Clone, Debug, Default, PartialEq)]
struct Table {
    /// Has a value of any kind.
    set: FlagSet,
    /// Has the value deny.
    deny: FlagSet,
    /// Holds not for everybody.
    grouped: FlagSet,
    /// Groups that were given, also for flags without a value; ascending.
    groups: Box<[(Flag, Group)]>,
    /// Values that are no state; ascending.
    values: Box<[(Flag, Value)]>,
    unread: Box<[Unread]>,
}

/// Something of a file that is kept as it stands there, because this version does not know it or
/// cannot use its value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unread {
    /// Its name in the file.
    pub key: Arc<str>,
    /// Everything it says, as the file writes it.
    pub text: Arc<str>,
}

impl Flags {
    /// Whether there is nothing at all, not even something unread.
    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.0.is_none()
    }

    /// The flags that have a value.
    #[inline]
    pub fn all(&self) -> FlagSet {
        self.0.as_ref().map_or(FlagSet::EMPTY, |table| table.set)
    }

    /// Whether the flag has a value.
    #[inline]
    pub fn has(&self, flag: Flag) -> bool {
        self.0.as_ref().is_some_and(|table| table.set.has(flag))
    }

    /// Whether one of these flags has a value.
    #[inline]
    pub fn has_any(&self, flags: &FlagSet) -> bool {
        self.0.as_ref().is_some_and(|table| table.set.meets(flags))
    }

    /// The value of a state flag.
    #[inline]
    pub fn state(&self, flag: Flag) -> Option<State> {
        let table = self.0.as_ref().filter(|table| table.set.has(flag))?;
        if table.deny.has(flag) {
            Some(State::Deny)
        } else {
            (flag.kind() == super::Kind::State).then_some(State::Allow)
        }
    }

    /// The value of any flag.
    pub fn get(&self, flag: Flag) -> Option<Value> {
        self.state(flag)
            .map(Value::State)
            .or_else(|| self.value(flag).cloned())
    }

    /// The value of a flag that is no state.
    pub fn value(&self, flag: Flag) -> Option<&Value> {
        let table = self.0.as_ref()?;
        find(&table.values, flag)
    }

    /// Whether the flag's value holds not for everybody. Says nothing about a flag without one.
    #[inline]
    pub fn is_grouped(&self, flag: Flag) -> bool {
        self.0.as_ref().is_some_and(|table| table.grouped.has(flag))
    }

    /// For whom the flag's value holds or would hold.
    pub fn group(&self, flag: Flag) -> Group {
        self.own_group(flag).unwrap_or_else(|| flag.group())
    }

    /// The group somebody gave the flag.
    pub fn own_group(&self, flag: Flag) -> Option<Group> {
        find(&self.0.as_ref()?.groups, flag).copied()
    }

    /// Gives a flag a value and keeps its group. `false`, and nothing changes, if the value is of
    /// another kind.
    #[must_use]
    pub fn set(&mut self, flag: Flag, value: Value) -> bool {
        if !value.is(flag.kind()) {
            return false;
        }
        self.edit(|table| {
            table.set.put(flag, true);
            table.deny.put(flag, value == Value::State(State::Deny));
            let other = (!matches!(value, Value::State(_))).then_some(value);
            put(&mut table.values, flag, other);
            table.regroup(flag);
            table.forget(|key| flag.is_key(key));
        });
        true
    }

    /// Gives a flag a group, also one without a value; `None` for the flag's usual one. `false`,
    /// and nothing changes, if the flag has no groups.
    #[must_use]
    pub fn set_group(&mut self, flag: Flag, group: Option<Group>) -> bool {
        if flag == super::NONPLAYER_PROTECTION_DOMAINS || flag == super::CHUNK_UNLOAD {
            return false;
        }
        self.edit(|table| {
            put(
                &mut table.groups,
                flag,
                group.filter(|&group| group != flag.group()),
            );
            table.regroup(flag);
            table.forget(|key| flag.is_group_key(key));
        });
        true
    }

    /// Takes a flag's value and group away, also what of them could not be read.
    pub fn remove(&mut self, flag: Flag) {
        self.edit(|table| {
            table.set.put(flag, false);
            table.deny.put(flag, false);
            put(&mut table.values, flag, None);
            put(&mut table.groups, flag, None);
            table.regroup(flag);
            table.forget(|key| flag.is_key(key));
            table.forget(|key| flag.is_group_key(key));
        });
    }

    /// The flags that have a value or a group of their own.
    pub(crate) fn told(&self) -> FlagSet {
        let groups = self.0.iter().flat_map(|table| &table.groups);
        self.all().union(&groups.map(|entry| entry.0).collect())
    }

    /// What copies of the same flags have in common as long as none of them changes.
    pub(crate) fn address(&self) -> usize {
        self.0.as_ref().map_or(0, |table| Arc::as_ptr(table).addr())
    }

    /// What a file has that could not be used, in its order. Whatever somebody sets afterwards
    /// takes its place.
    pub fn unread(&self) -> &[Unread] {
        self.0.as_ref().map_or(&[], |table| &table.unread)
    }

    /// Replaces what is kept unread.
    pub fn set_unread(&mut self, unread: Vec<Unread>) {
        self.edit(|table| table.unread = unread.into());
    }

    /// A hash that equal flags have in common.
    pub(crate) fn hash_roughly(&self, state: &mut impl Hasher) {
        let Some(table) = &self.0 else { return };
        (table.set, table.deny, &table.groups).hash(state);
        for (_, value) in &table.values {
            match value {
                Value::Text(text) => text.hash(state),
                Value::Whole(number) => number.hash(state),
                Value::List(list) => list.hash(state),
                // Rarely the only difference.
                _ => {}
            }
        }
    }

    fn edit(&mut self, change: impl FnOnce(&mut Table)) {
        let table = Arc::make_mut(self.0.get_or_insert_default());
        change(table);
        if *table == Table::default() {
            self.0 = None;
        }
    }
}

impl Table {
    fn regroup(&mut self, flag: Flag) {
        let group = find(&self.groups, flag).copied();
        let is_grouped = group.unwrap_or_else(|| flag.group()) != Group::All;
        self.grouped.put(flag, is_grouped && self.set.has(flag));
    }

    /// Drops what could not be read under such a name.
    fn forget(&mut self, is_it: impl Fn(&str) -> bool) {
        if self.unread.iter().any(|entry| is_it(&entry.key)) {
            let unread = std::mem::take(&mut self.unread).into_vec();
            let others = unread.into_iter().filter(|entry| !is_it(&entry.key));
            self.unread = others.collect();
        }
    }
}

impl Flag {
    /// Whether a file means the value of this flag by this key.
    pub(crate) fn is_key(self, key: &str) -> bool {
        key.eq_ignore_ascii_case(self.name())
    }

    /// Whether a file means the group of this flag by this key.
    pub(crate) fn is_group_key(self, key: &str) -> bool {
        key.strip_suffix("-group")
            .is_some_and(|name| self.is_key(name))
    }
}

fn find<T>(list: &[(Flag, T)], flag: Flag) -> Option<&T> {
    let index = list.binary_search_by_key(&flag, |entry| entry.0).ok()?;
    list.get(index).map(|entry| &entry.1)
}

/// Puts a value into an ascending list, replaces it or takes it out.
fn put<T>(list: &mut Box<[(Flag, T)]>, flag: Flag, value: Option<T>) {
    let mut entries = std::mem::take(list).into_vec();
    let place = entries.binary_search_by_key(&flag, |entry| entry.0);
    match (place, value) {
        (Ok(index), Some(value)) => entries[index].1 = value,
        (Ok(index), None) => drop(entries.remove(index)),
        (Err(index), Some(value)) => entries.insert(index, (flag, value)),
        (Err(_), None) => {}
    }
    *list = entries.into();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flag::{BUILD, ENTRY, GREETING, NONPLAYER_PROTECTION_DOMAINS, PVP};

    fn text(text: &str) -> Value {
        Value::Text(text.into())
    }

    #[test]
    fn a_flag_has_the_last_value_it_got() {
        let mut flags = Flags::default();
        assert!(flags.set(BUILD, Value::State(State::Deny)));
        assert!(flags.set(GREETING, text("Hi")) && flags.set(GREETING, text("")));
        assert!(!flags.set(BUILD, text("deny")));
        assert_eq!(flags.state(BUILD), Some(State::Deny));
        assert!(flags.set(BUILD, Value::State(State::Allow)));
        assert_eq!(flags.get(BUILD), Some(Value::State(State::Allow)));
        assert_eq!(flags.get(GREETING), Some(text("")));
        assert_eq!((flags.state(GREETING), flags.get(PVP)), (None, None));
        assert_eq!(flags.all(), FlagSet::of(&[GREETING, BUILD]));
    }

    #[test]
    fn a_group_waits_for_its_value_and_goes_with_it() {
        let mut flags = Flags::default();
        assert!(flags.set_group(PVP, Some(Group::Members)));
        assert!(!flags.has(PVP) && !flags.is_grouped(PVP));
        assert!(flags.set(PVP, Value::State(State::Deny)));
        assert!(flags.is_grouped(PVP));
        assert_eq!(flags.group(PVP), Group::Members);
        flags.remove(PVP);
        assert!(flags.is_empty());
        assert_eq!(flags.group(PVP), Group::All);
    }

    #[test]
    fn the_usual_group_is_known_without_being_given() {
        let mut flags = Flags::default();
        assert!(flags.set(ENTRY, Value::State(State::Deny)));
        assert!(flags.is_grouped(ENTRY));
        assert_eq!(
            (flags.group(ENTRY), flags.own_group(ENTRY)),
            (Group::Nonmembers, None)
        );
        assert!(flags.set_group(ENTRY, Some(Group::All)));
        assert!(!flags.is_grouped(ENTRY));
        assert!(!flags.set_group(NONPLAYER_PROTECTION_DOMAINS, Some(Group::All)));
    }

    #[test]
    fn copies_do_not_see_later_changes() {
        let mut flags = Flags::default();
        assert!(flags.set(BUILD, Value::State(State::Deny)));
        let copy = flags.clone();
        flags.remove(BUILD);
        assert!(copy.has(BUILD) && !flags.has(BUILD));
    }

    #[test]
    fn what_is_unread_stays() {
        let mut flags = Flags::default();
        let unread = Unread {
            key: "fly".into(),
            text: "allow".into(),
        };
        flags.set_unread(vec![unread.clone()]);
        flags.remove(BUILD);
        assert_eq!(flags.unread(), [unread]);
        assert!(!flags.is_empty() && flags.all().is_empty());
    }

    #[test]
    fn what_somebody_sets_replaces_what_was_unread() {
        let entry = |key: &str| Unread {
            key: key.into(),
            text: "many".into(),
        };
        let mut flags = Flags::default();
        flags.set_unread(["pvp", "PvP-group", "worth"].map(entry).into());
        let mut removed = flags.clone();
        assert!(flags.set(PVP, Value::State(State::Deny)));
        assert_eq!(flags.unread(), ["PvP-group", "worth"].map(entry));
        assert!(flags.set_group(PVP, Some(Group::Members)));
        assert_eq!(flags.unread(), [entry("worth")]);
        removed.remove(PVP);
        assert_eq!(removed.unread(), [entry("worth")]);
    }
}
