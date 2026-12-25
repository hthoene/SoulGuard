//! Explosions: what they break and whom they hurt.

use soulkit_protect::Blast;

use super::{Question, Rule};
use crate::flag::{
    BLOCK_BREAK, BREEZE_CHARGE_EXPLOSION, CREEPER_EXPLOSION, ENDERDRAGON_BLOCK_DAMAGE,
    GHAST_FIREBALL, INTERACT, OTHER_EXPLOSION, TNT, USE, WIND_CHARGE_BURST, WITHER_DAMAGE,
};
use crate::settings::Settings;

const BREAKS: Question = Question::build(&[BLOCK_BREAK]);
/// Wind breaks nothing, it opens doors. This is asked with `strict.explosions`.
const OPERATES: Question = Question::build(&[INTERACT, USE]);
/// The same for candles: whoever builds may put them out.
const PUTS_OUT: Question = Question::build(&[]);

/// What kinds of explosions ask: where the flag refuses at the centre or at one of the blocks, all
/// blocks stay. The second rule is about hurting beings.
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

/// TNT keeps only the blocks that are refused.
static TNTS: Rule = Rule::new(&[TNT_BREAKS]);
const TNT_BREAKS: Question = Question::build(&[BLOCK_BREAK, TNT]);
const TNT_EXPLODES: Question = Question::flags(&[TNT]);
/// The same with `strict.explosions`.
static TNTS_STRICTLY: [Rule; 2] = [
    Rule::with_source(&[TNT_BREAKS], &[TNT_EXPLODES]).stopping(),
    Rule::new(&[TNT_EXPLODES]),
];

const BLOWS: Question = Question::flags(&[BREEZE_CHARGE_EXPLOSION]);
static BREEZES: [Rule; 2] = [
    Rule::new(&[Question::flags(&[BREEZE_CHARGE_EXPLOSION, INTERACT, USE])]).at_candles(&[BLOWS]),
    Rule::new(&[BLOWS]),
];
static BREEZES_STRICTLY: Rule =
    Rule::with_source(&[BLOWS, OPERATES], &[BLOWS]).at_candles(&[BLOWS, PUTS_OUT]);

const BURSTS: Question = Question::build(&[WIND_CHARGE_BURST]);
/// One of these flags is enough for strangers, and one keeps the doors shut for everybody.
const MOVES: Question = Question::build(&[INTERACT, USE, WIND_CHARGE_BURST]);
static WIND: Rule = Rule::new(&[MOVES]).at_candles(&[BURSTS]);
static WIND_STRICTLY: Rule = Rule::with_source(&[MOVES], &[BURSTS])
    .stopping()
    .at_candles(&[BURSTS]);
/// As in the original, the gust of a mace is an explosion like others, whoever is behind it.
static GUSTS: Rule = Rule::new(&[Question::flags(&[BLOCK_BREAK, OTHER_EXPLOSION])]);
static GUSTS_STRICTLY: Rule = Rule::new(&[OPERATES]).at_candles(&[PUTS_OUT]);

/// What an explosion asks for the blocks around it.
pub(super) const fn explode(blast: Blast, settings: &Settings) -> &'static Rule {
    let is_strict = settings.strict.explosions;
    match blast {
        Blast::Creeper => &CREEPERS[0],
        Blast::Tnt if is_strict => &TNTS_STRICTLY[0],
        Blast::Tnt => &TNTS,
        Blast::Fireball | Blast::WitherSkull => &GHASTS[0],
        Blast::Wither => &WITHERS[0],
        Blast::Dragon => &DRAGONS[0],
        Blast::Breeze if is_strict => &BREEZES_STRICTLY,
        Blast::Breeze => &BREEZES[0],
        Blast::WindCharge if is_strict => &WIND_STRICTLY,
        Blast::WindCharge => &WIND,
        Blast::Gust if is_strict => &GUSTS_STRICTLY,
        Blast::Gust => &GUSTS,
        Blast::Crystal | Blast::Other => &OTHERS[0],
    }
}

/// What it asks for a being in its reach, besides what hurting the being asks.
pub(super) const fn hurt(blast: Blast, settings: &Settings) -> &'static Rule {
    if !settings.regions.explosion_flags_block_entity_damage {
        return &super::FREE;
    }
    match blast {
        Blast::Creeper => &CREEPERS[1],
        Blast::Tnt if settings.strict.explosions => &TNTS_STRICTLY[1],
        Blast::Fireball | Blast::WitherSkull => &GHASTS[1],
        Blast::Wither => &WITHERS[1],
        Blast::Dragon => &DRAGONS[1],
        Blast::Breeze => &BREEZES[1],
        Blast::Crystal | Blast::Other => &OTHERS[1],
        // As in the original, the flag of TNT is about blocks alone. Wind does no harm, and whom it
        // pushes is asked like hurting them.
        Blast::Tnt | Blast::WindCharge | Blast::Gust => &super::FREE,
    }
}

/// What it asks for a player it pushes without hurting them, besides hurting them if another player
/// is behind it. As in the original, the flags of what breaks blocks keep nobody from being pushed.
pub(super) const fn push(blast: Blast, settings: &Settings) -> &'static Rule {
    if matches!(blast, Blast::Breeze) || settings.strict.explosions {
        hurt(blast, settings)
    } else {
        &super::FREE
    }
}
