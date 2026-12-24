//! Takes over the folder of the plugin admins come from: regions, flags, settings and blacklists.
//!
//! | Module | For |
//! |---|---|
//! | `folder` | [`Old`]: the files that are there, which are only read |
//! | `extra` | the settings of an add-on with more flags |
//! | `options` | an old `config.yml`, and which of our settings its entries are |
//! | `regions` | old regions beside those that are here already |
//! | `plan` | [`Plan`]: all of it for the worlds of this server, before anything changes |
//!
//! Nothing here may permit what was forbidden before. What cannot be taken over is therefore
//! never left out silently: every part of a plan names it with its place and the reason.

mod extra;
mod folder;
mod options;
mod plan;
mod regions;

#[cfg(test)]
mod tests;

pub use folder::{Old, find};
pub use plan::{Named, NewBlacklist, NewSettings, Plan, PlannedWorld, Stop};
pub use regions::{Lost, Merged};
