//! What SoulGuard knows about all worlds at one moment.
//!
//! The present [`View`] lies in a [`State`](soulkit_protect::State). A handler reads it once per
//! event and so sees the same regions and settings to the end. A change copies it, which costs
//! next to nothing, and changes the copy.

use std::sync::Arc;

use soulkit::config::Own;
use soulkit_protect::Action;

use crate::blacklist::{Blacklist, Deed, On};
use crate::flag::{FlagSet, Standing};
use crate::rule::{self, Forbidden, movement};
use crate::set::RegionSet;
use crate::settings::{Blocks, Settings};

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
    /// The settings of the whole server, over which each world can have its own.
    pub settings: Arc<Settings>,
    /// Whether anybody has god mode.
    pub has_gods: bool,
    /// Whether an admin has stopped everything with `/stoplag`, until they let it go on or the
    /// server stops.
    pub is_halted: bool,
    /// Whether another plugin hears who comes into regions and leaves them.
    pub has_listeners: bool,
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
    /// What its own file says of them; `None` without one.
    pub own: Option<Arc<Own>>,
    /// The blocks the settings name.
    pub blocks: Arc<Blocks>,
    /// What its blacklist says; `None`: it has none.
    pub blacklist: Option<Arc<Blacklist>>,
    /// Whether an admin has stopped fire here, until they allow it again or the world is unloaded.
    pub is_fire_stopped: bool,
}

/// What wakes the handlers that ask for no [`Action`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Needs {
    /// The flags that are set anywhere.
    pub flags: FlagSet,
    /// What is asked and followed of players who move.
    pub moves: Moves,
    /// Nothing gives experience.
    pub takes_experience: bool,
}

