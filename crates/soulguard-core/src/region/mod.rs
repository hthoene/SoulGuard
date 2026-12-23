//! Regions: a name, a shape, a rank, people and flags.
//!
//! | Module | For |
//! |---|---|
//! | `id` | names of regions |
//! | `shape` | which blocks belong to a region |
//! | `people` | owners and members |
//!
//! The parent is not part of a [`Region`], because it says something only together with the other
//! regions of the world.
//!
//! ```
//! use soulguard_core::region::{Person, Region, RegionId, Shape};
//! use soulkit::pos::{BlockBox, BlockPos};
//!
//! let area = BlockBox::new(BlockPos::new(0, 0, 0), BlockPos::new(15, 99, 15));
//! let mut town = Region::new(RegionId::parse("Town").unwrap(), Shape::Box(area));
//! assert_eq!(town.owners.add(Person::Player(1)), Ok(true));
//! assert!(town.shape.contains(BlockPos::new(15, 0, 0)));
//! assert_eq!(town.id, RegionId::parse("town").unwrap());
//! ```

mod id;
mod people;
mod shape;

use crate::flag::{Flags, Unread};

pub use id::{MAX_ID, RegionId, WrongId};
pub use people::{MAX_PEOPLE, People, Person, TooManyPeople};
pub use shape::{Prism, Shape};

/// A region without its parent.
#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    /// Its name.
    pub id: RegionId,
    /// Which blocks belong to it.
    pub shape: Shape,
    /// Its rank: the higher one decides.
    pub priority: i32,
    /// Its owners, who are members, too.
    pub owners: People,
    /// Its members who are no owners.
    pub members: People,
    /// Its own flags, without those of its parents.
    pub flags: Flags,
    /// Entries of the file that this version does not know, apart from flags.
    pub unread: Vec<Unread>,
}

impl Region {
    /// A region with nothing but a name and a shape.
    pub fn new(id: RegionId, shape: Shape) -> Self {
        Self {
            id,
            shape,
            priority: 0,
            owners: People::default(),
            members: People::default(),
            flags: Flags::default(),
            unread: Vec::new(),
        }
    }
}
