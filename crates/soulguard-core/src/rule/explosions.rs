//! Explosions: what they break and whom they hurt.

use soulkit_protect::Blast;

use super::{Question, Rule};
use crate::flag::{
    BLOCK_BREAK, BREEZE_CHARGE_EXPLOSION, CREEPER_EXPLOSION, ENDERDRAGON_BLOCK_DAMAGE,
    GHAST_FIREBALL, INTERACT, OTHER_EXPLOSION, TNT, USE, WIND_CHARGE_BURST, WITHER_DAMAGE,
};
use crate::settings::Settings;

const BREAKS: Question = Question::build(&[BLOCK_BREAK]);
/// Wind breaks nothing, it opens doors.
const OPERATES: Question = Question::build(&[INTERACT, USE]);

/// What kinds of explosions ask: where the flag refuses at the centre, there is none at all, and
/// one of these places with it keeps all blocks. The second rule is about hurting beings.
macro_rules! explosions {
    ($($name:ident = $flag:ident;)*) => {
        $(static $name: [Rule; 2] = {
            const EXPLODES: Question = Question::flags(&[$flag]);
            [
                Rule::with_source(&[EXPLODES, BREAKS], &[EXPLODES]).all_or_nothing(),
                Rule::new(&[EXPLODES]),
            ]
        };)*
    };
}

explosions! {
    CREEPERS = CREEPER_EXPLOSION;
    GHASTS = GHAST_FIREBALL;
    WITHERS = WITHER_DAMAGE;
    DRAGONS = ENDERDRAGON_BLOCK_DAMAGE;
    OTHERS = OTHER_EXPLOSION;
}

const EXPLODES: Question = Question::flags(&[TNT]);
/// TNT keeps only the blocks that are refused.
static TNTS: [Rule; 2] = [
    Rule::with_source(&[Question::build(&[BLOCK_BREAK, TNT])], &[EXPLODES]),
    Rule::new(&[EXPLODES]),
];

const BLOWS: Question = Question::flags(&[BREEZE_CHARGE_EXPLOSION]);
static BREEZES: [Rule; 2] = [
    Rule::with_source(&[BLOWS, OPERATES], &[BLOWS]),
    Rule::new(&[BLOWS]),
];

const BURSTS: Question = Question::build(&[WIND_CHARGE_BURST]);
static WIND: Rule = Rule::with_source(&[OPERATES], &[BURSTS]);

const fn of(blast: Blast) -> &'static [Rule; 2] {
    match blast {
        Blast::Creeper => &CREEPERS,
        Blast::Tnt => &TNTS,
        Blast::Fireball | Blast::WitherSkull => &GHASTS,
        Blast::Wither => &WITHERS,
        Blast::Dragon => &DRAGONS,
        Blast::Breeze => &BREEZES,
        Blast::WindCharge | Blast::Crystal | Blast::Other => &OTHERS,
    }
}

/// What an explosion asks for the blocks around it.
pub(super) const fn explode(blast: Blast) -> &'static Rule {
    match blast {
        Blast::WindCharge => &WIND,
        _ => &of(blast)[0],
    }
}

/// What it asks for a being in its reach, besides what hurting the being asks.
pub(super) const fn hurt(blast: Blast, settings: &Settings) -> &'static Rule {
    let is_asked = settings.regions.explosion_flags_block_entity_damage;
    match blast {
        // Its push has a question of its own, and it does no other harm.
        Blast::WindCharge => &super::FREE,
        _ if is_asked => &of(blast)[1],
        _ => &super::FREE,
    }
}
