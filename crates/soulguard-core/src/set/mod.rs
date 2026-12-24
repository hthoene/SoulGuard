//! All regions of a world.
//!
//! | Module | For |
//! |---|---|
//! | `regions` | [`RegionSet`]: the regions, their parents, changing them |
//! | `batch` | many changes as one: all of them, or none |
//! | `changes` | what is different between two states |
//! | `grid` | finding the regions at a place |
//! | `page` | the next regions in the alphabet |
//! | `names` | finding a region by its name |
//!
//! A set is changed by changing a copy. A copy costs next to nothing, and a change copies only
//! the few parts it touches, so whoever reads the old set keeps seeing it as it was.
//!
//! ```
//! use soulguard_core::region::{Region, RegionId, Shape};
//! use soulguard_core::set::RegionSet;
//! use soulkit::pos::{BlockBox, BlockPos};
//!
//! let area = BlockBox::new(BlockPos::new(0, 0, 0), BlockPos::new(15, 99, 15));
//! let empty = RegionSet::default();
//! let mut one = empty.clone();
//! let id = RegionId::parse("town").unwrap();
//! let town = one.insert(Region::new(id.clone(), Shape::Box(area))).unwrap();
//! one.change(town, |region| region.priority = 5).unwrap();
//! assert_eq!((empty.len(), one.find(&id)), (0, Some(town)));
//! ```

mod batch;
mod changes;
mod grid;
mod names;
mod page;
mod regions;

pub use batch::{Act, Failed, IfExists, RegionChange, Unfit, Wanted, WantedPeople};
pub use changes::Change;
pub(crate) use grid::Entry;
pub(crate) use regions::Node;
pub use regions::{Children, MAX_REGIONS, Refused, RegionNo, RegionSet};
