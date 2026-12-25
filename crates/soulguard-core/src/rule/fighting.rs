//! Hurting players, beings and things, and shooting at blocks.

use super::{Question, Rule};
use crate::flag::{
    BLOCK_BREAK, BLOCK_PLACE, DAMAGE_ANIMALS, FIREWORK_DAMAGE, INTERACT, LIGHTER, MOB_DAMAGE,
    POTION_SPLASH, PVP, USE, VEHICLE_DESTROY,
};

pub(super) static PLAYER: Rule = Rule::new(&[Question::build(&[PVP])]);
/// Whether anything can have a say in whom the smash of a mace pushes.
pub(super) static SMASH: Rule = Rule::new(&[Question::build(&[PVP, DAMAGE_ANIMALS])]);
/// Only a deny counts where the attacker is, so nobody shoots out of a safe place.
pub(super) static PLAYER_FROM: Rule = Rule::new(&[Question::flags(&[PVP])]);
pub(super) static ANIMAL: Rule = Rule::new(&[Question::build(&[DAMAGE_ANIMALS])]);
pub(super) static VEHICLE: Rule = Rule::new(&[Question::build(&[VEHICLE_DESTROY])]);
pub(super) static BY_MOB: Rule = Rule::new(&[Question::flags(&[MOB_DAMAGE])]);
pub(super) static BY_FIREWORK: Rule = Rule::new(&[Question::build(&[FIREWORK_DAMAGE])]);
pub(super) static SPLASH: Rule = Rule::new(&[Question::flags(&[POTION_SPLASH])]);

pub(super) static SHOOT_ON: Rule = Rule::new(&[Question::build(&[INTERACT, USE])]);
pub(super) static SHOOT_DOWN: Rule = Rule::new(&[Question::build(&[BLOCK_BREAK])]);
pub(super) static SHOOT_ALIGHT: Rule = Rule::new(&[Question::build(&[BLOCK_PLACE, LIGHTER])]);
