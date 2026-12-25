//! What a player reads when something was refused, and how texts of admins are filled in.

use soulguard_core::decide::{Acting, Protection, Why};
use soulguard_core::flag::{Flag, Value};
use soulguard_core::rule::movement::At;
use soulguard_core::settings::Show;
use soulguard_core::view::World;
use soulguard_core::{say, store};
use soulkit::message::{Content, Message, Tone};
use soulkit::pos::BlockPos;
use soulkit_protect::{Action, Shot};
use soulkit_protect_server::Refusal;
use soulkit_server::Texts;
use soulkit_server::sdk::{Ctx, Player, Uuid, Vec3, WorldHandle};

use crate::identity::Known;
use crate::plugin::SoulGuard;
use crate::worlds::{Worlds, key};

/// Whom a text is for, and what it can name.
#[derive(Clone, Copy)]
pub struct Told<'a> {
    pub texts: &'a Texts,
    pub known: &'a Known,
    pub ctx: &'a Ctx<'a>,
    pub player: u128,
    /// The name of the world.
    pub world: &'a str,
}

impl Told<'_> {
    /// An admin's text with its placeholders filled in; `what` was refused.
    pub fn fill(&self, text: &str, what: Option<&Message>) -> String {
        let value = |name: &str| match name {
            "what" => what.map(|what| self.texts.plain(what)),
            _ => about(self.known, self.ctx, self.player, self.world, name),
        };
        say::fill(text, value)
    }

    /// Tells that something was refused at a block: the text of `flag` there, or `ours`. An
    /// empty text means silence.
    pub fn refuse(&self, at: &At<'_>, flag: Flag, ours: Message, what: Option<&Message>) {
        let acting = Acting::player(self.player, self.known);
        let message = match at.here().value(flag, &acting) {
            Some(Value::Text(text)) if text.is_empty() => return,
            Some(Value::Text(text)) => Message::markup(self.fill(text, what)),
            _ => self::ours(ours),
        };
        self.show(at.world.settings.refusals.show, &message);
    }

    /// Shows a refusal where the settings want it.
    pub fn show(&self, show: Show, message: &Message) {
        if show == Show::Nowhere {
            return;
        }
        let uuid = Uuid::from_u128(self.player);
        let to = Player::new(uuid);
        // What an admin has written speaks for itself, without our name in front of it.
        let is_ours = !matches!(message.content, Content::Markup(_));
        let text = if show == Show::Chat && is_ours {
            self.texts.answer(message, Some(uuid))
        } else {
            self.texts.text(message, Some(uuid))
        };
        // Whoever leaves in this moment reads nothing.
        let _ = match show {
            Show::ActionBar => to.action_bar(text),
            Show::Chat | Show::Nowhere => to.send(text),
        };
    }
}

/// Tells a player what an admin has written, without our name in front of it.
pub fn as_written(texts: &Texts, player: u128, text: String) {
    let uuid = Uuid::from_u128(player);
    // Whoever leaves in this moment reads nothing.
    let _ = Player::new(uuid).send(texts.text(&Message::markup(text), Some(uuid)));
}

/// A little smoke where something was refused, for the player alone, if the world wants it.
pub fn smoke(worlds: &Worlds, world: WorldHandle, player: u128, at: BlockPos) {
    let is_wanted = |world: &World| world.settings.use_particle_effects;
    if worlds.with(key(world), is_wanted) != Some(true) {
        return;
    }
    let vec = |[x, y, z]: [f64; 3]| Vec3 { x, y, z };
    let at = vec([at.x, at.y, at.z].map(|block| f64::from(block) + 0.5));
    let spread = vec([0.4; 3]);
    let to = Player::new(Uuid::from_u128(player));
    // Whoever leaves in this moment sees nothing.
    let _ = to.particles("minecraft:smoke", at, spread, 0.0, 12);
}

/// The text for a refusal; `None` if an admin wants silence there.
pub fn refused(
    plugin: &SoulGuard,
    told: &Told<'_>,
    world: &World,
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
    (!text.is_empty()).then(|| Message::markup(told.fill(text, Some(&what))))
}

/// What the staff reads about players who come and go.
pub fn notice(text: Message) -> Message {
    text.tone(Tone::Quiet)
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

/// Our own text for a refusal.
pub fn ours(text: Message) -> Message {
    text.tone(Tone::Error)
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
        Action::Drop => "refused.what.drop",
        Action::PressPlate
        | Action::CrossTripwire
        | Action::SetOffSensor
        | Action::TiltDripleaf
        | Action::LightOre
        | Action::Trample
        | Action::PutOutSelf
        | Action::PickUp
        | Action::PushBlock
        | Action::MoveItem
        | Action::TakeItem
        | Action::CarryItem
        | Action::SoakUp
        | Action::Land
        | Action::BurstWind
        | Action::FlowWater
        | Action::FlowLava
        | Action::JumpEgg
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
        | Action::PushByBlast(_)
        | Action::PushWithMace
        | Action::HurtMonster
        | Action::MobHurtsPlayer
        | Action::Appear(_)
        | Action::MobBreaks(_)
        | Action::MobPlaces(_)
        | Action::MobChanges(_)
        | Action::LeaveCobwebs
        | Action::Fish
        | Action::DestroyThing(_)
        | Action::RollVehicle
        | Action::PushVehicle => "refused.what.other",
        Action::HurtPlayer
        | Action::BlowUpPlayer
        | Action::HurtPlayerFrom
        | Action::HurtAnimal
        | Action::HurtTamed
        | Action::HurtVillager
        | Action::HurtCrystal
        | Action::HurtArmorStand
        | Action::HurtByFirework => "refused.what.hurt",
        Action::SplashPotion => "refused.what.potion",
        Action::MakePortal | Action::LightPortal => "refused.what.portal",
        Action::EnterPortal(_) => "refused.what.use-portal",
        Action::Trade => "refused.what.trade",
        Action::OpenEnderChest => "refused.what.ender-chest",
    }
}
