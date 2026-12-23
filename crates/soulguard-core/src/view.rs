//! What SoulGuard knows about all worlds at one moment.
//!
//! The present [`View`] lies in a [`State`](soulkit_protect::State). A handler reads it once per
//! event and so sees the same regions and settings to the end. A change copies it, which costs
//! next to nothing, and changes the copy.

use std::sync::Arc;

use crate::flag::FlagSet;
use crate::set::RegionSet;
use crate::settings::Settings;

/// The server's number for a loaded world. An unloaded world's index is used again, with another
/// generation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WorldKey {
    /// The index, a small number.
    pub index: u32,
    /// Which of the worlds with this index is meant.
    pub generation: u32,
}

/// All worlds, each with its regions and settings.
#[derive(Clone, Debug, Default)]
pub struct View {
    /// By index.
    worlds: Vec<Option<Arc<World>>>,
}

/// A world with its regions and what is set for it.
#[derive(Clone, Debug)]
pub struct World {
    /// Its number at the server.
    pub key: WorldKey,
    /// Its name in commands, permissions and files.
    pub name: Arc<str>,
    /// Its regions.
    pub regions: RegionSet,
    /// Whether the regions are known. As long as they are not, everything that a region could
    /// forbid is refused.
    pub is_open: bool,
    /// Its settings; worlds without a difference share those of the server.
    pub settings: Arc<Settings>,
}

/// What wakes handlers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Needs {
    /// Something is protected: there is a region with a place, one for a whole world, or a world
    /// that is not open.
    pub protection: bool,
    /// The flags that are set anywhere.
    pub flags: FlagSet,
}

impl World {
    /// A world whose regions are not known yet.
    pub fn closed(key: WorldKey, name: impl Into<Arc<str>>) -> Self {
        Self {
            key,
            name: name.into(),
            regions: RegionSet::default(),
            is_open: false,
            settings: Arc::default(),
        }
    }

    /// The setting `use-max-priority-association`: a place belongs only to the regions with the
    /// highest priority it lies in.
    #[inline]
    pub fn max_priority_association(&self) -> bool {
        self.settings.protection.use_max_priority_association
    }

    /// What this world needs.
    pub fn needs(&self) -> Needs {
        Needs {
            protection: !self.is_open || self.regions.protects(),
            flags: *self.regions.used(),
        }
    }
}

impl View {
    /// The world with this number.
    #[inline]
    pub fn world(&self, key: WorldKey) -> Option<&World> {
        let world = self.worlds.get(key.index as usize)?.as_deref()?;
        (world.key == key).then_some(world)
    }

    /// The same to change it. Views that share it do not see the change.
    pub fn world_mut(&mut self, key: WorldKey) -> Option<&mut World> {
        let world = self.worlds.get_mut(key.index as usize)?.as_mut()?;
        (world.key == key).then(|| Arc::make_mut(world))
    }

    /// Puts a world in, in place of any other with its index.
    pub fn insert(&mut self, world: World) {
        let index = world.key.index as usize;
        if index >= self.worlds.len() {
            self.worlds.resize(index + 1, None);
        }
        self.worlds[index] = Some(Arc::new(world));
    }

    /// Takes a world out; nothing happens if another one has its index by now.
    pub fn remove(&mut self, key: WorldKey) {
        if self.world(key).is_some() {
            self.worlds[key.index as usize] = None;
        }
    }

    /// All worlds.
    pub fn worlds(&self) -> impl Iterator<Item = &World> {
        self.worlds.iter().filter_map(Option::as_deref)
    }

    /// The world with this name; upper and lower case do not matter.
    pub fn find(&self, name: &str) -> Option<&World> {
        let mut worlds = self.worlds();
        worlds.find(|world| world.name.eq_ignore_ascii_case(name))
    }

    /// What all worlds together need.
    pub fn needs(&self) -> Needs {
        let worlds = self.worlds().map(World::needs);
        worlds.fold(Needs::default(), |all, one| Needs {
            protection: all.protection || one.protection,
            flags: all.flags.union(&one.flags),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flag::{self, State, Value};
    use crate::region::{Region, RegionId, Shape};

    const KEY: WorldKey = WorldKey {
        index: 2,
        generation: 1,
    };

    #[test]
    fn a_world_is_found_only_by_its_own_generation() {
        let mut view = View::default();
        view.insert(World::closed(KEY, "world"));
        let next = WorldKey {
            generation: 2,
            ..KEY
        };
        assert!(view.world(KEY).is_some() && view.find("World").is_some());
        assert!(view.world(next).is_none() && view.world_mut(next).is_none());
        view.remove(next);
        assert_eq!(view.worlds().count(), 1);
        view.remove(KEY);
        assert_eq!(view.worlds().count(), 0);
    }

    #[test]
    fn a_view_needs_what_its_worlds_need() {
        let mut view = View::default();
        assert_eq!(view.needs(), Needs::default());
        view.insert(World::closed(KEY, "world"));
        assert!(view.needs().protection);
        let old = view.clone();
        let world = view.world_mut(KEY).unwrap();
        world.is_open = true;
        assert_eq!(view.needs(), Needs::default());

        // A template alone protects nothing.
        let mut template = Region::new(RegionId::parse("template").unwrap(), Shape::Nowhere);
        let deny = Value::State(State::Deny);
        assert!(template.flags.set(flag::LEAF_DECAY, deny));
        view.world_mut(KEY)
            .unwrap()
            .regions
            .insert(template)
            .unwrap();
        let needs = view.needs();
        assert!(!needs.protection && needs.flags.has(flag::LEAF_DECAY));
        assert!(old.world(KEY).unwrap().regions.is_empty());

        let global = Region::new(RegionId::global(), Shape::Nowhere);
        view.world_mut(KEY).unwrap().regions.insert(global).unwrap();
        assert!(view.needs().protection);
    }
}
