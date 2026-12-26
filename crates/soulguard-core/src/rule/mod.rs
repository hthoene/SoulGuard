//! What regions want to know about each action: which flags it asks.
//!
//! One file per topic. A new [`Action`] gets its line in [`of`], which has no arm for the rest on
//! purpose.
//!
//! An action asks one or several [`Question`]s, and each has to be permitted. In section 5 of the
//! specification a comma separates the flags of one question and a plus the questions.
//!
//! Settings have two ways to change that: some choose another rule in [`of`], others forbid an
//! action in the whole world before any region is asked, see [`forbidden`].

pub mod access;
mod beings;
mod blocks;
pub mod chat;
pub mod entering;
mod explosions;
mod extra;
mod fighting;
mod forbid;
pub mod halt;
pub mod items;
mod machines;
mod mobs;
pub mod movement;
mod nature;
pub mod passing;
pub mod potions;
mod using;
pub mod weather;

use soulkit_protect::{Action, Gate, Origin, Shot};

use crate::flag::{BUILD, Flag, FlagSet, PASSTHROUGH};
use crate::settings::Settings;

pub use forbid::{Forbidden, forbidden};

/// What an action asks.
#[derive(Clone, Copy, Debug)]
pub struct Rule {
    /// Asked at each place. None at all: always permitted.
    pub questions: &'static [Question],
    /// Asked once where the action comes from; a refusal there refuses all of it. Of an explosion it
    /// keeps all blocks, and the rest happens, unless `stops` is set.
    pub source: &'static [Question],
    /// Everything that can matter for one of the questions.
    pub(crate) flags: FlagSet,
    /// Whether membership matters.
    pub(crate) asks_build: bool,
    /// Whether one place where a question of the source refuses keeps all others as well.
    pub(crate) is_strict: bool,
    /// Whether there is no explosion at all where the source refuses.
    pub(crate) stops: bool,
    /// Which lists of types it asks besides.
    pub(crate) lists: Lists,
}

/// Flags with lists of types that have a say in an action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lists {
    /// None.
    Nothing,
    /// Each refuses the beings it names, whoever is behind them.
    Beings(&'static [Flag]),
    /// None, but candles that wind blows out have questions of their own.
    Candles(&'static [Question]),
    /// They decide about the blocks they name before any question, only for players.
    Blocks {
        /// Permits them.
        allow: Flag,
        /// Refuses them.
        deny: Flag,
    },
}

/// One deny among its flags refuses. Otherwise one allow permits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Question {
    /// Its flags.
    pub flags: &'static [Flag],
    /// What decides if none of them does.
    pub otherwise: Otherwise,
}

/// What decides where no flag of a question does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Otherwise {
    /// Whether the subject may build there.
    Build,
    /// Nothing: it is permitted.
    Permitted,
}

/// Nobody can forbid it.
static FREE: Rule = Rule::new(&[]);

