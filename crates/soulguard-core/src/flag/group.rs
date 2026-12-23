//! For whom a flag's value holds.

/// How somebody or something belongs to a region. Whoever is an owner is a member as well.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Standing {
    /// Neither owner nor member.
    Stranger,
    /// A member, but no owner.
    Member,
    /// An owner.
    Owner,
}

/// The region group of a flag: whom of all its value concerns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Group {
    /// Everybody and everything.
    All,
    /// Members, owners among them.
    Members,
    /// Owners.
    Owners,
    /// Whoever is not a member.
    Nonmembers,
    /// Whoever is not an owner.
    Nonowners,
}

impl Group {
    /// All groups in the order they are offered.
    pub const ALL: [Self; 5] = [
        Self::All,
        Self::Members,
        Self::Owners,
        Self::Nonmembers,
        Self::Nonowners,
    ];

    /// As it is typed and shown, in lower case.
    pub const fn name(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Members => "members",
            Self::Owners => "owners",
            Self::Nonmembers => "nonmembers",
            Self::Nonowners => "nonowners",
        }
    }

    /// The group with this name; upper and lower case, `_` and `-` do not matter, as files write
    /// it in capitals and with them.
    pub fn find(name: &str) -> Option<Self> {
        let letters = || name.chars().filter(|c| !matches!(c, '_' | '-'));
        let is = |group: &Self| {
            letters()
                .map(|c| c.to_ascii_lowercase())
                .eq(group.name().chars())
        };
        Self::ALL.into_iter().find(is)
    }

    /// Whether somebody with this standing belongs to it.
    #[inline]
    pub fn holds(self, standing: Standing) -> bool {
        match self {
            Self::All => true,
            Self::Members => standing >= Standing::Member,
            Self::Owners => standing == Standing::Owner,
            Self::Nonmembers => standing == Standing::Stranger,
            Self::Nonowners => standing != Standing::Owner,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_group_holds_for_its_people() {
        use Standing::{Member, Owner, Stranger};
        let who = |group: Group| [Stranger, Member, Owner].map(|standing| group.holds(standing));
        assert_eq!(who(Group::All), [true, true, true]);
        assert_eq!(who(Group::Members), [false, true, true]);
        assert_eq!(who(Group::Owners), [false, false, true]);
        assert_eq!(who(Group::Nonmembers), [true, false, false]);
        assert_eq!(who(Group::Nonowners), [true, true, false]);
    }

    #[test]
    fn names_of_files_and_commands_are_understood() {
        for group in Group::ALL {
            assert_eq!(Group::find(&group.name().to_uppercase()), Some(group));
        }
        assert_eq!(Group::find("NON_MEMBERS"), Some(Group::Nonmembers));
        assert_eq!(Group::find("everybody"), None);
    }
}
