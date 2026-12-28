//! What a player reads when something was refused, and how texts of admins are filled in.

use serde_json::Value as Json;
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

/// What was refused, for `%what%` in an admin's text.
#[derive(Clone, Copy, Debug)]
pub enum What<'a> {
    /// What the player tried: the key of the words our own sentences have for it.
    Deed(&'static str),
    /// The name of a block, being or item.
    Thing(&'a str),
}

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
    pub fn fill(&self, text: &str, what: Option<What<'_>>) -> String {
        let value = |name: &str| match name {
            "what" => what.map(|what| match what {
                What::Deed(key) => self.words(key),
                What::Thing(name) => name.to_owned(),
            }),
            _ => about(self.known, self.ctx, self.player, self.world, name),
        };
        say::fill(text, value)
    }

    /// What was refused, in the language of the player. Not the words of our own sentences: in
    /// some languages those contain the "not", which an admin's sentence already has.
    fn words(&self, key: &str) -> String {
        let words = self
            .texts
            .rendered(&Message::new(alone(key)), Uuid::from_u128(self.player));
        let mut out = String::new();
        if let Ok(words) = serde_json::from_str(words.as_str()) {
            read(&words, &mut out);
        }
        out
    }

    /// Tells that something was refused at a block: the text of `flag` there, or `ours`. An
    /// empty text means silence.
    pub fn refuse(&self, at: &At<'_>, flag: Flag, ours: Message, what: Option<What<'_>>) {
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

/// The words of a finished text without its looks.
fn read(text: &Json, out: &mut String) {
    match text {
        Json::String(words) => out.push_str(words),
        Json::Array(parts) => parts.iter().for_each(|part| read(part, out)),
        Json::Object(fields) => {
            let parts = ["text", "extra"]
                .into_iter()
                .filter_map(|at| fields.get(at));
            parts.for_each(|part| read(part, out));
        }
        _ => {}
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
    let key = what(refusal.case.action);
    let what = Message::new(key);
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
    (!text.is_empty()).then(|| Message::markup(told.fill(text, Some(What::Deed(key)))))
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
        | Action::SwapDisc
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

/// The words for the same thing without a sentence of ours around them.
fn alone(what: &str) -> &'static str {
    match what {
        "refused.what.anchor" => "refused.what.anchor.alone",
        "refused.what.break" => "refused.what.break.alone",
        "refused.what.break-thing" => "refused.what.break-thing.alone",
        "refused.what.change" => "refused.what.change.alone",
        "refused.what.chat" => "refused.what.chat.alone",
        "refused.what.command" => "refused.what.command.alone",
        "refused.what.craft" => "refused.what.craft.alone",
        "refused.what.drop" => "refused.what.drop.alone",
        "refused.what.ender-chest" => "refused.what.ender-chest.alone",
        "refused.what.fertilize" => "refused.what.fertilize.alone",
        "refused.what.hurt" => "refused.what.hurt.alone",
        "refused.what.light" => "refused.what.light.alone",
        "refused.what.mount" => "refused.what.mount.alone",
        "refused.what.open" => "refused.what.open.alone",
        "refused.what.place" => "refused.what.place.alone",
        "refused.what.place-thing" => "refused.what.place-thing.alone",
        "refused.what.portal" => "refused.what.portal.alone",
        "refused.what.potion" => "refused.what.potion.alone",
        "refused.what.sign" => "refused.what.sign.alone",
        "refused.what.sleep" => "refused.what.sleep.alone",
        "refused.what.throw" => "refused.what.throw.alone",
        "refused.what.trade" => "refused.what.trade.alone",
        "refused.what.turn" => "refused.what.turn.alone",
        "refused.what.use" => "refused.what.use.alone",
        "refused.what.use-portal" => "refused.what.use-portal.alone",
        "refused.what.workbench" => "refused.what.workbench.alone",
        _ => "refused.what.other.alone",
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    #[test]
    fn everything_that_can_be_refused_has_words_for_the_texts_of_admins() {
        let file = include_str!("../../../lang/refused/en_us.json");
        let texts: BTreeMap<String, String> = serde_json::from_str(file).unwrap();
        let keys = texts
            .keys()
            .filter_map(|key| key.strip_prefix("soulguard.refused.what."));
        for what in keys.filter(|what| !what.contains('.')) {
            let key = format!("refused.what.{what}");
            assert_eq!(alone(&key), format!("{key}.alone"));
        }
    }

    #[test]
    fn of_a_finished_text_only_the_words_are_read() {
        let text = serde_json::json!({
            "text": "", "italic": false, "extra": ["break ", { "text": "blocks", "color": "red" }],
        });
        let mut out = String::new();
        read(&text, &mut out);
        assert_eq!(out, "break blocks");
    }
}