/// The rule of an action in a world with these settings.
#[inline]
pub fn of(action: Action, settings: &Settings) -> &'static Rule {
    match action {
        Action::Break => &blocks::BREAK,
        Action::Place => &blocks::PLACE,
        Action::LeaveCobwebs => &blocks::COME,
        Action::MakePortal if settings.regions.nether_portal_protection => &extra::BUILD_PORTAL,
        Action::MakePortal | Action::LightPortal => &extra::USE_PORTALS,
        Action::EnterPortal(Gate::Nether) if settings.extra_flags.nether_portals_also_using => {
            &extra::USE_PORTALS
        }
        Action::Operate | Action::PressPlate | Action::CrossTripwire | Action::SetOffSensor => {
            &using::OPERATE
        }
        Action::OpenContainer | Action::TakeBook => &using::OPEN_CONTAINER,
        Action::UseAnvil => &using::USE_ANVIL_BLOCK,
        Action::OpenEnderChest => &extra::OPEN_ENDER_CHEST,
        Action::AdjustBlock | Action::PutOutCandle | Action::EditSign | Action::PutOutSelf => {
            &using::ADJUST
        }
        Action::Light => &using::LIGHT,
        Action::LightTnt => &using::LIGHT_TNT,
        Action::LightCandle => &using::LIGHT_CANDLE,
        Action::DyeSign => &using::DYE_SIGN,
        Action::PutBook => &using::PUT_BOOK,
        Action::Fertilize
        | Action::FertilizeGround
        | Action::ShearBlock
        | Action::PutOutCampfire
        | Action::SpawnBeing
        | Action::FillCauldron => &using::ADD,
        Action::EmptyCauldron => &using::EMPTY_CAULDRON,
        Action::Rework | Action::FillComposter | Action::TurnStatue => &using::REWORK,
        Action::FillPortalFrame | Action::LightOre => &using::REPLACE,
        Action::Sleep => &using::SLEEP_IN_BED,
        Action::UseAnchor => &using::USE_ANCHOR,
        Action::UseBlock => &using::USE_BLOCK,
        Action::TiltDripleaf => &using::TILT_DRIPLEAF,
        Action::Trample => &using::TRAMPLE,
        Action::UseBeing | Action::UseInteraction => &beings::USE,
        Action::Trade if settings.strict.trading => &extra::TRADE_STRICTLY,
        Action::Trade => &extra::TRADE,
        Action::Mount => &beings::MOUNT,
        Action::TurnFrame => &beings::TURN_FRAME,
        Action::PlaceVehicle => &beings::PLACE_VEHICLE,
        Action::GiveToAllay
        | Action::OpenMinecart
        | Action::ChangeArmorStand
        | Action::ChangeFrame
        | Action::UseKnot
        | Action::BreakHanging
        | Action::HurtArmorStand
        | Action::HurtCrystal => &beings::ONLY_BUILDERS,
        Action::PlaceThing => &beings::PLACE_THING,
        Action::PickUp => &items::PICK_UP,
        Action::Drop => &items::DROP,
        Action::PushBlock => &machines::PUSH_BLOCK,
        Action::MoveItem if settings.event_handling.ignore_hopper_item_move_events => &FREE,
        Action::MoveItem => &machines::MOVE_ITEM,
        Action::Land | Action::GrowTree => &machines::COME,
        Action::BurstWind => &machines::BURST_WIND,
        Action::FlowWater => nature::flow(settings, &nature::FLOW_WATER),
        Action::FlowLava => nature::flow(settings, &nature::FLOW_LAVA),
        Action::HardenLava => &nature::HARDEN_LAVA,
        // What the original does not ask unless a setting wants it.
        Action::JoinChest if settings.strict.double_chests => &blocks::PLACE,
        Action::SplitChest if settings.strict.double_chests => &blocks::BREAK,
        Action::SpawnInFluid if settings.strict.spawn_eggs_on_fluids => &using::ADD,
        Action::TakeItem if settings.strict.hoppers_taking_items => &machines::MOVE_ITEM,
        Action::CarryItem if settings.strict.copper_golems => &machines::MOVE_ITEM,
        Action::SwapDisc if settings.strict.jukeboxes => &machines::MOVE_ITEM,
        Action::SoakUp if settings.strict.sponges => &blocks::GO,
        Action::JumpEgg if settings.strict.dragon_eggs => &machines::COME,
        Action::LightCreeper if settings.strict.lighting_creepers => &using::LIGHT,
        Action::PushVehicle if settings.strict.pushing_vehicles => &beings::MOUNT,
        Action::UseWorkstation
        | Action::CopyBlock
        | Action::Fish
        | Action::JoinChest
        | Action::SplitChest
        | Action::SpawnInFluid
        | Action::TakeItem
        | Action::CarryItem
        | Action::SwapDisc
        | Action::SoakUp
        | Action::JumpEgg
        | Action::LightCreeper
        | Action::EnterPortal(_)
        | Action::HardenConcrete
        | Action::HurtMonster
        | Action::RollVehicle
        | Action::PushVehicle => &FREE,
        Action::SpreadFire | Action::Burn => nature::frequent(settings, &nature::SPREAD_FIRE),
        Action::LightByLava => nature::frequent(settings, &nature::LIGHT_BY_LAVA),
        Action::LightByLightning => &nature::LIGHT_BY_LIGHTNING,
        Action::GrowCrop => nature::spread(settings, &nature::GROW_CROP),
        Action::GrowKelp => &nature::GROW_KELP,
        Action::GrowVine => nature::spread(settings, &nature::GROW_VINE),
        Action::GrowRock => &nature::GROW_ROCK,
        Action::SpreadGrass => nature::spread(settings, &nature::SPREAD_GRASS),
        Action::SpreadMycelium => nature::spread(settings, &nature::SPREAD_MYCELIUM),
        Action::SpreadMushroom => nature::spread(settings, &nature::SPREAD_MUSHROOM),
        Action::SpreadSculk => nature::spread(settings, &nature::SPREAD_SCULK),
        Action::SettleSnow => &nature::SETTLE_SNOW,
        Action::MeltSnow => &nature::MELT_SNOW,
        Action::FreezeWater => &nature::FREEZE_WATER,
        Action::MeltIce => &nature::MELT_ICE,
        Action::FreezeUnderfoot => &nature::FREEZE_UNDERFOOT,
        Action::MeltFrostedIce => &nature::MELT_FROSTED_ICE,
        Action::TrailSnow => &nature::TRAIL_SNOW,
        Action::DecayLeaves => &nature::DECAY_LEAVES,
        Action::WeatherCopper => &nature::WEATHER_COPPER,
        Action::DryCoral => &nature::DRY_CORAL,
        Action::DryFarmland => &nature::DRY_FARMLAND,
        Action::MoistenFarmland => &nature::MOISTEN_FARMLAND,
        Action::Explode(blast) => explosions::explode(blast, settings),
        Action::HurtByBlast(blast) => explosions::hurt(blast, settings),
        Action::PushByBlast(blast) => explosions::push(blast, settings),
        Action::HurtPlayer | Action::BlowUpPlayer => &fighting::PLAYER,
        Action::PushWithMace => &fighting::SMASH,
        Action::HurtPlayerFrom => &fighting::PLAYER_FROM,
        Action::HurtAnimal | Action::HurtTamed | Action::HurtVillager => &fighting::ANIMAL,
        Action::HurtVehicle => &fighting::VEHICLE,
        Action::MobHurtsPlayer => &fighting::BY_MOB,
        Action::HurtByFirework => &fighting::BY_FIREWORK,
        Action::SplashPotion => &fighting::SPLASH,
        Action::Appear(Origin::Tame) if settings.mobs.allow_tamed_spawns => &FREE,
        Action::Appear(Origin::Plugin) if !settings.mobs.block_plugin_spawning => &FREE,
        Action::Appear(_) => &mobs::APPEAR,
        Action::MobBreaks(mob) => mobs::breaks(mob),
        Action::MobPlaces(mob) => mobs::places(mob),
        Action::MobChanges(mob) => mobs::changes(mob),
        Action::DestroyThing(thing) => mobs::destroys(thing),
        Action::Shoot(Shot::Operates) => &fighting::SHOOT_ON,
        Action::Shoot(Shot::Breaks) => &fighting::SHOOT_DOWN,
        Action::Shoot(Shot::Lights) => &fighting::SHOOT_ALIGHT,
    }
}

