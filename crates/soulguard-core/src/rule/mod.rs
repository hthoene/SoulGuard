//! What regions want to know about each action: which flags it asks.
//!
//! One file per topic. A new [`Action`] gets its line in [`of`], which has no arm for the rest on
//! purpose.
//!
//! An action asks one or several [`Question`]s, and each has to be permitted. In section 5 of the
//! specification a comma separates the flags of one question and a plus the questions.

mod beings;
mod blocks;
mod explosions;
mod machines;
mod using;

use soulkit_protect::Action;

use crate::flag::{BUILD, Flag, FlagSet, PASSTHROUGH};

/// What an action asks.
#[derive(Clone, Copy, Debug)]
pub struct Rule {
    /// Asked at each place. None at all: always permitted.
    pub questions: &'static [Question],
    /// Asked once where the action comes from; a refusal there refuses all of it.
    pub source: &'static [Question],
    /// Everything that can matter for one of the questions.
    pub(crate) flags: FlagSet,
    /// Whether membership matters.
    pub(crate) asks_build: bool,
}

/// One deny among its flags refuses. Otherwise one allow permits.
#[derive(Clone, Copy, Debug)]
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

/// The rule of an action.
#[inline]
pub fn of(action: Action) -> &'static Rule {
    match action {
        Action::Break => &blocks::BREAK,
        Action::Place => &blocks::PLACE,
        Action::Operate | Action::PressPlate | Action::CrossTripwire | Action::SetOffSensor => {
            &using::OPERATE
        }
        Action::UseWorkstation | Action::CopyBlock => &using::FREE,
        Action::OpenContainer | Action::TakeBook => &using::OPEN_CONTAINER,
        Action::UseAnvil => &using::USE_ANVIL_BLOCK,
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
        Action::Mount => &beings::MOUNT,
        Action::TurnFrame => &beings::TURN_FRAME,
        Action::PlaceVehicle => &beings::PLACE_VEHICLE,
        Action::SpawnBeing
        | Action::GiveToAllay
        | Action::OpenMinecart
        | Action::ChangeArmorStand
        | Action::ChangeFrame
        | Action::UseKnot
        | Action::BreakHanging
        | Action::PlaceThing => &beings::ONLY_BUILDERS,
        Action::Trade | Action::LightCreeper => &beings::FREE,
        Action::PushBlock => &machines::PUSH_BLOCK,
        Action::Explode => &explosions::EXPLODE,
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
        }
    }

    /// Whether nobody can forbid it, also where the regions are not known.
    #[inline]
    pub(crate) const fn is_free(&self) -> bool {
        self.questions.is_empty() && self.source.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The flags as section 5 of the specification writes them.
    fn written(action: Action) -> String {
        let questions = of(action).questions.iter().map(|question| {
            let flags: Vec<_> = question.flags.iter().map(|flag| flag.name()).collect();
            flags.join(", ")
        });
        questions.collect::<Vec<_>>().join(" + ")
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
            assert!(of(action).asks_build, "{action:?}");
        }
        for action in [
            Action::UseWorkstation,
            Action::Trade,
            Action::LightCreeper,
            Action::CopyBlock,
        ] {
            assert!(of(action).is_free(), "{action:?}");
        }
    }
}
