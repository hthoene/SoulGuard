//! What happens without players: machines, fluids, fire and nature.

use soulkit::config::{Id, List, Switch};
use soulkit::settings;

/// So many blocks a list can name.
const BLOCKS: List<Id> = List(Id, 1000);

settings! {
    pub struct EventHandling {
        /// Blocks and beings everybody may use everywhere, such as ["ender_chest", "oak_boat"].
        /// Breaking and placing them stays protected, and so does changing them with a tool.
        interaction_whitelist: Vec<String> = Vec::new() => BLOCKS; mark(careful),
        /// Whether hoppers, hopper minecarts, droppers and crafters may move items over the border of
        /// a region. Not asking for each item saves time on servers with very many hoppers.
        ignore_hopper_item_move_events: bool = false => Switch; mark(careful),
        /// Whether a hopper that may not move an item breaks and drops what it holds. Otherwise it
        /// goes on trying, 2.5 times a second.
        break_hoppers_on_denied_move: bool = true => Switch; mark(normal),
    }
}

settings! {
    pub struct Physics {
        /// Whether gravel stays where it is instead of falling.
        no_physics_gravel: bool = false => Switch; mark(normal),
        /// The same for sand and red sand.
        no_physics_sand: bool = false => Switch; mark(normal),
        /// Whether ladders hold without a wall as long as the topmost of them has one.
        vine_like_rope_ladders: bool = false => Switch; mark(normal),
        /// Whether the blocks of a nether portal stay where they have no frame.
        allow_portal_anywhere: bool = false => Switch; mark(normal),
        /// Blocks water does not wash away, such as ["redstone_wire", "torch"].
        disable_water_damage_blocks: Vec<String> = Vec::new() => BLOCKS; mark(normal),
    }
}

settings! {
    pub struct Ignition {
        /// Whether flint and steel and fire charges light nothing. Whoever has
        /// soulguard.override.lighter may use them all the same.
        block_lighter: bool = false => Switch; mark(normal),
        /// Whether TNT, also in minecarts, vanishes without exploding.
        block_tnt: bool = false => Switch; mark(normal),
        /// Whether TNT explodes without breaking blocks.
        block_tnt_block_damage: bool = false => Switch; mark(normal),
    }
}

settings! {
    pub struct Fire {
        /// Whether lava lights nothing.
        disable_lava_fire_spread: bool = false => Switch; mark(normal),
        /// Whether fire neither spreads nor burns blocks away.
        disable_all_fire_spread: bool = false => Switch; mark(normal),
        /// Blocks that do not burn away, such as ["oak_planks", "bookshelf"].
        disable_fire_spread_blocks: Vec<String> = Vec::new() => BLOCKS; mark(normal),
        /// If a block is named here, lava flows only over the ones named here.
        lava_spread_blocks: Vec<String> = Vec::new() => BLOCKS; mark(normal),
    }
}

settings! {
    /// What does not happen by itself in the whole world. In single regions flags do the same.
    pub struct Dynamics {
        /// Whether mushrooms do not spread.
        disable_mushroom_spread: bool = false => Switch; mark(normal),
        /// Whether ice does not melt.
        disable_ice_melting: bool = false => Switch; mark(normal),
        /// Whether layers of snow do not melt.
        disable_snow_melting: bool = false => Switch; mark(normal),
        /// Whether no snow settles when it snows.
        disable_snow_formation: bool = false => Switch; mark(normal),
        /// Whether water does not freeze.
        disable_ice_formation: bool = false => Switch; mark(normal),
        /// Whether leaves without a tree stay.
        disable_leaf_decay: bool = false => Switch; mark(normal),
        /// Whether grass does not spread.
        disable_grass_growth: bool = false => Switch; mark(normal),
        /// Whether mycelium does not spread.
        disable_mycelium_spread: bool = false => Switch; mark(normal),
        /// Whether vines of all kinds and kelp do not grow.
        disable_vine_growth: bool = false => Switch; mark(normal),
        /// Whether dripstone, icicles and amethyst do not grow.
        disable_rock_growth: bool = false => Switch; mark(normal),
        /// Whether sculk does not spread.
        disable_sculk_growth: bool = false => Switch; mark(normal),
        /// Whether crops, stems, sugar cane, cactus, bamboo, berries, cocoa, nether wart and chorus do
        /// not grow.
        disable_crop_growth: bool = false => Switch; mark(normal),
        /// Whether dry farmland does not become dirt.
        disable_soil_dehydration: bool = false => Switch; mark(normal),
        /// Whether water and lava make no stone.
        disable_lava_harden: bool = false => Switch; mark(normal),
        /// Whether farmland becomes neither wetter nor drier.
        disable_soil_moisture_change: bool = false => Switch; mark(normal),
        /// Whether coral survives without water.
        disable_coral_block_fade: bool = false => Switch; mark(normal),
        /// Whether copper does not weather.
        disable_copper_block_fade: bool = false => Switch; mark(normal),
        /// If a block is named here, snow settles only on the ones named here.
        snow_fall_blocks: Vec<String> = Vec::new() => BLOCKS; mark(normal),
    }
}