/// Whether an action only uses something that is there. `interaction-whitelist` is about these.
/// Not among them is what breaks, places or makes something else of a block, by whatever item.
pub const fn is_use(action: Action) -> bool {
    matches!(
        action,
        Action::Operate
            | Action::OpenContainer
            | Action::UseAnvil
            | Action::AdjustBlock
            | Action::PutOutCandle
            | Action::EditSign
            | Action::TakeBook
            | Action::TurnStatue
            | Action::Sleep
            | Action::UseAnchor
            | Action::UseBlock
            | Action::PressPlate
            | Action::CrossTripwire
            | Action::SetOffSensor
            | Action::TiltDripleaf
            | Action::UseBeing
            | Action::GiveToAllay
            | Action::Mount
            | Action::OpenMinecart
            | Action::UseInteraction
            | Action::ChangeArmorStand
            | Action::TurnFrame
            | Action::ChangeFrame
            | Action::UseKnot
    )
}

impl Question {
    /// These flags, then membership.
    pub const fn build(flags: &'static [Flag]) -> Self {
        Self {
            flags,
            otherwise: Otherwise::Build,
        }
    }

    /// Only these flags.
    pub const fn flags(flags: &'static [Flag]) -> Self {
        Self {
            flags,
            otherwise: Otherwise::Permitted,
        }
    }
}

