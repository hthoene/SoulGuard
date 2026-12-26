//! Making, changing and removing regions, many of them as one.

use std::collections::BTreeMap;

use soulkit_api::sdk::Ctx;
use soulkit_api::{Fault, Function, Shape, Stored, Version, Versions, record, words};

use crate::SOULGUARD;
use crate::region::Person;

/// How many changes one call can have.
pub const MOST_CHANGES: usize = 1000;

words! {
    /// What a change does with its region.
    pub enum Act {
        /// Makes it.
        Make = "make",
        /// Changes what is given and leaves the rest. `__global__` is made if it is not there.
        Set = "set",
        /// Removes it.
        Remove = "remove",
    }
}

words! {
    /// What happens if a region that is to be made is there already.
    pub enum IfExists {
        /// The whole call is refused with `exists`.
        Refuse = "refuse",
        /// It stays as it is.
        Keep = "keep",
        /// The new one takes its place. Only the name and the children stay.
        Replace = "replace",
    }
}

words! {
    /// What happens to the children of a region that is removed.
    pub enum Children {
        /// They are removed as well, and their children too.
        Remove = "remove",
        /// They stay, without a parent.
        Keep = "keep",
    }
}

record! {
    /// One change of a region. [`Change::make`], [`Change::set`] and [`Change::remove`] begin one.
    #[non_exhaustive]
    pub struct Change {
        /// The name of the region: letters, digits and `_ , ' - + /`, at most 255.
        name: String,
        /// What to do. `remove` takes only `children` besides.
        r#do: Act,
        /// With `make`: what happens if the region is there already.
        if_exists: IfExists = IfExists::Refuse,
        /// Its blocks, in the world of the call. `null` for none: a template, from which other regions
        /// inherit. `make` without it makes one, too.
        area: Option<Option<Shape>>,
        /// Its rank.
        priority: Option<i32>,
        /// The name of its parent, which another change of the same call may make; `null` for none.
        parent: Option<Option<String>>,
        /// Values of flags as players type them; `null` takes a flag and its group away.
        flags: BTreeMap<String, Option<String>> = BTreeMap::new(),
        /// For whom flags hold: `all`, `members`, `owners`, `nonmembers` or `nonowners`; `null` for the
        /// usual of the flag. They count after the values.
        groups: BTreeMap<String, Option<String>> = BTreeMap::new(),
        /// All its owners, in place of those it had.
        owners: Option<Vec<Person>>,
        /// All its members, in place of those it had.
        members: Option<Vec<Person>>,
        /// Who is no owner any more. Whoever is none does not matter.
        remove_owners: Vec<Person> = Vec::new(),
        /// Who becomes an owner. Whoever is one does not matter.
        add_owners: Vec<Person> = Vec::new(),
        /// Who is no member any more.
        remove_members: Vec<Person> = Vec::new(),
        /// Who becomes a member.
        add_members: Vec<Person> = Vec::new(),
        /// With `remove`: what happens to its children. Missing: a region with children is not removed,
        /// and the call is refused with `has-children`.
        children: Option<Children>,
        /// What the caller has seen: versions of values of this region, by their names, as `region.get`
        /// gives them; `none` for what was not there. If one is another by now, the whole call is refused
        /// with `conflict`. Values that are not named here are not compared.
        expects: Versions = Versions::new(),
    }
}

impl Change {
    fn new(name: impl Into<String>, r#do: Act) -> Self {
        Self {
            name: name.into(),
            r#do,
            if_exists: IfExists::Refuse,
            area: None,
            priority: None,
            parent: None,
            flags: BTreeMap::new(),
            groups: BTreeMap::new(),
            owners: None,
            members: None,
            remove_owners: Vec::new(),
            add_owners: Vec::new(),
            remove_members: Vec::new(),
            add_members: Vec::new(),
            children: None,
            expects: Versions::new(),
        }
    }

    /// Makes a region; without an [`area`](Self::area) it is a template.
    pub fn make(name: impl Into<String>) -> Self {
        Self::new(name, Act::Make)
    }

    /// Changes a region.
    pub fn set(name: impl Into<String>) -> Self {
        Self::new(name, Act::Set)
    }

    /// Removes a region. If it has children, say what happens to [them](Self::children).
    pub fn remove(name: impl Into<String>) -> Self {
        Self::new(name, Act::Remove)
    }

    /// If it is there already.
    #[must_use]
    pub fn if_exists(self, if_exists: IfExists) -> Self {
        Self { if_exists, ..self }
    }

    /// Its blocks.
    #[must_use]
    pub fn area(self, area: Shape) -> Self {
        let area = Some(Some(area));
        Self { area, ..self }
    }

    /// Its rank.
    #[must_use]
    pub fn priority(self, priority: i32) -> Self {
        let priority = Some(priority);
        Self { priority, ..self }
    }

    /// Its parent.
    #[must_use]
    pub fn parent(self, name: impl Into<String>) -> Self {
        let parent = Some(Some(name.into()));
        Self { parent, ..self }
    }

    /// It has no parent any more.
    #[must_use]
    pub fn no_parent(self) -> Self {
        let parent = Some(None);
        Self { parent, ..self }
    }

