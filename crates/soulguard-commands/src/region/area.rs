//! The place of a region: from corners or the player's selection, and how it is told.

use std::sync::Arc;

use soulguard_core::region::{Prism, RegionId, Shape};
use soulguard_core::set::RegionSet;
use soulguard_core::view::{World, WorldKey};
use soulkit::command::{Failure, Sender};
use soulkit::message::Message;
use soulkit::polygon::Polygon;
use soulkit::pos::{BlockBox, BlockPos};
use soulkit::selection::{self, Area, Selection};

use crate::{Call, look};

/// Regions that are named when a new one overlaps them.
const NAMED: usize = 5;

/// The shape somebody wants: none, a box from its corners, or what they have selected in this
/// world.
pub fn wanted(
    call: &Call<'_>,
    world: &World,
    template: bool,
    corners: Option<BlockBox>,
) -> Result<Shape, Failure> {
    match (template, corners) {
        (true, Some(_)) => Err(Message::new("region.area.both").into()),
        (true, None) => Ok(Shape::Nowhere),
        (false, Some(area)) => Ok(Shape::Box(area)),
        (false, None) => selection(call, world.key, true).map_err(Into::into),
    }
}

/// What the sender has selected in a world.
pub fn selected(call: &Call<'_>, world: WorldKey) -> Result<Shape, Message> {
    selection(call, world, false)
}

/// The same; with `or_corners` the answers name `-b` as another way.
fn selection(call: &Call<'_>, world: WorldKey, or_corners: bool) -> Result<Shape, Message> {
    let pick = |plain, corners| Message::new(if or_corners { corners } else { plain });
    let server = &call.own().server;
    let Sender::Player(player) = call.sender() else {
        return Err(pick("region.area.players", "region.area.console"));
    };
    let text = server.selection(player);
    let text = text.ok_or_else(|| pick("region.area.no-plugin", "region.area.no-selections"))?;
    let none = || pick("region.area.none", "region.area.nothing");
    let (id, area) = match selection::read(&text).ok().flatten() {
        Some(Selection::Area { world, area }) => (world, area),
        Some(Selection::Other(kind)) => return Err(Message::new("region.area.kind").arg(kind)),
        None => return Err(none()),
    };
    if server.world(&id) != Some(world) {
        return Err(Message::new("region.area.elsewhere"));
    }
    match area {
        Area::Cuboid([a, b]) => Ok(Shape::Box(BlockBox::new(a, b))),
        Area::Polygon { heights, corners } => {
            let outline = Polygon::new(&corners).ok_or_else(none)?;
            let [low, high] = heights;
            Ok(Shape::Prism(Arc::new(Prism::new(outline, low, high))))
        }
    }
}

/// The shape as other plugins read it; `None` without a place.
pub fn as_selection(shape: &Shape, world: &str) -> Option<Selection> {
    let area = match shape {
        Shape::Box(area) => Area::Cuboid([area.min(), area.max()]),
        Shape::Prism(prism) => Area::Polygon {
            heights: prism.heights(),
            corners: prism.outline().corners().to_vec(),
        },
        Shape::Nowhere => return None,
    };
    Some(Selection::Area {
        world: world.to_owned(),
        area,
    })
}

/// A block as it is typed.
pub fn block(at: BlockPos) -> Message {
    look::value(format!("{},{},{}", at.x, at.y, at.z))
}

/// How large a region is, in one part of a line.
pub fn size(shape: &Shape) -> Message {
    let Some(bounds) = shape.bounds() else {
        return Message::new("region.size.none");
    };
    let [x, y, z] = bounds.size();
    match shape {
        Shape::Prism(prism) => Message::new("region.size.polygon")
            .arg(look::value(prism.outline().corners().len()))
            .arg(look::value(y)),
        _ => Message::new("region.size.box")
            .arg(look::value(x))
            .arg(look::value(y))
            .arg(look::value(z))
            .arg(look::value(bounds.volume())),
    }
}

/// Says which other regions a region overlaps, if there are any.
pub fn overlaps(regions: &RegionSet, id: &RegionId) -> Option<Message> {
    let number = regions.find(id)?;
    let shape = &regions.get(number)?.shape;
    let others = regions.touching(&shape.bounds()?).into_iter();
    let others = others
        .filter(|&other| other != number)
        .filter_map(|other| regions.get(other))
        .filter(|other| shape.overlaps(&other.shape));
    let mut others: Vec<_> = others.map(|other| &other.id).collect();
    if others.is_empty() {
        return None;
    }
    let count = others.len();
    others.sort_unstable();
    let named = others.iter().take(NAMED);
    let mut named: Vec<_> = named.map(|id| look::name(id.as_str())).collect();
    if count > NAMED {
        named.push(Message::text("…"));
    }
    let line = Message::new("region.area.overlaps")
        .arg(look::value(count))
        .arg(look::list(named, "region.nobody"));
    Some(look::hint(line))
}