impl Rule {
    /// The rule with these questions at each place.
    pub const fn new(questions: &'static [Question]) -> Self {
        Self::with_source(questions, &[])
    }

    /// The same with questions about where it comes from.
    pub const fn with_source(questions: &'static [Question], source: &'static [Question]) -> Self {
        let mut flags = FlagSet::EMPTY;
        let mut asks_build = false;
        let all = [questions, source];
        let mut list = 0;
        while list < all.len() {
            let mut i = 0;
            while i < all[list].len() {
                let question = &all[list][i];
                flags = flags.union(&FlagSet::of(question.flags));
                asks_build |= matches!(question.otherwise, Otherwise::Build);
                i += 1;
            }
            list += 1;
        }
        if asks_build {
            flags = flags.with(BUILD).with(PASSTHROUGH);
        }
        Self {
            questions,
            source,
            flags,
            asks_build,
            is_strict: false,
            stops: false,
            lists: Lists::Nothing,
        }
    }

    /// Where a question of the source refuses one place, none of the others is touched either.
    const fn all_or_nothing(mut self) -> Self {
        self.is_strict = true;
        self
    }

    /// Where the source refuses, it neither hurts nor pushes anybody.
    const fn stopping(mut self) -> Self {
        self.stops = true;
        self
    }

    /// The same, but asks this at candles; none of it needs a flag the others do without.
    const fn at_candles(mut self, questions: &'static [Question]) -> Self {
        self.lists = Lists::Candles(questions);
        self
    }

    /// The same, but refuses the beings these flags name.
    const fn but_not(mut self, lists: &'static [Flag]) -> Self {
        self.flags = self.flags.union(&FlagSet::of(lists));
        self.lists = Lists::Beings(lists);
        self
    }

    /// The same, but these flags decide about the blocks they name.
    const fn unless_listed(mut self, allow: Flag, deny: Flag) -> Self {
        self.flags = self.flags.with(allow).with(deny);
        self.lists = Lists::Blocks { allow, deny };
        self
    }

