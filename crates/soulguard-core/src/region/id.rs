//! Names of regions.

use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// Characters of a name.
pub const MAX_ID: usize = 255;

const GLOBAL: &str = "__global__";

/// The name of a region: ASCII letters, digits and `_ , ' - + /`. It keeps upper and lower case
/// as somebody wrote it, but they make no difference between two names.
#[derive(Clone)]
pub struct RegionId(Arc<str>);

/// Why a text is no name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WrongId {
    /// There is nothing.
    Empty,
    /// It has more than [`MAX_ID`] characters.
    TooLong,
    /// This character may not be in it.
    Character(char),
}

impl RegionId {
    /// Reads a name, also that of the region for the whole world.
    pub fn parse(text: &str) -> Result<Self, WrongId> {
        let is_wrong = |c: &char| !c.is_ascii_alphanumeric() && !"_,'-+/".contains(*c);
        if text.is_empty() {
            Err(WrongId::Empty)
        } else if let Some(wrong) = text.chars().find(is_wrong) {
            Err(WrongId::Character(wrong))
        } else if text.len() > MAX_ID {
            Err(WrongId::TooLong)
        } else {
            Ok(Self(text.into()))
        }
    }

    /// The name of the region that is the whole world.
    pub fn global() -> Self {
        Self(GLOBAL.into())
    }

    /// Whether it is the name of the region that is the whole world.
    pub fn is_global(&self) -> bool {
        self.0.eq_ignore_ascii_case(GLOBAL)
    }

    /// As it was written.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    fn lower(&self) -> impl Iterator<Item = u8> {
        self.0.bytes().map(|c| c.to_ascii_lowercase())
    }
}

impl PartialEq for RegionId {
    fn eq(&self, other: &Self) -> bool {
        self.0.eq_ignore_ascii_case(&other.0)
    }
}

impl Eq for RegionId {}

impl Hash for RegionId {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.lower().for_each(|c| state.write_u8(c));
        state.write_u8(0);
    }
}

/// By the alphabet.
impl Ord for RegionId {
    fn cmp(&self, other: &Self) -> Ordering {
        self.lower().cmp(other.lower())
    }
}

impl PartialOrd for RegionId {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for RegionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(&self.0)
    }
}

impl fmt::Debug for RegionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, f)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn only_the_documented_characters_make_a_name() {
        let wrong = |text: &str| RegionId::parse(text).err();
        assert_eq!(wrong("Kim's_1+2,a-b/c"), None);
        assert_eq!(wrong("12"), None);
        assert_eq!(wrong(""), Some(WrongId::Empty));
        assert_eq!(wrong("a b"), Some(WrongId::Character(' ')));
        assert_eq!(wrong("ö"), Some(WrongId::Character('ö')));
        assert_eq!(wrong(&"a".repeat(MAX_ID)), None);
        assert_eq!(wrong(&"a".repeat(MAX_ID + 1)), Some(WrongId::TooLong));
    }

    #[test]
    fn upper_and_lower_case_make_no_difference() {
        let id = |text| RegionId::parse(text).unwrap();
        assert_eq!(id("Town"), id("tOWN"));
        assert_eq!(id("Town").as_str(), "Town");
        assert_eq!(HashSet::from([id("Town"), id("town")]).len(), 1);
        assert!(id("alpha") < id("Beta") && id("Beta") < id("gamma"));
        assert!(id("__GLOBAL__").is_global() && !id("global").is_global());
    }
}
