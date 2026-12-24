//! What commands see and change: the regions of all worlds as they are when a line is typed, and
//! the server around them.

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use soulguard_core::decide::Identity;
use soulguard_core::region::{Region, RegionId, Shape};
use soulguard_core::set::{Children, Refused, RegionNo, RegionSet};
use soulguard_core::view::{View, World, WorldKey};
use soulkit::files::Problem;
use soulkit::message::Message;

use crate::Running;

/// What commands need of the server around them. The plugin implements it, and tests do.
pub trait Server: Identity + Send + Sync {
    /// The world with this id of its dimension.
    fn world(&self, id: &str) -> Option<WorldKey>;

    /// Changes the regions of a world in one step. An error changes nothing. The change counts at
    /// once and is saved soon.
    fn change(&self, world: WorldKey, edit: Edit<'_>) -> Result<(), Message>;

    /// What the player has selected, as [`soulkit::selection`] writes it; `None` if no plugin
    /// keeps selections.
    fn selection(&self, player: u128) -> Option<String>;

    /// The id of the world the player has chosen for their commands.
    fn chosen_world(&self, player: u128) -> Option<String>;

    /// Where the player stands and looks.
    fn location(&self, player: u128) -> Option<Location>;

    /// Whether the player is in spectator mode.
    fn is_spectator(&self, player: u128) -> bool;

    /// The lowest and the highest block of a world.
    fn heights(&self, world: WorldKey) -> Option<[i32; 2]>;

    /// Writes the regions of a world and keeps a copy of the file, before many of them change.
    /// Touches files, so only for work off the tick.
    fn back_up(&self, world: WorldKey) -> Result<(), Message>;

    /// SoulGuard's folder.
    fn folder(&self) -> PathBuf;

    /// Reads the settings of the server and of all worlds again and puts them into force, unless
    /// a file has a mistake. Touches files.
    fn renew_settings(&self) -> Renewed;

    /// Reads the regions of all worlds again and answers how it went. Changes that are not in the
    /// files yet are saved before. Touches files.
    fn renew_regions(&self) -> Vec<Message>;

    /// Stops fire in a world or lets it spread again. Answers whether that changes anything.
    fn stop_fire(&self, world: WorldKey, is_stopped: bool) -> bool;

    /// Stops everything `/stoplag` is about in all worlds, or lets it go on. What is there already
    /// stays; [`Effect::Clear`](crate::Effect::Clear) removes it.
    fn halt(&self, is_halted: bool);

    /// Tells it to everybody and to the console.
    fn announce(&self, line: Message);

    /// Tells it to everybody with this permission and to the console.
    fn announce_to(&self, node: &str, line: Message);

    /// Where the players in the game are.
    fn whereabouts(&self) -> Vec<Whereabouts>;

    /// Forgets what is kept of players for speed, and looks afresh what holds around them.
    fn flush(&self, players: &[u128]);

    /// The server and its other plugins, for a report.
    fn about(&self) -> AboutServer;

    /// Writes a file in SoulGuard's folder. Touches files.
    fn write(&self, file: &str, text: &str) -> Result<(), Message>;

    /// Writes lines into a file for an admin and answers its name. Touches files.
    fn write_report(&self, lines: &[Message]) -> Result<String, Message>;

    /// Tells the console that something is wrong with the settings.
    fn warn(&self, what: Message);

    /// The UUID of the player with this name, online or not. Asks Mojang if the server does not
    /// know them, so only for work off the tick.
    fn find_player(&self, name: &str) -> Result<u128, NoPlayer>;

    /// The name of a player the server knows. Does not wait.
    fn player_name(&self, player: u128) -> Option<String>;

    /// The same, but asks Mojang if the server does not know them: only for work off the tick.
    fn look_up_name(&self, player: u128) -> Option<String>;

    /// Lets the server know a permission no command has, right before it is asked for: operators
    /// have every one it does not know, whatever the settings say.
    fn know(&self, node: &str);

    /// Whether the player passes regions where they have the permission to.
    fn bypass(&self, player: u128) -> bool;

    /// Changes that until the player leaves.
    fn set_bypass(&self, player: u128, is_on: bool);

    /// The permission groups there are; `None` if no plugin has any.
    fn groups(&self) -> Option<Vec<String>>;
}

/// What came of reading settings again.
#[derive(Debug, Default)]
pub struct Renewed {
    /// The mistakes. If there are any, all settings stay as they were.
    pub problems: Vec<Problem>,
    /// What does not work although it is no mistake, such as blocks this server does not have.
    pub notes: Vec<Problem>,
    /// The settings that count only from the next start on.
    pub at_start: Vec<&'static str>,
}

/// Where a player is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Whereabouts {
    /// Who.
    pub player: u128,
    /// In which world.
    pub world: WorldKey,
    /// Their feet.
    pub at: [f64; 3],
}