    /// The value of a flag, as players type it.
    #[must_use]
    pub fn flag(mut self, flag: impl Into<String>, value: impl Into<String>) -> Self {
        self.flags.insert(flag.into(), Some(value.into()));
        self
    }

    /// Takes a flag away.
    #[must_use]
    pub fn no_flag(mut self, flag: impl Into<String>) -> Self {
        self.flags.insert(flag.into(), None);
        self
    }

    /// For whom a flag holds: `members`, `nonmembers` and so on.
    #[must_use]
    pub fn group(mut self, flag: impl Into<String>, group: impl Into<String>) -> Self {
        self.groups.insert(flag.into(), Some(group.into()));
        self
    }

    /// One more owner.
    #[must_use]
    pub fn add_owner(mut self, who: impl Into<Person>) -> Self {
        self.add_owners.push(who.into());
        self
    }

    /// One more member.
    #[must_use]
    pub fn add_member(mut self, who: impl Into<Person>) -> Self {
        self.add_members.push(who.into());
        self
    }

    /// One owner less.
    #[must_use]
    pub fn remove_owner(mut self, who: impl Into<Person>) -> Self {
        self.remove_owners.push(who.into());
        self
    }

    /// One member less.
    #[must_use]
    pub fn remove_member(mut self, who: impl Into<Person>) -> Self {
        self.remove_members.push(who.into());
        self
    }

    /// What happens to its children.
    #[must_use]
    pub fn children(self, children: Children) -> Self {
        let children = Some(children);
        Self { children, ..self }
    }

    /// Only if this value, `flags.pvp`, still has the version the caller has seen.
    #[must_use]
    pub fn expect(mut self, field: impl Into<String>, version: Version) -> Self {
        self.expects.insert(field.into(), version);
        self
    }
}

record! {
    /// Changes of the regions of a world. All of them count, or none.
    pub struct Changes {
        /// The id of the world, `minecraft:overworld`.
        world: String,
        /// Up to 1000, made one after the other. Only parents count at the end.
        changes: Vec<Change>,
        /// Whether the answer has the versions of what was changed.
        versions: bool = false,
    }
}

impl Changes {
    /// These changes.
    pub fn of(world: impl Into<String>, changes: Vec<Change>) -> Self {
        Self {
            world: world.into(),
            changes,
            versions: false,
        }
    }

    /// With the new versions in the answer.
    #[must_use]
    pub fn with_versions(self) -> Self {
        Self {
            versions: true,
            ..self
        }
    }
}

record! {
    /// A region as somebody has seen it.
    pub struct Seen {
        /// The name of the region.
        name: String,
        /// Versions of its values, by their names, `flags.pvp`.
        versions: Versions,
    }
}

record! {
    /// What the changes have done.
    #[non_exhaustive]
    pub struct Changed {
        /// How many regions are new, different or gone. With 0 everything was so already.
        changed: u32,
        /// If versions were asked for: for each change, in the same order, its region with the versions
        /// of what the change names, as they are after the call. Of a region that was made or removed
        /// all of them. If they are more than about 512 KiB, the last ones are missing.
        regions: Option<Vec<Seen>>,
    }
}

impl Changed {
    /// So many regions.
    pub const fn new(changed: u32) -> Self {
        Self {
            changed,
            regions: None,
        }
    }
}

/// Changes regions; [`change`] calls it.
pub const CHANGE: Function<Changes, Changed> = Function::change(
    "regions.change",
    "Makes, changes and removes regions, all or nothing. It counts at once, and the file follows \
     some seconds later. A refusal says in `index` which change it is about, from 0 on, and in `field` \
     which of its fields.",
);

record! {
    /// Regions of which somebody wants to know whether they are on the disk.
    pub struct Unsure {
        /// The id of the world.
        world: String,
        /// Up to 1000, each with the versions that are meant, as `regions.change` has answered them. Empty for
        /// the whole world alone.
        regions: Vec<Seen>,
    }
}

record! {
    /// What is on the disk.
    #[non_exhaustive]
    pub struct Kept {
        /// Whether everything in this world is on the disk.
        all: bool,
        /// Why the last attempt to write the file has failed. Missing: it has not.
        text: Option<String>,
        /// For each of the regions, in the same order, what has become of those versions.
        regions: Vec<Stored> = Vec::new(),
    }
}

impl Kept {
    /// For a world whose file has everything, or not.
    pub const fn new(all: bool, text: Option<String>, regions: Vec<Stored>) -> Self {
        Self { all, text, regions }
    }
}

/// Whether changes are on the disk; [`SAVED`](crate::SAVED) tells when it is worth asking.
pub const ARE_SAVED: Function<Unsure, Kept> = Function::restricted(
    "regions.saved",
    "Whether values are on the disk, by their versions. It waits for nothing, and knows it after \
     SoulGuard was loaded anew or the server has crashed as well.",
);

/// Changes regions of a world, all or nothing, and answers how many are different now.
pub fn change(ctx: &Ctx<'_>, world: &str, changes: Vec<Change>) -> Result<u32, Fault> {
    let changed = SOULGUARD.call(ctx, &CHANGE, Changes::of(world, changes))?;
    Ok(changed.changed)
}
