//! What holds at a place: which regions are there, and what flags come to.

use std::collections::BTreeMap;

use soulkit_api::sdk::{BlockPos, Ctx, Uuid};
use soulkit_api::{Fault, Function, record};

use crate::SOULGUARD;

/// How many places one call can ask about.
pub const MOST_PLACES: usize = 1000;

record! {
    /// One place, or many of them in the same world: either `at` or `places`.
    pub struct At {
        /// The id of the world, `minecraft:overworld`.
        world: String,
        /// One block.
        at: Option<BlockPos>,
        /// Up to 1000 blocks.
        places: Option<Vec<BlockPos>>,
    }
}

record! {
    /// The names of regions.
    #[non_exhaustive]
    pub struct Names {
        /// With `at`: the regions at the block, the highest priority first, equal ones by the alphabet.
        /// `__global__`, the region for the whole world, is never among them.
        regions: Option<Vec<String>>,
        /// With `places`: the same for each of the blocks.
        places: Option<Vec<Vec<String>>>,
    }
}

impl Names {
    /// Those at one block.
    pub const fn at(regions: Vec<String>) -> Self {
        Self {
            regions: Some(regions),
            places: None,
        }
    }

    /// Those at each of many blocks.
    pub const fn of_places(places: Vec<Vec<String>>) -> Self {
        Self {
            regions: None,
            places: Some(places),
        }
    }
}

record! {
    /// Flags at one place or at many of them: either `at` or `places`.
    pub struct Flags {
        /// The names of the flags, such as `pvp`.
        flags: Vec<String>,
        /// The id of the world.
        world: String,
        /// One block.
        at: Option<BlockPos>,
        /// Up to 1000 blocks.
        places: Option<Vec<BlockPos>>,
        /// For whom; flags can hold for some people only. Missing: a stranger everywhere. That they may
        /// pass regions does not count, see `player.bypass`.
        player: Option<Uuid>,
    }
}

/// What flags come to: each by its name, `None` where a flag has no value and no default.
pub type Values = BTreeMap<String, Option<String>>;

record! {
    /// What flags come to, their defaults included.
    #[non_exhaustive]
    pub struct Worth {
        /// With `at`: each flag by its name, with its value as players type it; `null` if no region sets
        /// it and it has no default.
        flags: Option<Values>,
        /// With `places`: the same for each of the blocks.
        places: Option<Vec<Values>>,
    }
}

impl Worth {
    /// At one block.
    pub const fn at(flags: Values) -> Self {
        Self {
            flags: Some(flags),
            places: None,
        }
    }

    /// At each of many blocks.
    pub const fn of_places(places: Vec<Values>) -> Self {
        Self {
            flags: None,
            places: Some(places),
        }
    }
}

record! {
    /// A player in a world.
    pub struct Passing {
        /// Who. They have to be in the game.
        player: Uuid,
        /// The id of the world.
        world: String,
    }
}

record! {
    /// Whether somebody passes regions.
    #[non_exhaustive]
    pub struct Bypass {
        /// Whether regions do not hold them up in this world, except for fighting where `pvp` is deny.
        bypass: bool,
    }
}

impl Bypass {
    /// Whether they pass.
    pub const fn new(bypass: bool) -> Self {
        Self { bypass }
    }
}

/// The regions at a place; [`regions_at`] asks for them.
pub const REGIONS_AT: Function<At, Names> =
    Function::open("regions.at", "Which regions a block belongs to.");

/// What flags come to; [`flag_at`] asks for one.
pub const FLAGS_AT: Function<Flags, Worth> = Function::open(
    "flags.at",
    "What flags come to at a place, decided as SoulGuard itself does: by priority, parents, groups \
     and defaults. `not-found` if there is no such flag.",
);

/// Whether a player passes regions.
pub const BYPASS: Function<Passing, Bypass> = Function::restricted(
    "player.bypass",
    "Whether a player may pass the regions of a world and has not switched that off. `offline` if \
     they are not in the game.",
);

/// The names of the regions at a block, the highest priority first.
pub fn regions_at(ctx: &Ctx<'_>, world: &str, at: BlockPos) -> Result<Vec<String>, Fault> {
    let request = At {
        world: world.to_owned(),
        at: Some(at),
        places: None,
    };
    let names = SOULGUARD.call(ctx, &REGIONS_AT, request)?;
    Ok(names.regions.unwrap_or_default())
}

/// What a flag comes to at a block for a player, or for a stranger: its value as players type it, its
/// default, or `None` if it has neither.
pub fn flag_at(
    ctx: &Ctx<'_>,
    flag: &str,
    world: &str,
    at: BlockPos,
    player: Option<Uuid>,
) -> Result<Option<String>, Fault> {
    let request = Flags {
        flags: vec![flag.to_owned()],
        world: world.to_owned(),
        at: Some(at),
        places: None,
        player,
    };
    let worth = SOULGUARD.call(ctx, &FLAGS_AT, request)?;
    let values = worth.flags.unwrap_or_default();
    Ok(values.into_values().next().flatten())
}
