//! What mobs do, and where they appear.

use soulkit_protect::{Mob, Thing};

use super::{Question, Rule};
use crate::flag::{
    BLOCK_BREAK, BLOCK_PLACE, DENY_MOBSPAWN, DENY_SPAWN, ENDERMAN_GRIEF, ENTITY_ITEM_FRAME_DESTROY,
    ENTITY_PAINTING_DESTROY, MOB_SPAWNING, RAVAGER_GRIEF, WITHER_DAMAGE,
};

const BREAKS: Question = Question::build(&[BLOCK_BREAK]);
const PLACES: Question = Question::build(&[BLOCK_PLACE]);
const ENDERMAN: Question = Question::flags(&[ENDERMAN_GRIEF]);
const RAVAGER: Question = Question::flags(&[RAVAGER_GRIEF]);
const WITHER: Question = Question::flags(&[WITHER_DAMAGE]);

pub(super) static APPEAR: Rule =
    Rule::new(&[Question::flags(&[MOB_SPAWNING])]).but_not(&[DENY_SPAWN, DENY_MOBSPAWN]);

/// Breaking, placing and changing a block, for one kind of mob.
type Deeds = [Rule; 3];

static OF_ENDERMEN: Deeds = [
    Rule::new(&[ENDERMAN, BREAKS]),
    Rule::new(&[ENDERMAN, PLACES]),
    Rule::new(&[ENDERMAN, PLACES, BREAKS]),
];
static OF_RAVAGERS: Deeds = [
    Rule::new(&[RAVAGER, BREAKS]),
    Rule::new(&[RAVAGER, PLACES]),
    Rule::new(&[RAVAGER, PLACES, BREAKS]),
];
static OF_WITHERS: Deeds = [
    Rule::new(&[WITHER, BREAKS]),
    Rule::new(&[WITHER, PLACES]),
    Rule::new(&[WITHER, PLACES, BREAKS]),
];
static OF_OTHERS: Deeds = [
    Rule::new(&[BREAKS]),
    Rule::new(&[PLACES]),
    Rule::new(&[PLACES, BREAKS]),
];

const fn of(mob: Mob) -> &'static Deeds {
    match mob {
        Mob::Enderman => &OF_ENDERMEN,
        Mob::Ravager => &OF_RAVAGERS,
        Mob::Wither => &OF_WITHERS,
        Mob::DoorBreaker | Mob::Other => &OF_OTHERS,
    }
}

pub(super) const fn breaks(mob: Mob) -> &'static Rule {
    &of(mob)[0]
}

pub(super) const fn places(mob: Mob) -> &'static Rule {
    &of(mob)[1]
}

pub(super) const fn changes(mob: Mob) -> &'static Rule {
    &of(mob)[2]
}

static DESTROY_FRAME: Rule = Rule::new(&[
    Question::flags(&[ENTITY_ITEM_FRAME_DESTROY]),
    Question::build(&[]),
]);
static DESTROY_PAINTING: Rule = Rule::new(&[
    Question::flags(&[ENTITY_PAINTING_DESTROY]),
    Question::build(&[]),
]);

pub(super) const fn destroys(thing: Thing) -> &'static Rule {
    match thing {
        Thing::Frame => &DESTROY_FRAME,
        Thing::Painting => &DESTROY_PAINTING,
        Thing::ArmorStand => &super::beings::ONLY_BUILDERS,
    }
}
