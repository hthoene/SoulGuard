//! What other plugins read of regions, as texts that need no version in common with them.
//!
//! | Module | For |
//! |---|---|
//! | `event` | the data of SoulGuard's own events |
//! | `worth` | what flags come to at a place, and whether they permit something there |
//! | `placeholder` | the values of the placeholders `%soulguard_…%` |

mod event;
mod placeholder;
mod worth;

pub use event::{all_regions, crossing, one_region, pvp};
pub use placeholder::{Asked, Placeholder, players_in};
pub use worth::{Otherwise, Test, Worth};
