//! What holds at a place: which regions are there, and what flags come to.

use std::collections::BTreeMap;

use soulkit_api::sdk::{BlockPos, Ctx, Uuid};
use soulkit_api::{Fault, Function, record, words};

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

words! {
    /// Somebody who is not named, but stands the same way to every region.
    pub enum Standing {
        /// Neither owner nor member.
        Stranger = "stranger",
        /// A member of all regions, but owner of none.
        Member = "member",
        /// An owner of all regions.
        Owner = "owner",
    }
}

words! {
    /// What decides where no region sets one of the flags.
    pub enum Otherwise {
        /// Whether they may build there, which members may: as for breaking, placing and using.
        Build = "build",
        /// It is allowed.
        Allow = "allow",
        /// It is not.
        Deny = "deny",
    }
}

record! {
    /// May somebody do something at one place or at many of them: either `at` or `places`. Who it is
    /// about say `player`, `standing` or `from`, one of them at most; without any it is a stranger
    /// everywhere.
    pub struct Test {
        /// The flags the deed asks, such as `chest-access`, all of the kind `state`. One deny refuses it,
        /// otherwise one allow permits it. Without any the right to build decides, and `build` among
        /// them means the same.
        flags: Vec<String> = Vec::new(),
        /// The id of the world.
        world: String,
        /// One block.
        at: Option<BlockPos>,
        /// Up to 1000 blocks.
        places: Option<Vec<BlockPos>>,
        /// A player, in the game or not. That they may pass regions does not count, see `player.bypass`.
        player: Option<Uuid>,
        /// Somebody who is this in all regions.
        standing: Option<Standing>,
        /// Something at this block of the same world does it, such as a piston or a machine: it belongs to
        /// the regions there.
        from: Option<BlockPos>,
        /// What decides where no region sets one of the flags. Missing: as their defaults say, the right
        /// to build for most.
        otherwise: Option<Otherwise>,
    }
}

record! {
    /// Whether they may.
    #[non_exhaustive]
    pub struct Tested {
        /// With `at`: whether they may there.
        allowed: Option<bool>,
        /// With `places`: the same for each of the blocks.
        places: Option<Vec<bool>>,
    }
}

impl Tested {
    /// At one block.
    pub const fn at(allowed: bool) -> Self {
        Self {
            allowed: Some(allowed),
            places: None,
        }
    }

    /// At each of many blocks.
    pub const fn of_places(places: Vec<bool>) -> Self {
        Self {
            allowed: None,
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

/// Whether flags permit something; [`is_allowed`] asks for one player at one block.
pub const FLAGS_TEST: Function<Test, Tested> = Function::open(
    "flags.test",
    "Whether somebody may do what asks these flags, decided as SoulGuard itself does for its own \
     flags. `not-found` if there is no such flag.",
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

/// Whether regions let a player, or a stranger, do at a block what asks these flags: `["chest-access"]`.
/// Without flags, whether they may build.
pub fn is_allowed(
    ctx: &Ctx<'_>,
    flags: &[&str],
    world: &str,
    at: BlockPos,
    player: Option<Uuid>,
) -> Result<bool, Fault> {
    let request = Test {
        flags: flags.iter().map(|&flag| flag.to_owned()).collect(),
        world: world.to_owned(),
        at: Some(at),
        places: None,
        player,
        standing: None,
        from: None,
        otherwise: None,
    };
    let tested = SOULGUARD.call(ctx, &FLAGS_TEST, request)?;
    Ok(tested.allowed.unwrap_or_default())
}
