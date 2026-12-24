//! What other plugins read of regions, as texts that need no version in common with them.
//!
//! | Module | For |
//! |---|---|
//! | `event` | the data of SoulGuard's own events |
//! | `placeholder` | the values of the placeholders `%soulguard_…%` |

mod event;
mod placeholder;

pub use event::{CROSS, CROSSED, PVP, REGION, all_regions, crossing, one_region, pvp};
pub use placeholder::{Asked, Placeholder, players_in};