/// What a report says about the server.
#[derive(Clone, Debug, Default)]
pub struct AboutServer {
    /// The operating system and the kind of processor.
    pub system: String,
    /// The ids and versions of all plugins.
    pub plugins: Vec<(String, String)>,
    /// How many players are in the game.
    pub players: usize,
}

/// One step of a change, called once.
pub type Edit<'a> = &'a mut dyn FnMut(&mut RegionSet) -> Result<(), Message>;

/// Why there is no UUID for a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoPlayer {
    /// Nobody has this name.
    Unknown,
    /// Mojang's service does not answer or was asked too often.
    NoAnswer,
}

/// Where a player stands and looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Location {
    /// In which world.
    pub world: WorldKey,
    /// Their feet.
    pub at: [f64; 3],
    /// The direction they look, in degrees.
    pub yaw: f32,
    /// How far down they look, in degrees.
    pub pitch: f32,
}

/// What a typed line sees.
#[derive(Clone)]
pub struct Seen {
    /// The state it began with.
    pub view: Arc<View>,
    /// The server, through which regions are changed.
    pub server: Arc<dyn Server>,
    /// What works in the background.
    pub running: Running,
}

impl Seen {
    /// Changes the regions of a world and gives what `edit` answers. It gets the newest state,
    /// which can be ahead of [`Self::view`], so it has to look regions up by their names.
    pub fn change<R>(
        &self,
        world: WorldKey,
        edit: impl FnOnce(&mut RegionSet) -> Result<R, Message>,
    ) -> Result<R, Message> {
        let mut edit = Some(edit);
        let mut result = None;
        self.server.change(world, &mut |regions| {
            if let Some(edit) = edit.take() {
                result = Some(edit(regions)?);
            }
            forget_empty_global(regions);
            Ok(())
        })?;
        result.ok_or_else(|| Message::new("region.no-world"))
    }

    /// The world with this number, if its regions are known.
    pub fn open(&self, key: WorldKey) -> Result<&World, Message> {
        let world = self.view.world(key);
        let world = world.ok_or_else(|| Message::new("region.no-world"))?;
        if !world.settings.regions.enable {
            Err(Message::new("region.off").arg(&*world.name))
        } else if world.is_open {
            Ok(world)
        } else {
            Err(Message::new("region.closed").arg(&*world.name))
        }
    }
}

impl fmt::Debug for Seen {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Seen")
            .field("view", &self.view)
            .finish_non_exhaustive()
    }
}

/// As long as there is a region for the whole world, handlers are awake for it. One that says
/// nothing any more is as good as none.
fn forget_empty_global(regions: &mut RegionSet) {
    let Some(number) = regions.global() else {
        return;
    };
    let is_empty = regions
        .get(number)
        .is_some_and(|region| *region == Region::new(region.id.clone(), Shape::Nowhere));
    if is_empty {
        // Nothing can have it as its parent, so nothing refuses.
        let _ = regions.remove(number, Children::Refuse);
    }
}

/// Why a region was not changed, for the player.
pub fn refused(refused: Refused, id: &str) -> Message {
    match refused {
        Refused::Exists => Message::new("region.exists").arg(id),
        Refused::Missing => Message::new("region.unknown").arg(id),
        Refused::TooMany => Message::new("region.too-many").arg(soulguard_core::set::MAX_REGIONS),
        Refused::Global => Message::new("region.global").arg(id),
        Refused::Circle => Message::new("region.circle").arg(id),
        Refused::HasChildren => Message::new("region.has-children").arg(id),
    }
}

/// The region with this name as a change finds it.
pub fn find(regions: &RegionSet, id: &RegionId) -> Result<RegionNo, Message> {
    let number = regions.find(id);
    number.ok_or_else(|| refused(Refused::Missing, id.as_str()))
}

/// The same, but makes the region for the whole world if there is none yet.
pub fn find_or_global(regions: &mut RegionSet, id: &RegionId) -> Result<RegionNo, Message> {
    if id.is_global() && regions.find(id).is_none() {
        let global = Region::new(RegionId::global(), Shape::Nowhere);
        return regions
            .insert(global)
            .map_err(|why| refused(why, id.as_str()));
    }
    find(regions, id)
}
