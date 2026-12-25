//! What agents send and get.

use soulkit_api::sdk::BlockPos;
use soulkit_api::tools::WorldName;
use soulkit_api::{record, words};

words! {
    /// What somebody wants to do.
    pub enum Deed {
        /// Breaking a block.
        Break = "break",
        /// Placing a block.
        Place = "place",
        /// Using a door, a button, a lever or the like.
        Use = "use",
        /// Opening a chest or another block that holds items.
        Open = "open",
        /// Sleeping in a bed.
        Sleep = "sleep",
        /// Lighting a fire.
        Light = "light",
        /// Getting on a horse or into a boat.
        Ride = "ride",
        /// Hurting another player there.
        HurtPlayer = "hurt-player",
        /// Hurting a peaceful animal there.
        HurtAnimal = "hurt-animal",
        /// Going there.
        Enter = "enter",
    }
}

record! {
    /// Which place.
    pub struct Where {
        /// The world.
        world: WorldName,
        /// The block.
        at: BlockPos,
        /// For which player, by name or UUID: flags can hold for members only. Missing: for a stranger.
        player: Option<String>,
        /// Only these flags, also if nobody has set them. Missing: all that are set here.
        flags: Vec<String> = Vec::new(),
    }
}

record! {
    /// A region at a place.
    pub struct Region {
        /// Its name.
        name: String,
        /// Its rank: the higher one decides.
        priority: i32,
        /// The region it has values from that it does not set itself.
        parent: Option<String>,
        /// Its owners: names of players, or `g:` and a permission group. Empty: that of the server.
        owners: Vec<String>,
        /// Its other members.
        members: Vec<String>,
    }
}

record! {
    /// What a flag comes to.
    pub struct Holds {
        /// The flag.
        flag: String,
        /// Its value; missing if nobody has set it and it has no default.
        value: Option<String>,
        /// The region that has the value; missing for a default.
        region: Option<String>,
        /// Why this value counts.
        why: String,
        /// Regions at the place that set the flag, too, but do not count.
        not_counting: Vec<String>,
    }
}

record! {
    /// What is at a place.
    pub struct Place {
        /// The world.
        world: String,
        /// The regions there, the highest priority first, without `__global__`.
        regions: Vec<Region>,
        /// The flags that hold there.
        flags: Vec<Holds>,
        /// What else there is to know.
        text: Option<String>,
    }
}

record! {
    /// What is asked for.
    pub struct Asked {
        /// The world.
        world: WorldName,
        /// The block it is about, or where the other player or animal is.
        at: BlockPos,
        /// Who, by name or UUID. Left out if you ask for the player you act for.
        player: Option<String>,
        /// What they want to do.
        deed: Deed,
    }
}

record! {
    /// Whether they may.
    pub struct May {
        /// Whether they may.
        allowed: bool,
        /// Why, in words.
        why: String,
        /// The region that decides; missing if none does.
        region: Option<String>,
        /// The flag that decides; missing if membership, a setting or a permission does.
        flag: Option<String>,
        /// Its value.
        value: Option<String>,
        /// Whether regions refuse it, but this player passes them by a permission or an exception.
        passes: bool = false,
        /// The permission the player lacks, if the regions are not what is in the way.
        needs: Option<String>,
        /// What was looked at before, one after the other.
        before: Vec<String>,
        /// What else there is to know.
        text: Option<String>,
    }
}

record! {
    /// Which flags.
    pub struct Sought {
        /// A part of the name or a word of the meaning, such as `chest` or `pvp`. Missing: all, without
        /// values and defaults.
        search: Option<String>,
    }
}

record! {
    /// A flag.
    pub struct Meaning {
        /// Its name.
        name: String,
        /// What it is about.
        about: String,
        /// What values it takes.
        values: Option<String>,
        /// What holds if nobody sets it.
        default: Option<String>,
        /// The plugin it is from, if that is not SoulGuard.
        plugin: Option<String>,
    }
}

record! {
    /// Flags.
    pub struct Meanings {
        /// Them.
        flags: Vec<Meaning>,
    }
}
