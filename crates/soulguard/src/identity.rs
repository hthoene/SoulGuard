//! Names and groups of players, as regions name them as members.

use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use soulguard_core::decide::Identity;
use soulguard_core::flag::{Entries, Glide};
use soulguard_core::permits::Answers;
use soulguard_core::types::{Index, Types};
use soulguard_core::view::WorldKey;
use soulkit_protect_server::Kept;
use soulkit_server::sdk::{Key, Result, Uuid, scheduler, services};

use crate::bypass::Chosen;
use crate::entering::Numbers;
use crate::passing::Passed;
use crate::plugin::SoulGuard;
use crate::source::Server;

/// Knows the players online, and the groups of everybody. Copies share it.
#[derive(Clone)]
pub struct Known(Arc<Shared>);

struct Shared {
    kept: Kept<SoulGuard>,
    /// The types of blocks and beings that lists of flags can name.
    types: OnceLock<Arc<Index>>,
    /// Counts the changes of groups, so that older ones do not count any more.
    changes: AtomicU64,
}

/// What is remembered of a player as long as they are online.
#[derive(Debug, Default)]
pub struct Own {
    /// Their groups in lower case, and at which change they were read.
    groups: Mutex<Option<(u64, Arc<[String]>)>>,
    /// Whether they pass regions.
    pub bypass: Chosen,
    /// How many regions they own, and in which state of which world that was counted.
    owned: Mutex<Option<(Counted, usize)>>,
    /// Which build permissions they have.
    pub permits: Answers,
    /// What placeholders say about them, for the flags that ask for a level.
    pub numbers: Numbers,
    /// What extra flags do to them on the way and inside.
    pub passed: Passed,
    /// God mode, until they leave.
    is_god: AtomicBool,
    /// What regions say about gliding where they are: the place in [`Glide::ALL`] and one more, or 0.
    glides: AtomicU8,
    /// Whether a region keeps them from being pushed.
    is_unpushed: AtomicBool,
}

impl Own {
    /// Forgets what was only looked up. God mode and the like stay.
    pub fn forget(&self) {
        *self.groups.lock().unwrap_or_else(PoisonError::into_inner) = None;
        *self.owned.lock().unwrap_or_else(PoisonError::into_inner) = None;
        self.permits.forget();
        self.numbers.forget();
    }

    /// Whether they have god mode.
    pub fn is_god(&self) -> bool {
        self.is_god.load(Ordering::Relaxed)
    }

    /// What regions say about gliding where they are.
    pub fn glides(&self) -> Option<Glide> {
        let at = usize::from(self.glides.load(Ordering::Relaxed)).checked_sub(1)?;
        Glide::ALL.get(at).copied()
    }

    /// Notes that down.
    pub fn set_glides(&self, how: Option<Glide>) {
        let at = Glide::ALL.into_iter().zip(1..);
        let mut at = at.filter(|(one, _)| Some(*one) == how);
        let at = at.next().map_or(0, |(_, at)| at);
        self.glides.store(at, Ordering::Relaxed);
    }

    /// Notes down whether a region keeps them from being pushed; what it was before.
    pub fn set_unpushed(&self, on: bool) -> bool {
        self.is_unpushed.swap(on, Ordering::Relaxed)
    }

    /// Gives or takes god mode.
    pub fn set_god(&self, on: bool) {
        self.is_god.store(on, Ordering::Relaxed);
    }
}

/// A state of the worlds, one of them, and the state of the groups.
type Counted = ((u64, WorldKey), u64);

impl Known {
    /// Nobody yet. Belongs into `load`, once.
    pub fn new() -> Result<Self> {
        let shared = Arc::new(Shared {
            kept: Kept::default(),
            types: OnceLock::new(),
            changes: AtomicU64::new(0),
        });
        let changing = Arc::clone(&shared);
        services::on_groups_changed(move |_| {
            changing.changes.fetch_add(1, Ordering::Release);
        })?;
        Ok(Self(shared))
    }

    /// What the handlers keep.
    pub fn kept(&self) -> &Kept<SoulGuard> {
        &self.0.kept
    }

    /// Reads the types of blocks and beings in the background. Whoever sets the first flag with a list
    /// of them would otherwise wait for all blocks of the server, longer than a sandbox lets one call
    /// take on a busy machine.
    pub fn read_types(&self) -> Result<()> {
        let known = self.clone();
        scheduler::run_async(move || {
            known.types();
        })?;
        Ok(())
    }

    fn types(&self) -> &Arc<Index> {
        self.0.types.get_or_init(|| {
            let catalog = Arc::clone(&self.kept().catalog());
            Arc::new(Index::new(&Server, |being| catalog.harm(being)))
        })
    }

    /// How many regions a player owns in one state of a world. `count` looks at every region, so
    /// for a player online this happens at most once per change.
    pub fn owned(
        &self,
        player: u128,
        state: (u64, WorldKey),
        count: impl FnOnce() -> usize,
    ) -> usize {
        let Some(online) = self.0.kept.players.get(player) else {
            return count();
        };
        let owned = || {
            online
                .own
                .owned
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
        };
        let state = (state, self.0.changes.load(Ordering::Acquire));
        if let Some((at, count)) = *owned()
            && at == state
        {
            return count;
        }
        let count = count();
        *owned() = Some((state, count));
        count
    }

    /// The groups of a player online, read at most once per change.
    fn groups(&self, player: u128, own: &Own) -> Arc<[String]> {
        let groups = || own.groups.lock().unwrap_or_else(PoisonError::into_inner);
        // Read before the groups are, so that a change meanwhile makes them count as old.
        let change = self.0.changes.load(Ordering::Acquire);
        if let Some((at, known)) = &*groups()
            && *at == change
        {
            return Arc::clone(known);
        }
        // Without a plugin for groups nothing is remembered: one that comes later may not say so.
        let Some(read) = read_groups(player) else {
            return Arc::default();
        };
        let read: Arc<[String]> = read.into();
        *groups() = Some((change, Arc::clone(&read)));
        read
    }
}

/// The groups of a player in lower case; `None` if nobody knows any.
fn read_groups(player: u128) -> Option<Vec<String>> {
    let mut groups = services::Groups::of(Uuid::from_u128(player), "").ok()?;
    for group in &mut groups {
        *group = group.to_lowercase();
    }
    Some(groups)
}

impl Identity for Known {
    fn is_named(&self, player: u128, name: &str) -> bool {
        let online = self.0.kept.players.get(player);
        online.is_some_and(|online| online.name().eq_ignore_ascii_case(name))
    }

    fn is_in_group(&self, player: u128, group: &str) -> bool {
        let is_it = |known: &String| known == group;
        match self.0.kept.players.get(player) {
            Some(online) => self.groups(player, &online.own).iter().any(is_it),
            None => read_groups(player).is_some_and(|groups| groups.iter().any(is_it)),
        }
    }

    fn is_type(&self, number: u32, name: &str) -> bool {
        Key::of(name).is_ok_and(|key| key.raw() == number)
    }

    fn find_types(&self, of: Entries, names: &[Arc<str>]) -> Option<Arc<Types>> {
        Some(Arc::new(Types::find(self.types(), of, names, &Server)))
    }
}

impl fmt::Debug for Known {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Known").field(&self.0.kept).finish()
    }
}
