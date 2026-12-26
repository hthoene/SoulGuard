//! Regions in files: the format of `regions.yml`, and files that no crash, mistake or edit by
//! hand can cost.
//!
//! | Module | For |
//! |---|---|
//! | `yaml` | YAML piece by piece, each with its line |
//! | `read` | regions from a text |
//! | `write` | regions as a text |
//! | `file` | [`RegionFile`]: the file of a world, its backups, edits from outside |
//! | `names` | what the folders of worlds are called |
//! | `former` | takes over folders worlds had before |
//! | `belongs` | puts the regions of another world with the same name aside |
//! | `known` | which flags begin to do something with this version |
//!
//! What this version does not know in a file, or cannot use, is kept as text and written back.
//! [`read_again`] reads such texts once their flag is known.
//! A region whose place cannot be read makes the whole file unusable, because nobody could say
//! what it protects.
//!
//! ```
//! use soulguard_core::region::RegionId;
//! use soulguard_core::store::{read, write};
//!
//! let text = "regions:\n  Town:\n    type: cuboid\n    min: {x: 0, y: 0, z: 0}\n    \
//!             max: {x: 9, y: 9, z: 9}\n    flags: {fly: allow}\n";
//! let loaded = read("regions.yml", text).unwrap();
//! let town = loaded.regions.find(&RegionId::parse("town").unwrap());
//! assert!(town.is_some());
//!
//! let mut out = Vec::new();
//! write(&loaded.regions, &mut out).unwrap();
//! assert!(String::from_utf8(out).unwrap().contains("fly: allow"));
//! ```

mod belongs;
mod file;
mod former;
mod known;
mod names;
mod read;
mod write;
pub(crate) mod yaml;

#[cfg(test)]
mod tests;

pub use belongs::{IDENTITY, OTHERS, Settled, bring, copy, has_aside, part, settle, take_back};
pub use file::{BACKUPS, REGIONS, RegionFile, Saved};
pub use former::{TakenOver, take_over};
pub use known::begun;
pub use names::{folder_name, former_folder_name};
pub use read::{Loaded, read, read_again};
pub use write::{uuid, write};
