//! What a player reads when something was refused.

use soulguard_core::decide::{Protection, Why};
use soulguard_core::view::World;
use soulguard_core::{say, store};
use soulkit::message::{Message, Tone};
use soulkit_protect::Action;
use soulkit_protect_server::Refusal;
use soulkit_server::sdk::{Ctx, Uuid};

use crate::identity::Known;
use crate::plugin::SoulGuard;

/// The text for a refusal; `None` if an admin wants silence there.
pub fn refused(
    plugin: &SoulGuard,
    ctx: &Ctx<'_>,
    world: &World,
    player: u128,
    refusal: &Refusal<'_, Why>,
) -> Option<Message> {
    let what = Message::new(what(refusal.case.action));
    if refusal.why == Why::Closed {
        return Some(ours(Message::new("refused.closed")));
    }
    let protection = Protection::new(world, &plugin.known);
    let Some(text) = protection.deny_message(refusal.case, refusal.places) else {
        return Some(ours(Message::new("refused.here").arg(what)));
    };
    let value = |name: &str| match name {
        "what" => Some(plugin.kit.texts().plain(&what)),
        _ => about(&plugin.known, ctx, player, &world.name, name),
    };
    (!text.is_empty()).then(|| Message::markup(say::fill(text, value)))
}

/// What stands in the texts of regions for a name between two `%`, about a player and the world
/// they are in.
pub fn about(
    known: &Known,
    ctx: &Ctx<'_>,
    player: u128,
    world: &str,
    name: &str,
) -> Option<String> {
    let players = &known.kept().players;
    match name {
        "name" => players.get(player).map(|online| online.name().to_owned()),
        "world" => Some(world.to_owned()),
        "online" => Some(players.count().to_string()),
        "id" => Some(store::uuid(player)),
        "health" => {
            let health = ctx.player(Uuid::from_u128(player)).health().ok()?;
            Some(health.round().to_string())
        }
        _ => None,
    }
}

/// Our own texts begin with a word in red, and the rest is grey.
fn ours(text: Message) -> Message {
    let head = Message::new("refused.head").tone(Tone::Error);
    Message::join([head, Message::text(" "), text.tone(Tone::Quiet)])
}

/// What was refused, as part of a sentence. Only actions players know of are ever told.
const fn what(action: Action) -> &'static str {
    match action {
        Action::Break => "refused.what.break",
        Action::Place => "refused.what.place",
        Action::OpenContainer => "refused.what.open",
        Action::EditSign => "refused.what.sign",
        Action::Sleep => "refused.what.sleep",
        Action::UseAnchor => "refused.what.anchor",
        Action::Operate
        | Action::UseWorkstation
        | Action::UseAnvil
        | Action::AdjustBlock
        | Action::PutOutCandle
        | Action::TurnStatue
        | Action::UseBlock => "refused.what.use",
        Action::PressPlate
        | Action::CrossTripwire
        | Action::SetOffSensor
        | Action::TiltDripleaf
        | Action::LightOre
        | Action::Trample
        | Action::PushBlock
        | Action::Explode => "refused.what.other",
    }
}