/// What players who move are heard for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Moves {
    /// Steps can be refused.
    pub refuses_steps: bool,
    /// Teleports can be refused.
    pub refuses_teleports: bool,
    /// Something can be different for a player who reaches another place.
    pub follows: bool,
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
            own: None,
            blocks: Arc::default(),
            blacklist: None,
            is_fire_stopped: false,
        }
    }

    /// The setting `use-max-priority-association`: a place belongs only to the regions with the
    /// highest priority it lies in.
    #[inline]
    pub fn max_priority_association(&self) -> bool {
        self.settings.protection.use_max_priority_association
    }

    /// The flags that at least one region sets and no setting has switched off.
    #[inline]
    pub fn used(&self) -> FlagSet {
        let off = self.settings.extra_flags.switched_off.flags();
        self.regions.used().without(off)
    }

    /// Whether something here has a say in this action: a region, a flag of one, or a setting.
    /// If not, whoever hears of it need not listen.
    pub fn asks(&self, action: Action) -> bool {
        let rule = rule::of(action, &self.settings);
        let is_protected =
            || self.regions.protects() && (rule.asks_build || self.used().meets(&rule.flags));
        rule::forbidden(action, self) != Forbidden::Nothing
            || !rule.is_free() && (!self.is_open || is_protected())
    }

    /// Whether other plugins get an answer here to what they ask before they change something.
    pub fn answers(&self) -> bool {
        self.tools_need().is_some() || self.asks(Action::Break)
    }

    /// What a player has to be in one of the regions at a block to change it with editing tools:
    /// the setting `edits-only-inside-regions`.
    pub fn tools_need(&self) -> Option<Standing> {
        let regions = &self.settings.regions;
        regions.edits_only_inside_regions.filter(|_| regions.enable)
    }

    /// What this world needs besides. `has_listeners`: whether other plugins hear who comes and goes.
    pub fn needs(&self, has_listeners: bool) -> Needs {
        // A template alone lies nowhere.
        let flags = if self.regions.protects() {
            self.used()
        } else {
            FlagSet::EMPTY
        };
        let is_heard = self.settings.use_player_move_event;
        let any = |of: &FlagSet| is_heard && flags.meets(of);
        let is_told = is_heard && has_listeners && self.regions.protects();
        let refuses_steps = is_told || any(&movement::REFUSES);
        Needs {
            flags,
            moves: Moves {
                refuses_steps,
                refuses_teleports: refuses_steps || any(&movement::REFUSES_TELEPORTS),
                follows: is_told || any(&movement::CHANGES),
            },
            takes_experience: self.settings.protection.disable_xp_orb_drops,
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

    /// Whether something in one of the worlds has a say in this action.
    pub fn asks(&self, action: Action) -> bool {
        self.worlds().any(|world| world.asks(action))
    }

    /// Whether other plugins get an answer in one of the worlds, see [`World::answers`].
    pub fn answers(&self) -> bool {
        self.worlds().any(World::answers)
    }

    /// Whether something can come of an event because of the blacklist of one of the worlds.
    pub fn blacklists_ask(&self, on: On) -> bool {
        let mut lists = self.worlds().filter_map(|world| world.blacklist.as_ref());
        lists.any(|list| list.asks(on))
    }

    /// Whether players need build permissions in one of the worlds.
    pub fn needs_permits(&self) -> bool {
        let mut settings = self.worlds().map(|world| &world.settings);
        settings.any(|settings| settings.build_permission_nodes.enable)
    }

    /// Whether one of the blacklists does this.
    pub fn blacklists_do(&self, deed: Deed) -> bool {
        let mut lists = self.worlds().filter_map(|world| world.blacklist.as_ref());
        lists.any(|list| list.does(deed))
    }

    /// What all worlds together need besides.
    pub fn needs(&self) -> Needs {
        let worlds = self.worlds().map(|world| world.needs(self.has_listeners));
        worlds.fold(Needs::default(), |all, one| Needs {
            flags: all.flags.union(&one.flags),
            moves: Moves {
                refuses_steps: all.moves.refuses_steps || one.moves.refuses_steps,
                refuses_teleports: all.moves.refuses_teleports || one.moves.refuses_teleports,
                follows: all.moves.follows || one.moves.follows,
            },
            takes_experience: all.takes_experience || one.takes_experience,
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
    fn a_view_asks_what_one_of_its_worlds_asks() {
        // Breaking, leaves, water, and what nobody can forbid.
        let asks = |view: &View| {
            let actions = [
                Action::Break,
                Action::DecayLeaves,
                Action::FlowWater,
                Action::UseWorkstation,
            ];
            actions.map(|action| view.asks(action))
        };
        let nothing = [false; 4];
        let mut view = View::default();
        assert_eq!(asks(&view), nothing);
        view.insert(World::closed(KEY, "world"));
        assert_eq!(asks(&view), [true, true, false, false]);
        let old = view.clone();
        let world = view.world_mut(KEY).unwrap();
        world.is_open = true;
        assert_eq!(asks(&view), nothing);
        let mut settings = Settings::default();
        settings.dynamics.disable_leaf_decay = true;
        view.world_mut(KEY).unwrap().settings = Arc::new(settings);
        assert_eq!(asks(&view), [false, true, false, false]);
        view.world_mut(KEY).unwrap().settings = Arc::default();

        // A template alone protects nothing.
        let mut template = Region::new(RegionId::parse("template").unwrap(), Shape::Nowhere);
        let deny = Value::State(State::Deny);
        assert!(template.flags.set(flag::LEAF_DECAY, deny));
        view.world_mut(KEY)
            .unwrap()
            .regions
            .insert(template)
            .unwrap();
        assert_eq!(asks(&view), nothing);
        assert!(old.world(KEY).unwrap().regions.is_empty());

        let global = Region::new(RegionId::global(), Shape::Nowhere);
        view.world_mut(KEY).unwrap().regions.insert(global).unwrap();
        assert_eq!(asks(&view), [true, true, false, false]);
    }

    #[test]
    fn players_are_followed_for_others_only_where_there_are_regions() {
        let mut world = World::closed(KEY, "world");
        world.is_open = true;
        assert_eq!(world.needs(true).moves, Moves::default());
        let global = Region::new(RegionId::global(), Shape::Nowhere);
        world.regions.insert(global).unwrap();
        let all = Moves {
            refuses_steps: true,
            refuses_teleports: true,
            follows: true,
        };
        assert_eq!(world.needs(true).moves, all);
        assert_eq!(world.needs(false).moves, Moves::default());
    }
}
