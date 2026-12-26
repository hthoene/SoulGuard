//! What settings forbid in a whole world, whoever does it and wherever.

use soulkit_protect::{Action, Blast, Mob, Origin, Thing, What};

use crate::decide::Identity;
use crate::settings::{BlockSet, Settings};
use crate::view::World;

/// What of an action settings forbid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Forbidden<'a> {
    /// Nothing.
    Nothing,
    /// All of it.
    All,
    /// It happens, but no block changes, as with explosions that break nothing.
    Blocks,
    /// All of it where the case is about one of these blocks.
    With(&'a BlockSet),
    /// All of it where the case is about one of these types of beings.
    Beings(&'a [String]),
}

impl Forbidden<'_> {
    const fn all(is_so: bool) -> Self {
        if is_so { Self::All } else { Self::Nothing }
    }

    const fn explosion(is_none: bool, is_harmless: bool) -> Self {
        match (is_none, is_harmless) {
            (true, _) => Self::All,
            (_, true) => Self::Blocks,
            _ => Self::Nothing,
        }
    }

    /// Whether this case may not happen at all.
    #[inline]
    pub(crate) fn has(self, what: What, identity: &dyn Identity) -> bool {
        match (self, what) {
            (Self::All, _) => true,
            (Self::With(blocks), What::Block(block)) => blocks.has(block),
            (Self::Beings(types), What::Being(being)) => types
                .iter()
                .any(|name| identity.is_type(being.number, name)),
            _ => false,
        }
    }
}

/// What the settings of a world forbid of an action. Most actions have no such setting.
#[inline]
pub fn forbidden(action: Action, world: &World) -> Forbidden<'_> {
    let settings = &*world.settings;
    let (dynamics, mobs) = (&settings.dynamics, &settings.mobs);
    let with = |blocks| match blocks {
        blocks if BlockSet::is_empty(blocks) => Forbidden::Nothing,
        blocks => Forbidden::With(blocks),
    };
    Forbidden::all(match action {
        Action::Light => settings.ignition.block_lighter,
        Action::FlowWater => return with(&world.blocks.waterproof),
        Action::SpreadFire | Action::Burn
            if settings.fire.disable_all_fire_spread || world.is_fire_stopped =>
        {
            true
        }
        Action::Burn => return with(&world.blocks.fireproof),
        Action::LightByLava => settings.fire.disable_lava_fire_spread,
        Action::TrailSnow => mobs.disable_snowman_trails,
        Action::GrowCrop => dynamics.disable_crop_growth,
        Action::GrowKelp | Action::GrowVine => dynamics.disable_vine_growth,
        Action::GrowRock => dynamics.disable_rock_growth,
        Action::SpreadGrass => dynamics.disable_grass_growth,
        Action::SpreadMycelium => dynamics.disable_mycelium_spread,
        Action::SpreadMushroom => dynamics.disable_mushroom_spread,
        Action::SpreadSculk => dynamics.disable_sculk_growth,
        Action::SettleSnow => dynamics.disable_snow_formation,
        Action::MeltSnow => dynamics.disable_snow_melting,
        Action::FreezeWater => dynamics.disable_ice_formation,
        Action::MeltIce => dynamics.disable_ice_melting,
        Action::DecayLeaves => dynamics.disable_leaf_decay,
        Action::WeatherCopper => dynamics.disable_copper_block_fade,
        Action::DryCoral => dynamics.disable_coral_block_fade,
        Action::DryFarmland => dynamics.disable_soil_dehydration,
        Action::HardenLava => dynamics.disable_lava_harden,
        Action::MoistenFarmland => dynamics.disable_soil_moisture_change,
        Action::Explode(blast) => return explosion(blast, settings),
        Action::MobHurtsPlayer => settings.player_damage.disable_mob_damage,
        Action::Appear(Origin::Tame) if mobs.allow_tamed_spawns => false,
        Action::Appear(Origin::Plugin) if !mobs.block_plugin_spawning => false,
        Action::Appear(_) if !mobs.block_creature_spawn.is_empty() => {
            return Forbidden::Beings(&mobs.block_creature_spawn);
        }
        Action::MobBreaks(mob) => match mob {
            Mob::Enderman => mobs.disable_enderman_griefing,
            Mob::Wither => mobs.block_wither_block_damage,
            Mob::DoorBreaker => mobs.block_zombie_door_destruction,
            Mob::Ravager | Mob::Other => false,
        },
        Action::MobPlaces(Mob::Enderman) => mobs.disable_enderman_griefing,
        Action::DestroyThing(thing) => match thing {
            Thing::Frame => mobs.block_item_frame_destroy,
            Thing::Painting => mobs.block_painting_destroy,
            Thing::ArmorStand => mobs.block_armor_stand_destroy,
        },
        _ => false,
    })
}

/// The settings about explosions: none at all, or none that breaks blocks.
const fn explosion(blast: Blast, settings: &Settings) -> Forbidden<'_> {
    let (mobs, ignition) = (&settings.mobs, &settings.ignition);
    let (is_none, is_harmless) = match blast {
        Blast::Creeper => (
            mobs.block_creeper_explosions,
            mobs.block_creeper_block_damage,
        ),
        Blast::Tnt => (ignition.block_tnt, ignition.block_tnt_block_damage),
        Blast::Fireball => (
            mobs.block_fireball_explosions,
            mobs.block_fireball_block_damage,
        ),
        Blast::WitherSkull => (
            mobs.block_wither_skull_explosions,
            mobs.block_wither_skull_block_damage,
        ),
        Blast::Wither => (mobs.block_wither_explosions, mobs.block_wither_block_damage),
        Blast::Breeze | Blast::WindCharge => (mobs.block_windcharge_explosions, false),
        Blast::Dragon => (false, mobs.block_enderdragon_block_damage),
        Blast::Gust | Blast::Crystal | Blast::Other => (mobs.block_other_explosions, false),
    };
    Forbidden::explosion(is_none, is_harmless)
}
