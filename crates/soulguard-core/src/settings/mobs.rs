//! What mobs do.

use soulkit::config::{Id, List, Switch};
use soulkit::settings;

/// So many types a list can name.
const TYPES: List<Id> = List(Id, 1000);

settings! {
    /// What mobs do in the whole world. In single regions flags do the same.
    pub struct Mobs {
        /// Whether creepers do not explode.
        block_creeper_explosions: bool = false => Switch,
        /// Whether creepers explode without breaking blocks.
        block_creeper_block_damage: bool = false => Switch,
        /// Whether a wither does not explode when it appears.
        block_wither_explosions: bool = false => Switch,
        /// Whether a wither breaks no blocks, neither when it explodes nor when it flies through them.
        block_wither_block_damage: bool = false => Switch,
        /// Whether the skulls of a wither do not explode.
        block_wither_skull_explosions: bool = false => Switch,
        /// Whether they explode without breaking blocks.
        block_wither_skull_block_damage: bool = false => Switch,
        /// Whether the fireballs of ghasts do not explode.
        block_fireball_explosions: bool = false => Switch,
        /// Whether they explode without breaking blocks.
        block_fireball_block_damage: bool = false => Switch,
        /// Whether the ender dragon breaks no blocks where it flies.
        block_enderdragon_block_damage: bool = false => Switch,
        /// Whether the way out of the End stays closed when the ender dragon dies.
        block_enderdragon_portal_creation: bool = false => Switch,
        /// Whether wind charges do not burst.
        block_windcharge_explosions: bool = false => Switch,
        /// Whether nothing else explodes either: beds, respawn anchors, end crystals and what other
        /// plugins let explode.
        block_other_explosions: bool = false => Switch,
        /// Whether endermen neither take blocks nor put them down.
        disable_enderman_griefing: bool = false => Switch,
        /// Whether snow golems leave no snow behind.
        disable_snowman_trails: bool = false => Switch,
        /// Whether mobs and explosions leave paintings alone.
        block_painting_destroy: bool = false => Switch,
        /// The same for item frames and what is in them.
        block_item_frame_destroy: bool = false => Switch,
        /// The same for armour stands.
        block_armor_stand_destroy: bool = false => Switch,
        /// Whether zombies and others do not break doors.
        block_zombie_door_destruction: bool = false => Switch,
        /// Whether mobs do not get into boats and minecarts.
        block_vehicle_entry: bool = false => Switch,
        /// Types of beings that do not appear, such as ["phantom", "wandering_trader"].
        block_creature_spawn: Vec<String> = Vec::new() => TYPES,
        /// Whether this list and the flags mob-spawning and deny-spawn also hold for beings that
        /// commands and other plugins make.
        block_plugin_spawning: bool = true => Switch,
        /// Whether tame beings may appear all the same.
        allow_tamed_spawns: bool = true => Switch,
        /// Whether slimes appear by themselves only below a height of 60.
        block_above_ground_slimes: bool = false => Switch,
        /// Whether lava, fire, falling, cactus and being stuck in blocks do not hurt tame wolves.
        anti_wolf_dumbness: bool = false => Switch,
    }
}
