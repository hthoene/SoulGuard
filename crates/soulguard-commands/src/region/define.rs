//! `/rg define`: makes a region.

use std::sync::Arc;

use soulguard_core::region::{Region, RegionId, Shape};
use soulkit::arguments;
use soulkit::command::{Many, Outcome, Required, Setting, Switch};
use soulkit::message::Message;
use soulkit::pos::BlockBox;

use super::REGION;
use super::area;
use super::kind::{Corners, New, Somebody, Typed, World};
use super::people::{self, Named, Role};
use crate::seen::refused;
use crate::{Command, Effect, SoulGuard, access};

arguments! {
    struct Input for SoulGuard {
        id: RegionId = Required(New),
        owners: Vec<Typed> = Many(Somebody),
        world: Option<Arc<str>> = Setting('w', World),
        template: bool = Switch('g'),
        by_name: bool = Switch('n'),
        corners: Option<BlockBox> = Setting('b', Corners),
    }
}

/// The permission.
pub const NODE: &str = "soulguard.region.define";

pub const COMMAND: Command = Command::new(
    &["define", "create", "def", "d"],
    NODE,
    |given, call| {
        let input = Input::read(given)?;
        let world = access::world(call, input.world.as_ref())?;
        let id = input.id;
        if let Some(taken) = world.regions.find(&id).and_then(|n| world.regions.get(n)) {
            return Err(exists(&taken.id));
        }
        let shape = area::wanted(call, world, input.template, input.corners)?;
        let (key, named) = (world.key, Named::from_switch(input.by_name));
        people::known(call.caller(), input.owners, named, move |owners, caller| {
            let mut region = Region::new(id, shape);
            for (person, _) in &owners {
                people::add(&mut region.owners, person.clone())?;
            }
            let (id, shape) = (region.id.clone(), region.shape.clone());
            let overlaps = caller.own().change(key, |regions| {
                regions
                    .insert(region)
                    .map_err(|why| refused(why, id.as_str()))?;
                Ok(area::overlaps(regions, &id))
            })?;
            let name = id.as_str();
            let mut lines = vec![match shape {
                Shape::Nowhere => Message::new("region.define.template").arg(name),
                _ => Message::new("region.define.done")
                    .arg(name)
                    .arg(area::size(&shape)),
            }];
            if !owners.is_empty() {
                lines.push(
                    Message::new("region.addowner.done")
                        .arg(id.as_str())
                        .arg(people::names(&owners)),
                );
                lines.extend(people::advice(caller, &id, &owners, Role::Owner, named));
            }
            lines.extend(overlaps);
            Ok(match shape.bounds() {
                Some(area) => Outcome::Own(Effect::AtSpawn {
                    world: key,
                    area,
                    lines,
                }),
                None => lines.into(),
            })
        })
    },
)
.within(&REGION)
.text("region.define")
.takes(Input::PARAMS);

fn exists(id: &RegionId) -> soulkit::command::Failure {
    refused(soulguard_core::set::Refused::Exists, id.as_str()).into()
}

#[cfg(test)]
mod tests {
    use crate::testing::{Town, lines};

    #[test]
    fn corners_make_a_region_that_counts_at_once() {
        let town = Town::new();
        let anna = town.anna();
        let answer = lines("/rg define Market Ben g:staff -b 9,70,9,0,60,0", &anna);
        assert_eq!(
            answer,
            [
                "Market is a region now: 10 × 11 × 10 blocks, 1100 in all.",
                "Owners added to Market: Ben, g:staff.",
            ]
        );
        assert_eq!(town.show("market"), "Market 0,60,0 9,70,9 owners [2, staff]");
        let again = lines("/region create MARKET -b 0,0,0,1,1,1", &town.anna());
        assert_eq!(
            again,
            ["There is a region Market already. /rg redefine Market gives it another place."]
        );
    }

    #[test]
    fn the_selection_makes_a_region_only_in_its_world() {
        let town = Town::new();
        town.select(Some("poly2d minecraft:overworld 60 70 0,0 9,0 0,9"));
        let answer = lines("/rg d mill", &town.anna());
        assert_eq!(
            answer,
            ["mill is a region now: a polygon with 3 corners, 11 blocks high."]
        );
        let elsewhere = lines("/rg d mill -w world_nether", &town.anna());
        assert_eq!(elsewhere, ["Your selection is in another world."]);
        for (selection, wrong) in [
            (Some("other sphere"), "A region cannot have the shape sphere. Select a cuboid or a polygon."),
            (Some(""), "Nothing is selected. Select an area first, or give two corners with -b x1,y1,z1,x2,y2,z2."),
            (None, "No plugin for selections answers. Give two corners with -b x1,y1,z1,x2,y2,z2."),
        ] {
            town.select(selection);
            assert_eq!(lines("/rg d inn", &town.anna()), [wrong]);
        }
    }

    #[test]
    fn overlaps_are_told_and_templates_have_no_place() {
        let town = Town::new();
        town.region("a", 0, 9);
        town.region("b", 5, 20);
        let answer = lines("/rg define c -b 8,0,8,30,9,30", &town.anna());
        assert_eq!(answer[1], "Overlaps with other regions: a, b");
        let answer = lines("/rg define base -g", &town.anna());
        assert_eq!(answer.len(), 1, "{answer:?}");
        assert_eq!(town.show("base"), "base nowhere");
        let both = lines("/rg define x -g -b 0,0,0,1,1,1", &town.anna());
        assert_eq!(both, ["-g makes a region without a place, so -b does not go with it."]);
        let global = lines("/rg define __Global__ -g", &town.anna());
        assert!(global[0].starts_with("__Global__ is the whole world"), "{global:?}");
    }

    #[test]
    fn an_unknown_owner_changes_nothing() {
        let town = Town::new();
        let answer = lines("/rg define inn Ben,Kim Nobody -b 0,0,0,1,1,1", &town.anna());
        assert_eq!(
            answer,
            ["There is no player with this name: Ben,Kim, Nobody. Nothing has changed."]
        );
        assert_eq!(town.show("inn"), "none");
    }
}
