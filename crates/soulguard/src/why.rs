//! `/soulguard why` on a server: what is in the crosshairs, which questions the handlers would ask
//! about it, and what the regions answer.

use std::sync::Arc;

use soulguard_commands::{Asked, Decided, Found, Question, Sight, explain};
use soulguard_core::decide::Protection;
use soulguard_core::view::World;
use soulkit::message::{Message, Tone};
use soulkit_protect_server::Refusal;
use soulkit_protect_server::handler::probe::{self, Deed, Target};
use soulkit_server::sdk::abi::worlds::{ray_hit, raytrace_flag};
use soulkit_server::sdk::{Ctx, Owner, Player, Result, Uuid, Vec3, WorldHandle, raw, scheduler};
use soulkit_server::{Reply, worlds};

use crate::bypass::Bypass;
use crate::permits::Permits;
use crate::worlds::key;

/// So many blocks away something is still in the crosshairs. Farther than anybody reaches, so
/// that an admin does not have to go there.
const FAR: u8 = 20;

/// Looks through the eyes in question and answers.
pub fn answer(
    (bypass, permits): (&Bypass, &Permits),
    question: Question,
    reply: Reply,
) -> Result<()> {
    let (bypass, permits) = (bypass.clone(), permits.clone());
    let eyes = Uuid::from_u128(question.eyes);
    scheduler::run_on(Owner::of_entity(eyes), 0, move |ctx| {
        let lines = look((&bypass, &permits), ctx, &question)?;
        reply.send(lines.unwrap_or_else(|| {
            let line = Message::new("admin.why.nothing").arg(FAR);
            vec![line.tone(Tone::Error)]
        }));
        Ok(())
    })?;
    Ok(())
}

/// The direction somebody looks in, one block long.
fn direction(yaw: f32, pitch: f32) -> [f64; 3] {
    let (yaw, pitch) = (f64::from(yaw).to_radians(), f64::from(pitch).to_radians());
    [
        -yaw.sin() * pitch.cos(),
        -pitch.sin(),
        yaw.cos() * pitch.cos(),
    ]
}

/// `None` if nothing is there.
fn look(
    (bypass, permits): (&Bypass, &Permits),
    ctx: &Ctx<'_>,
    question: &Question,
) -> Result<Option<Vec<Message>>> {
    let eyes = Uuid::from_u128(question.eyes);
    let from = Player::new(eyes).position()?;
    let [x, y, z] = direction(from.yaw, from.pitch).map(|part| part * f64::from(FAR));
    let to = Vec3 {
        x: from.eye.x + x,
        y: from.eye.y + y,
        z: from.eye.z + z,
    };
    // Also what nobody can bump into, as with a click.
    let what = raytrace_flag::BLOCKS | raytrace_flag::ENTITIES | raytrace_flag::OUTLINE;
    let place = ctx.world(from.world);
    let hit = place.raytrace(from.eye, to, what, eyes)?;
    let (target, sight, fitting): (_, _, &[_]) = match hit.kind {
        ray_hit::BLOCK => {
            let name = raw::blocks::state_text(place.block(hit.block)?.0)?;
            let what = name.split('[').next().unwrap_or_default().to_owned();
            let at = soulkit::pos::BlockPos::new(hit.block.x, hit.block.y, hit.block.z);
            let target = Target::Block(at, hit.face);
            (
                target,
                Sight { what, at },
                &[Asked::Break, Asked::Place, Asked::Use],
            )
        }
        ray_hit::ENTITY => {
            let being = ctx.entity(hit.entity);
            let at = worlds::block(being.location()?.pos);
            let what = being.kind()?.name()?;
            let target = Target::Being(hit.entity);
            (target, Sight { what, at }, &[Asked::Use, Asked::Hurt])
        }
        _ => return Ok(None),
    };
    // Whether somebody may all the same is asked at the server, so nothing is locked here.
    let view = bypass.worlds.view();
    let Some(world) = view.world(key(from.world)) else {
        return Ok(Some(vec![
            Message::new("region.no-world").tone(Tone::Error),
        ]));
    };
    let asked = question
        .asked
        .as_ref()
        .map_or(fitting, std::slice::from_ref);
    let catalog = Arc::clone(&bypass.known.kept().catalog());
    let id = Uuid::from_u128(question.player.id);
    let found = asked.iter().map(|&asked| {
        let deed = match asked {
            Asked::Break => Deed::Break,
            Asked::Place => Deed::Place,
            Asked::Use => Deed::Use,
            Asked::Hurt => Deed::Hurt,
        };
        let questions = probe::questions(ctx, &catalog, id, deed, (target, from.world));
        let mut cases = questions.iter().map(|question| &question.case);
        Found {
            asked,
            decided: decide(bypass, world, question.player.id, (&questions, from.world)),
            lacks: cases.find_map(|case| permits.lacks(from.world, case)),
        }
    });
    let found: Vec<_> = found.collect();
    Ok(Some(explain(world, &question.player.name, &sight, &found)))
}

/// What the first question that is refused is refused for, or else what permits the first one.
fn decide(
    bypass: &Bypass,
    world: &World,
    player: u128,
    (questions, here): (&[probe::Question], WorldHandle),
) -> Option<Decided> {
    let protection = Protection::new(world, &bypass.known);
    let mut permitted = None;
    for question in questions {
        for &place in &question.places {
            let (steps, answer) = protection.explain(&question.case, place);
            let is_excepted = answer.is_err_and(|why| {
                let refusal = Refusal {
                    world: here,
                    case: &question.case,
                    places: &question.places,
                    why,
                };
                bypass.overrules(player, &refusal)
            });
            let decided = Decided {
                steps,
                answer,
                is_excepted,
            };
            if answer.is_err() {
                return Some(decided);
            }
            permitted.get_or_insert(decided);
        }
    }
    permitted
}

#[cfg(test)]
mod tests {
    use super::direction;

    #[test]
    fn it_looks_where_the_game_does() {
        for (yaw, pitch, expected) in [
            (0.0, 0.0, [0.0, 0.0, 1.0]),
            (90.0, 0.0, [-1.0, 0.0, 0.0]),
            (-90.0, 0.0, [1.0, 0.0, 0.0]),
            (0.0, 90.0, [0.0, -1.0, 0.0]),
        ] {
            let found = direction(yaw, pitch);
            let is_near = |(a, b): (f64, f64)| (a - b).abs() < 1e-9;
            assert!(found.into_iter().zip(expected).all(is_near), "{found:?}");
        }
    }
}
