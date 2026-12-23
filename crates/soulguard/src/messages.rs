//! What a player reads when something was refused.

use soulguard_core::decide::{Protection, Why};
use soulguard_core::view::World;
use soulguard_core::{say, store};
use soulkit::message::{Message, Tone};
use soulkit_protect::{Action, Shot};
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
    if refusal.why == Why::Setting {
        return Some(ours(Message::new("refused.setting").arg(what)));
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
        Action::Break | Action::SplitChest => "refused.what.break",
        Action::Place | Action::JoinChest => "refused.what.place",
        Action::OpenContainer | Action::OpenMinecart => "refused.what.open",
        Action::EditSign | Action::DyeSign => "refused.what.sign",
        Action::Sleep => "refused.what.sleep",
        Action::UseAnchor => "refused.what.anchor",
        Action::Light | Action::LightTnt | Action::LightCandle | Action::Shoot(Shot::Lights) => {
            "refused.what.light"
        }
        // By a player only with bone meal.
        Action::Fertilize | Action::FertilizeGround | Action::GrowTree => "refused.what.fertilize",
        Action::Rework | Action::ShearBlock | Action::ChangeFrame | Action::ChangeArmorStand => {
            "refused.what.change"
        }
        Action::TurnFrame => "refused.what.turn",
        Action::Mount => "refused.what.mount",
        Action::BreakHanging
        | Action::UseKnot
        | Action::HurtVehicle
        | Action::Shoot(Shot::Breaks) => "refused.what.break-thing",
        Action::PlaceThing | Action::PlaceVehicle | Action::SpawnBeing | Action::SpawnInFluid => {
            "refused.what.place-thing"
        }
        Action::PutOutCampfire
        | Action::PutBook
        | Action::TakeBook
        | Action::FillCauldron
        | Action::EmptyCauldron
        | Action::FillComposter
        | Action::FillPortalFrame
        | Action::UseBeing
        | Action::Trade
        | Action::LightCreeper
        | Action::GiveToAllay
        | Action::UseInteraction
        | Action::CopyBlock
        | Action::Operate
        | Action::UseWorkstation
        | Action::UseAnvil
        | Action::AdjustBlock
        | Action::PutOutCandle
        | Action::TurnStatue
        | Action::UseBlock
        | Action::Shoot(Shot::Operates) => "refused.what.use",
        Action::PressPlate
        | Action::CrossTripwire
        | Action::SetOffSensor
        | Action::TiltDripleaf
        | Action::LightOre
        | Action::Trample
        | Action::PutOutSelf
        | Action::PushBlock
        | Action::MoveItem
        | Action::TakeItem
        | Action::SoakUp
        | Action::Land
        | Action::BurstWind
        | Action::FlowWater
        | Action::FlowLava
        | Action::HardenLava
        | Action::HardenConcrete
        | Action::SpreadFire
        | Action::Burn
        | Action::LightByLava
        | Action::LightByLightning
        | Action::GrowCrop
        | Action::GrowKelp
        | Action::GrowVine
        | Action::GrowRock
        | Action::SpreadGrass
        | Action::SpreadMycelium
        | Action::SpreadMushroom
        | Action::SpreadSculk
        | Action::SettleSnow
        | Action::MeltSnow
        | Action::FreezeWater
        | Action::MeltIce
        | Action::FreezeUnderfoot
        | Action::MeltFrostedIce
        | Action::TrailSnow
        | Action::DecayLeaves
        | Action::WeatherCopper
        | Action::DryCoral
        | Action::DryFarmland
        | Action::MoistenFarmland
        | Action::Explode(_)
        | Action::HurtByBlast(_)
        | Action::HurtMonster
        | Action::MobHurtsPlayer
        | Action::Appear(_)
        | Action::MobBreaks(_)
        | Action::MobPlaces(_)
        | Action::MobChanges(_)
        | Action::DestroyThing(_)
        | Action::RollVehicle
        | Action::PushVehicle => "refused.what.other",
        Action::HurtPlayer
        | Action::HurtPlayerFrom
        | Action::HurtAnimal
        | Action::HurtTamed
        | Action::HurtVillager
        | Action::HurtCrystal
        | Action::HurtArmorStand
        | Action::HurtByFirework => "refused.what.hurt",
        Action::SplashPotion => "refused.what.potion",
        Action::MakePortal => "refused.what.portal",
    }
}
