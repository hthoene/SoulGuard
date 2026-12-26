//! What happens without anybody: fluids, fire, growing, forming and melting.

use super::{Question, Rule};
use crate::flag::{self, Flag};
use crate::settings::Settings;

/// Rules that ask for one flag and nothing else.
macro_rules! only {
    ($($name:ident = $flag:ident;)*) => {
        $(pub(super) static $name: Rule = {
            const FLAG: &[Flag] = &[flag::$flag];
            const QUESTION: &[Question] = &[Question::flags(FLAG)];
            Rule::new(QUESTION)
        };)*
    };
}

only! {
    HARDEN_LAVA = LAVA_HARDEN;
    SPREAD_FIRE = FIRE_SPREAD;
    LIGHT_BY_LAVA = LAVA_FIRE;
    LIGHT_BY_LIGHTNING = LIGHTNING;
    GROW_KELP = VINE_GROWTH;
    GROW_ROCK = ROCK_GROWTH;
    SETTLE_SNOW = SNOW_FALL;
    MELT_SNOW = SNOW_MELT;
    FREEZE_WATER = ICE_FORM;
    MELT_ICE = ICE_MELT;
    MELT_FROSTED_ICE = FROSTED_ICE_MELT;
    TRAIL_SNOW = SNOWMAN_TRAILS;
    DECAY_LEAVES = LEAF_DECAY;
    WEATHER_COPPER = COPPER_FADE;
    DRY_CORAL = CORAL_FADE;
    DRY_FARMLAND = SOIL_DRY;
    MOISTEN_FARMLAND = MOISTURE_CHANGE;
}

pub(super) static FREEZE_UNDERFOOT: Rule = Rule::new(&[
    Question::flags(&[flag::FROSTWALKER]),
    Question::build(&[flag::FROSTED_ICE_FORM]),
]);

const WATER: Question = Question::flags(&[flag::WATER_FLOW]);
const LAVA: Question = Question::flags(&[flag::LAVA_FLOW]);
/// Whether the place a fluid or a plant comes from belongs to the one it goes to.
const BELONGS: Question = Question::build(&[]);

/// Water that flows, with and without `protect-against-liquid-flow`.
pub(super) static FLOW_WATER: [Rule; 2] = [Rule::new(&[WATER]), Rule::new(&[WATER, BELONGS])];
/// The same for lava.
pub(super) static FLOW_LAVA: [Rule; 2] = [Rule::new(&[LAVA]), Rule::new(&[LAVA, BELONGS])];

/// Plants that spread, with and without `strict.spreading`.
macro_rules! spreading {
    ($($name:ident = $flag:ident;)*) => {
        $(pub(super) static $name: [Rule; 2] = {
            const GROWS: Question = Question::flags(&[flag::$flag]);
            [Rule::new(&[GROWS]), Rule::new(&[GROWS, BELONGS])]
        };)*
    };
}

spreading! {
    GROW_CROP = CROP_GROWTH;
    GROW_VINE = VINE_GROWTH;
    SPREAD_GRASS = GRASS_GROWTH;
    SPREAD_MYCELIUM = MYCELIUM_SPREAD;
    SPREAD_MUSHROOM = MUSHROOM_GROWTH;
    SPREAD_SCULK = SCULK_GROWTH;
}

#[inline]
pub(super) const fn spread(settings: &Settings, rules: &'static [Rule; 2]) -> &'static Rule {
    &rules[settings.strict.spreading as usize]
}

/// These rules hold only with `high-frequency-flags`, because asking them costs time all the time.
#[inline]
pub(super) const fn frequent(settings: &Settings, rule: &'static Rule) -> &'static Rule {
    if settings.regions.high_frequency_flags {
        rule
    } else {
        &super::FREE
    }
}

#[inline]
pub(super) const fn flow(settings: &Settings, rules: &'static [Rule; 2]) -> &'static Rule {
    let is_guarded = settings.regions.protect_against_liquid_flow;
    frequent(settings, &rules[is_guarded as usize])
}
