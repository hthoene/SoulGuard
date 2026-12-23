//! The one function that decides, as section 4 of the specification describes it.
//!
//! | Module | For |
//! |---|---|
//! | `acting` | [`Acting`]: who or what acts, and how it belongs to a region |
//! | `here` | [`Here`]: the regions at a block, the values of flags there, the decision |
//! | `ground` | [`Protection`]: answers the questions of [`soulkit_protect`] with it |
//! | `area` | [`Protection::area`]: the answer for a whole box, for editors |
//!
//! Single blocks, many blocks at once and the explanation all end in [`Here`].
//!
//! ```
//! use soulguard_core::decide::{Nobody, Protection, Why};
//! use soulguard_core::region::{Region, RegionId, Shape};
//! use soulguard_core::view::{World, WorldKey};
//! use soulkit::pos::{BlockBox, BlockPos};
//! use soulkit_protect::{Action, Case, Subject, What, ask};
//!
//! let mut world = World::closed(WorldKey { index: 0, generation: 0 }, "world");
//! world.is_open = true;
//! let here = BlockPos::new(3, 64, 3);
//! let town = Region::new(RegionId::parse("town").unwrap(), Shape::Box(BlockBox::new(here, here)));
//! let region = world.regions.insert(town).unwrap();
//!
//! let mut case = Case::new(Action::Break, What::Nothing);
//! let ground = Protection::new(&world, &Nobody);
//! let answer = ask::all(&ground, &mut case, &[here], || Subject::Player(1));
//! assert_eq!(answer, Err(Why::NotMember { region }));
//! ```

mod acting;
mod area;
mod ground;
mod here;

pub use acting::{Acting, Identity, Nobody};
pub use area::Area;
pub use ground::{Near, Protection};
pub use here::{Here, Step, Why};
