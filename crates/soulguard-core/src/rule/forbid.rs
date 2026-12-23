//! What settings forbid in a whole world, whoever does it and wherever.

use soulkit_protect::{Action, What};

use crate::settings::BlockSet;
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
}

impl Forbidden<'_> {
    const fn all(is_so: bool) -> Self {
        if is_so { Self::All } else { Self::Nothing }
    }

    /// Whether this case may not happen at all.
    #[inline]
    pub(crate) fn has(self, what: What) -> bool {
        match (self, what) {
            (Self::All, _) => true,
            (Self::With(blocks), What::Block(block)) => blocks.has(block),
            _ => false,
        }
    }
}

/// What the settings of a world forbid of an action. Most actions have no such setting.
#[inline]
pub fn forbidden(action: Action, world: &World) -> Forbidden<'_> {
    let settings = &*world.settings;
    let dynamics = &settings.dynamics;
    let with = |blocks| match blocks {
        blocks if BlockSet::is_empty(blocks) => Forbidden::Nothing,
        blocks => Forbidden::With(blocks),
    };
    Forbidden::all(match action {
        Action::Light => settings.ignition.block_lighter,
        Action::FlowWater => return with(&world.blocks.waterproof),
        Action::SpreadFire => settings.fire.disable_all_fire_spread,
        Action::Burn if !settings.fire.disable_all_fire_spread => {
            return with(&world.blocks.fireproof);
        }
        Action::Burn => true,
        Action::LightByLava => settings.fire.disable_lava_fire_spread,
        Action::TrailSnow => settings.mobs.disable_snowman_trails,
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
        _ => false,
    })
}