    /// Whether nobody can forbid it, also where the regions are not known.
    #[inline]
    pub(crate) const fn is_free(&self) -> bool {
        self.questions.is_empty() && self.source.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use soulkit_protect::{Blast, Mob, Thing};

    use super::*;

    /// The flags of a question as section 5 of the specification writes them.
    fn names(question: &Question) -> String {
        let flags: Vec<_> = question.flags.iter().map(|flag| flag.name()).collect();
        flags.join(", ")
    }

    fn written(action: Action) -> String {
        let questions = of(action, &Settings::default()).questions;
        questions.iter().map(names).collect::<Vec<_>>().join(" + ")
    }

    #[test]
    fn using_asks_the_flags_of_the_specification() {
        for (action, flags) in [
            (Action::Operate, "interact, use"),
            (Action::PressPlate, "interact, use"),
            (Action::CrossTripwire, "interact, use"),
            (Action::SetOffSensor, "interact, use"),
            (Action::OpenContainer, "chest-access"),
            (Action::TakeBook, "chest-access"),
            (Action::UseAnvil, "use-anvil"),
            (Action::AdjustBlock, ""),
            (Action::PutOutCandle, ""),
            (Action::EditSign, ""),
            (Action::PutOutSelf, ""),
            (Action::DyeSign, " + block-place"),
            (Action::LightCandle, " + block-place, lighter"),
            (Action::Light, "block-place, lighter"),
            (Action::LightTnt, "interact, tnt"),
            (Action::PutBook, "interact, use + block-place"),
            (Action::PutOutCampfire, "interact + block-place"),
            (Action::FillCauldron, "interact + block-place"),
            (Action::ShearBlock, "interact + block-place"),
            (Action::Fertilize, "interact + block-place"),
            (Action::FertilizeGround, "interact + block-place"),
            (Action::SpawnBeing, "interact + block-place"),
            (Action::EmptyCauldron, "interact + block-break"),
            (Action::Rework, "interact + block-place + block-break"),
            (
                Action::FillComposter,
                "interact + block-place + block-break",
            ),
            (Action::TurnStatue, "interact + block-place + block-break"),
            (Action::FillPortalFrame, "block-place + block-break"),
            (Action::LightOre, "block-place + block-break"),
            (Action::Sleep, "interact, sleep"),
            (Action::UseAnchor, "interact, respawn-anchors"),
            (Action::UseBlock, "interact"),
            (Action::TiltDripleaf, "use-dripleaf"),
            (Action::Trample, "block-trampling"),
            (Action::UseBeing, "interact"),
            (Action::UseInteraction, "interact"),
            (Action::Mount, "interact, ride"),
            (Action::TurnFrame, "item-frame-rotation"),
            (Action::PlaceVehicle, "vehicle-place"),
            (Action::OpenMinecart, ""),
            (Action::ChangeFrame, ""),
            (Action::BreakHanging, ""),
            (Action::ChangeArmorStand, ""),
            (Action::PlaceThing, ""),
            (Action::GiveToAllay, ""),
        ] {
            assert_eq!(written(action), flags, "{action:?}");
            assert!(of(action, &Settings::default()).asks_build, "{action:?}");
        }
        for (action, flags) in [
            (Action::PickUp, "item-pickup"),
            (Action::Drop, "item-drop"),
            (Action::Trade, "villager-trade"),
            (Action::OpenEnderChest, "enderchest-access"),
            (Action::LightPortal, "nether-portals"),
        ] {
            assert_eq!(written(action), flags, "{action:?}");
            assert!(!of(action, &Settings::default()).asks_build, "{action:?}");
        }
        for action in [
            Action::UseWorkstation,
            Action::LightCreeper,
            Action::EnterPortal(Gate::Nether),
            Action::CopyBlock,
        ] {
            assert!(of(action, &Settings::default()).is_free(), "{action:?}");
        }
    }

    #[test]
    fn a_strict_world_asks_what_others_let_pass() {
        let mut strict = Settings::default();
        strict.strict.double_chests = true;
        strict.strict.spawn_eggs_on_fluids = true;
        strict.strict.trading = true;
        strict.strict.lighting_creepers = true;
        strict.strict.pushing_vehicles = true;
        strict.strict.sponges = true;
        strict.strict.hoppers_taking_items = true;
        strict.strict.copper_golems = true;
        strict.strict.jukeboxes = true;
        strict.strict.dragon_eggs = true;
        for (action, like) in [
            (Action::JoinChest, Action::Place),
            (Action::SplitChest, Action::Break),
            (Action::SpawnInFluid, Action::SpawnBeing),
            (Action::LightCreeper, Action::Light),
            (Action::PushVehicle, Action::Mount),
            (Action::TakeItem, Action::MoveItem),
            (Action::CarryItem, Action::MoveItem),
            (Action::SwapDisc, Action::MoveItem),
            (Action::JumpEgg, Action::Land),
        ] {
            assert!(of(action, &Settings::default()).is_free(), "{action:?}");
            assert!(std::ptr::eq(of(action, &strict), of(like, &strict)));
        }
        assert!(of(Action::SoakUp, &strict).asks_build);
        let trade = of(Action::Trade, &strict).questions.iter().map(names);
        assert_eq!(trade.collect::<Vec<_>>(), ["villager-trade", "interact"]);
    }

    #[test]
    fn machines_and_nature_ask_the_flags_of_the_specification() {
        let mut settings = Settings::default();
        settings.regions.high_frequency_flags = true;
        for (action, flags) in [
            (Action::PushBlock, "pistons + "),
            (Action::MoveItem, "chest-access"),
            (Action::Land, "block-place"),
            (Action::GrowTree, "block-place"),
            (Action::BurstWind, "wind-charge-burst"),
            (Action::FlowWater, "water-flow"),
            (Action::FlowLava, "lava-flow"),
            (Action::HardenLava, "lava-harden"),
            (Action::HardenConcrete, ""),
            (Action::SpreadFire, "fire-spread"),
            (Action::Burn, "fire-spread"),
            (Action::LightByLava, "lava-fire"),
            (Action::LightByLightning, "lightning"),
            (Action::GrowCrop, "crop-growth"),
            (Action::GrowKelp, "vine-growth"),
            (Action::GrowVine, "vine-growth"),
            (Action::GrowRock, "rock-growth"),
            (Action::SpreadGrass, "grass-growth"),
            (Action::SpreadMycelium, "mycelium-spread"),
            (Action::SpreadMushroom, "mushroom-growth"),
            (Action::SpreadSculk, "sculk-growth"),
            (Action::SettleSnow, "snow-fall"),
            (Action::MeltSnow, "snow-melt"),
            (Action::FreezeWater, "ice-form"),
            (Action::MeltIce, "ice-melt"),
            (Action::FreezeUnderfoot, "frostwalker + frosted-ice-form"),
            (Action::MeltFrostedIce, "frosted-ice-melt"),
            (Action::TrailSnow, "snowman-trails"),
            (Action::DecayLeaves, "leaf-decay"),
            (Action::WeatherCopper, "copper-fade"),
            (Action::DryCoral, "coral-fade"),
            (Action::DryFarmland, "soil-dry"),
            (Action::MoistenFarmland, "moisture-change"),
        ] {
            let rule = of(action, &settings);
            let written: Vec<_> = rule.questions.iter().map(names).collect();
            assert_eq!(written.join(" + "), flags, "{action:?}");
        }
    }

    #[test]
    fn fighting_asks_the_flags_of_the_specification() {
        for (action, flags) in [
            (Action::HurtPlayer, "pvp"),
            (Action::HurtPlayerFrom, "pvp"),
            (Action::HurtAnimal, "damage-animals"),
            (Action::HurtTamed, "damage-animals"),
            (Action::HurtVillager, "damage-animals"),
            (Action::HurtArmorStand, ""),
            (Action::HurtCrystal, ""),
            (Action::HurtVehicle, "vehicle-destroy"),
            (Action::MobHurtsPlayer, "mob-damage"),
            (Action::HurtByFirework, "firework-damage"),
            (Action::SplashPotion, "potion-splash"),
            (Action::Shoot(Shot::Operates), "interact, use"),
            (Action::Shoot(Shot::Breaks), "block-break"),
            (Action::Shoot(Shot::Lights), "block-place, lighter"),
            (Action::Appear(Origin::Nature), "mob-spawning"),
            (
                Action::MobBreaks(Mob::Enderman),
                "enderman-grief + block-break",
            ),
            (
                Action::MobPlaces(Mob::Enderman),
                "enderman-grief + block-place",
            ),
            (
                Action::MobBreaks(Mob::Ravager),
                "ravager-grief + block-break",
            ),
            (
                Action::MobBreaks(Mob::Wither),
                "wither-damage + block-break",
            ),
            (Action::MobChanges(Mob::Other), "block-place + block-break"),
            (Action::LeaveCobwebs, "block-place"),
            (Action::MakePortal, "nether-portals + block-place"),
            (
                Action::DestroyThing(Thing::Frame),
                "entity-item-frame-destroy + ",
            ),
            (
                Action::DestroyThing(Thing::Painting),
                "entity-painting-destroy + ",
            ),
            (Action::DestroyThing(Thing::ArmorStand), ""),
            (
                Action::Explode(Blast::Creeper),
                "creeper-explosion + block-break",
            ),
            (Action::Explode(Blast::Tnt), "block-break, tnt"),
            (
                Action::Explode(Blast::Fireball),
                "ghast-fireball + block-break",
            ),
            (
                Action::Explode(Blast::WitherSkull),
                "ghast-fireball + block-break",
            ),
            (
                Action::Explode(Blast::Wither),
                "wither-damage + block-break",
            ),
            (
                Action::Explode(Blast::Dragon),
                "enderdragon-block-damage + block-break",
            ),
            (
                Action::Explode(Blast::Breeze),
                "breeze-charge-explosion, interact, use",
            ),
            (
                Action::Explode(Blast::WindCharge),
                "interact, use, wind-charge-burst",
            ),
            (Action::Explode(Blast::Gust), "block-break, other-explosion"),
            (
                Action::Explode(Blast::Crystal),
                "other-explosion + block-break",
            ),
            (Action::HurtByBlast(Blast::Creeper), "creeper-explosion"),
            (
                Action::PushByBlast(Blast::Breeze),
                "breeze-charge-explosion",
            ),
            (Action::BlowUpPlayer, "pvp"),
        ] {
            assert_eq!(written(action), flags, "{action:?}");
        }
        for action in [
            Action::Fish,
            Action::HurtMonster,
            Action::RollVehicle,
            Action::HurtByBlast(Blast::Tnt),
            Action::HurtByBlast(Blast::WindCharge),
            Action::HurtByBlast(Blast::Gust),
            Action::PushByBlast(Blast::Creeper),
            Action::PushByBlast(Blast::Tnt),
            Action::PushByBlast(Blast::WindCharge),
        ] {
            assert!(of(action, &Settings::default()).is_free(), "{action:?}");
        }
    }

    #[test]
    fn some_rules_depend_on_settings() {
        let mut settings = Settings::default();
        settings.regions.explosion_flags_block_entity_damage = false;
        assert!(of(Action::HurtByBlast(Blast::Creeper), &settings).is_free());
        settings.strict.explosions = true;
        assert!(of(Action::HurtByBlast(Blast::Tnt), &settings).is_free());
        settings.regions.explosion_flags_block_entity_damage = true;
        for action in [
            Action::HurtByBlast(Blast::Tnt),
            Action::PushByBlast(Blast::Tnt),
        ] {
            assert!(!of(action, &settings).is_free(), "{action:?}");
        }
        settings.regions.nether_portal_protection = false;
        assert!(!of(Action::MakePortal, &settings).asks_build);
        settings.extra_flags.nether_portals_also_using = true;
        assert!(!of(Action::EnterPortal(Gate::Nether), &settings).is_free());
        assert!(of(Action::EnterPortal(Gate::End), &settings).is_free());
        let tame = Action::Appear(Origin::Tame);
        assert!(of(tame, &settings).is_free());
        settings.mobs.allow_tamed_spawns = false;
        assert!(!of(tame, &settings).is_free());
        let frequent = [
            Action::FlowWater,
            Action::FlowLava,
            Action::SpreadFire,
            Action::Burn,
            Action::LightByLava,
        ];
        settings.regions.protect_against_liquid_flow = true;
        for action in frequent {
            assert!(of(action, &settings).is_free(), "{action:?}");
        }
        settings.regions.high_frequency_flags = true;
        for action in frequent {
            let is_flow = matches!(action, Action::FlowWater | Action::FlowLava);
            let rule = of(action, &settings);
            assert!(!rule.is_free() && rule.asks_build == is_flow, "{action:?}");
        }
        let spreading = [
            Action::GrowCrop,
            Action::GrowVine,
            Action::SpreadGrass,
            Action::SpreadMycelium,
            Action::SpreadMushroom,
            Action::SpreadSculk,
        ];
        for is_strict in [false, true] {
            settings.strict.spreading = is_strict;
            let asks_build = |&action: &Action| of(action, &settings).asks_build;
            let asking = spreading.iter().filter(|action| asks_build(action));
            assert_eq!(asking.count(), if is_strict { 6 } else { 0 });
            assert!(!of(Action::GrowKelp, &settings).asks_build);
        }
        assert!(!of(Action::MoveItem, &settings).is_free());
        settings.event_handling.ignore_hopper_item_move_events = true;
        assert!(of(Action::MoveItem, &settings).is_free());
    }
}
