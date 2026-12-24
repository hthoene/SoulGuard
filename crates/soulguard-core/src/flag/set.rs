//! Compact sets of flags.

use super::Flag;

const WORDS: usize = 4;

/// A set of flags, one bit for each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FlagSet([u64; WORDS]);

impl FlagSet {
    /// How many flags there can be.
    pub const CAPACITY: usize = WORDS * 64;
    /// No flag.
    pub const EMPTY: Self = Self([0; WORDS]);

    /// These flags.
    pub const fn of(flags: &[Flag]) -> Self {
        let mut set = Self::EMPTY;
        let mut i = 0;
        while i < flags.len() {
            set = set.with(flags[i]);
            i += 1;
        }
        set
    }

    /// The same with one more flag.
    #[must_use]
    pub const fn with(mut self, flag: Flag) -> Self {
        let number = flag.number();
        self.0[number / 64] |= 1 << (number % 64);
        self
    }

    /// Adds a flag or takes it out.
    pub const fn put(&mut self, flag: Flag, is_in: bool) {
        let number = flag.number();
        let bit = 1 << (number % 64);
        if is_in {
            self.0[number / 64] |= bit;
        } else {
            self.0[number / 64] &= !bit;
        }
    }

    /// Whether the flag is in it.
    #[inline]
    pub const fn has(&self, flag: Flag) -> bool {
        let number = flag.number();
        self.0[number / 64] >> (number % 64) & 1 == 1
    }

    /// Whether there is none in it.
    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.0[0] | self.0[1] | self.0[2] | self.0[3] == 0
    }

    /// Whether both have a flag in common.
    #[inline]
    pub const fn meets(&self, other: &Self) -> bool {
        self.0[0] & other.0[0]
            | self.0[1] & other.0[1]
            | self.0[2] & other.0[2]
            | self.0[3] & other.0[3]
            != 0
    }

    /// The flags of both.
    #[must_use]
    pub const fn union(&self, other: &Self) -> Self {
        Self([
            self.0[0] | other.0[0],
            self.0[1] | other.0[1],
            self.0[2] | other.0[2],
            self.0[3] | other.0[3],
        ])
    }

    /// Its flags that are not in the other one.
    #[inline]
    #[must_use]
    pub const fn without(&self, other: &Self) -> Self {
        Self([
            self.0[0] & !other.0[0],
            self.0[1] & !other.0[1],
            self.0[2] & !other.0[2],
            self.0[3] & !other.0[3],
        ])
    }

    /// Its flags in the order of the list.
    pub fn iter(&self) -> impl Iterator<Item = Flag> + use<> {
        let words = self.0.into_iter().enumerate();
        words.flat_map(|(at, mut word)| {
            std::iter::from_fn(move || {
                let bit = (word != 0).then(|| word.trailing_zeros() as usize)?;
                word &= word - 1;
                Some(Flag::numbered(at * 64 + bit))
            })
        })
    }
}

impl FromIterator<Flag> for FlagSet {
    fn from_iter<I: IntoIterator<Item = Flag>>(flags: I) -> Self {
        flags.into_iter().fold(Self::EMPTY, Self::with)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flag;

    #[test]
    fn a_set_has_what_was_put_in() {
        let mut set = FlagSet::of(&[flag::BUILD, flag::RECEIVE_CHAT]);
        assert!(set.has(flag::BUILD) && set.has(flag::RECEIVE_CHAT) && !set.has(flag::USE));
        assert!(set.meets(&FlagSet::of(&[flag::RECEIVE_CHAT])));
        assert!(!set.meets(&FlagSet::of(&[flag::USE])));
        let other = FlagSet::of(&[flag::BUILD, flag::USE]);
        assert_eq!(set.without(&other), FlagSet::of(&[flag::RECEIVE_CHAT]));
        set.put(flag::BUILD, false);
        assert_eq!(set.iter().collect::<Vec<_>>(), [flag::RECEIVE_CHAT]);
        set.put(flag::RECEIVE_CHAT, false);
        assert!(set.is_empty());
        assert!(Flag::ours().collect::<FlagSet>().iter().eq(Flag::ours()));
    }
}
