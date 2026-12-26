//! Build permissions: which permission an action needs, and the answers kept for each player.
//!
//! They hold independently of regions, and only for players. What a rule asks for an [`Action`]
//! stands in [`deed`] alone.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use soulkit_protect::{Action, Shot};

/// What all of them begin with.
const ROOT: &str = "soulguard.build";

/// What somebody does, as the permissions name it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Deed {
    /// Placing something.
    Place,
    /// Breaking it or taking it away.
    Remove,
    /// Using or changing it.
    Interact,
    /// Hurting it.
    Damage,
    /// Using an item.
    Use,
}

/// What they do it to or with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Class {
    /// A block.
    Block,
    /// A being or a thing that is no block.
    Entity,
    /// An item.
    Item,
}

/// Something a player needs a permission for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Need {
    /// What is done.
    pub deed: Deed,
    /// To what.
    pub class: Class,
    /// Its number, the same for all states of a block.
    pub number: u32,
}

/// What an action is for the permissions; `None`: it needs none.
///
/// What only happens to players or follows from something they had the permission for is left out.
pub const fn deed(action: Action) -> Option<Deed> {
    Some(match action {
        Action::Place | Action::Light | Action::PlaceThing | Action::PlaceVehicle => Deed::Place,
        Action::Break | Action::BreakHanging | Action::Shoot(Shot::Breaks) => Deed::Remove,
        Action::HurtPlayer
        | Action::BlowUpPlayer
        | Action::HurtAnimal
        | Action::HurtTamed
        | Action::HurtVillager
        | Action::HurtMonster
        | Action::HurtArmorStand
        | Action::HurtCrystal
        | Action::HurtVehicle => Deed::Damage,
        Action::LightTnt
        | Action::Fertilize
        | Action::FertilizeGround
        | Action::Rework
        | Action::ShearBlock
        | Action::Operate
        | Action::UseWorkstation
        | Action::OpenEnderChest
        | Action::OpenContainer
        | Action::UseAnvil
        | Action::AdjustBlock
        | Action::PutOutCandle
        | Action::LightCandle
        | Action::PutOutCampfire
        | Action::EditSign
        | Action::DyeSign
        | Action::PutBook
        | Action::TakeBook
        | Action::FillCauldron
        | Action::EmptyCauldron
        | Action::FillComposter
        | Action::FillPortalFrame
        | Action::TurnStatue
        | Action::Sleep
        | Action::UseAnchor
        | Action::UseBlock
        | Action::CopyBlock
        | Action::PressPlate
        | Action::CrossTripwire
        | Action::SetOffSensor
        | Action::TiltDripleaf
        | Action::LightOre
        | Action::Trample
        | Action::UseBeing
        | Action::Trade
        | Action::LightCreeper
        | Action::GiveToAllay
        | Action::Mount
        | Action::OpenMinecart
        | Action::UseInteraction
        | Action::ChangeArmorStand
        | Action::TurnFrame
        | Action::ChangeFrame
        | Action::UseKnot
        | Action::Shoot(Shot::Operates | Shot::Lights) => Deed::Interact,
        // The other half of a chest is none of its own, and a spawn egg is asked for as an item.
        Action::JoinChest
        | Action::SplitChest
        | Action::SpawnBeing
        | Action::SpawnInFluid
        // Asked with the item: a potion, a fishing rod, a wind charge.
        | Action::SplashPotion
        | Action::Fish
        | Action::BurstWind
        // Asked as hurting the same being.
        | Action::HurtPlayerFrom
        | Action::HurtByBlast(_)
        | Action::PushByBlast(_)
        | Action::PushWithMace
        | Action::HurtByFirework
        // Neither a block nor an item is used.
        | Action::PickUp
        | Action::Drop
        | Action::PushVehicle
        | Action::PutOutSelf
        // Nobody does it with their own hands.
        | Action::MobHurtsPlayer
        | Action::Explode(_)
        | Action::PushBlock
        | Action::MoveItem
        | Action::TakeItem
        | Action::CarryItem
        | Action::SwapDisc
        | Action::SoakUp
        | Action::Land
        | Action::FlowWater
        | Action::FlowLava
        | Action::JumpEgg
        | Action::HardenLava
        | Action::HardenConcrete
        | Action::SpreadFire
        | Action::Burn
        | Action::LightByLava
        | Action::LightByLightning
        | Action::GrowTree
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
        | Action::Appear(_)
        | Action::MobBreaks(_)
        | Action::MobPlaces(_)
        | Action::MobChanges(_)
        | Action::LeaveCobwebs
        | Action::DestroyThing(_)
        | Action::MakePortal
        | Action::LightPortal
        | Action::EnterPortal(_)
        | Action::RollVehicle => return None,
    })
}

impl Need {
    /// The permissions for it, one of which is enough. `name` is that of the block, being or
    /// item, such as `minecraft:stone`.
    pub fn nodes(self, name: &str) -> [String; 2] {
        let class = match self.class {
            Class::Block => "block",
            Class::Entity => "entity",
            Class::Item => "item",
        };
        let deed = match self.deed {
            Deed::Place => "place",
            Deed::Remove => "remove",
            Deed::Interact => "interact",
            Deed::Damage => "damage",
            Deed::Use => "use",
        };
        let name = name.strip_prefix("minecraft:").unwrap_or(name);
        [
            format!("{ROOT}.{class}.{deed}.{name}"),
            format!("{ROOT}.{class}.{name}.{deed}"),
        ]
    }

    /// As one number, never 0; `None` if it does not fit.
    fn packed(self) -> Option<u32> {
        let what = 1 + self.class as u32 * 5 + self.deed as u32;
        (self.number < 1 << NUMBER_BITS).then_some(what << NUMBER_BITS | self.number)
    }
}

const NUMBER_BITS: u32 = 27;
/// So many answers with the same place in the table are kept.
const WAYS: usize = 4;
const SLOTS: usize = 128;

/// The answers kept for one player: at most 128, 1 KB, and none until the first question.
///
/// Read and written without a lock. Each entry is one number: what was asked, the answer, and
/// when. An old one gives way to a new one.
#[derive(Debug, Default)]
pub struct Answers(OnceLock<Box<[AtomicU64; SLOTS]>>);

impl Answers {
    /// The answer if it was given less than `keep_ms` ago. `now_ms` counts from any moment on and
    /// may begin again at 0.
    #[inline]
    pub fn get(&self, need: Need, now_ms: u32, keep_ms: u32) -> Option<bool> {
        let need = need.packed()?;
        let slots = slots(self.0.get()?, need);
        let slot = slots.iter().find_map(|slot| {
            let slot = slot.load(Ordering::Relaxed);
            (asked(slot) == need).then_some(slot)
        })?;
        (age(slot, now_ms) < keep_ms).then_some(slot >> 32 & 1 == 1)
    }

    /// Keeps an answer.
    pub fn keep(&self, need: Need, now_ms: u32, answer: bool) {
        let Some(need) = need.packed() else {
            return;
        };
        let table = self
            .0
            .get_or_init(|| Box::new([const { AtomicU64::new(0) }; SLOTS]));
        // Its own place if it has one, or else that of the oldest.
        let place = slots(table, need).iter().max_by_key(|slot| {
            let slot = slot.load(Ordering::Relaxed);
            if asked(slot) == need {
                u64::MAX
            } else if slot == 0 {
                u64::MAX - 1
            } else {
                age(slot, now_ms).into()
            }
        });
        if let Some(place) = place {
            let slot = u64::from(need) << 33 | u64::from(answer) << 32 | u64::from(now_ms);
            place.store(slot, Ordering::Relaxed);
        }
    }

    /// Forgets all of them. This is where a change of permissions belongs once the server tells
    /// of it.
    pub fn forget(&self) {
        for slot in self.0.get().into_iter().flat_map(|slots| slots.iter()) {
            slot.store(0, Ordering::Relaxed);
        }
    }
}

/// Where an answer can lie.
#[inline]
fn slots(table: &[AtomicU64; SLOTS], need: u32) -> &[AtomicU64] {
    // Numbers of neighbours lie apart, and what is done counts as well.
    let hash = need.wrapping_mul(0x9E37_79B9) >> 16;
    let first = hash as usize % (SLOTS / WAYS) * WAYS;
    &table[first..first + WAYS]
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "31 bits are left after the shift"
)]
const fn asked(slot: u64) -> u32 {
    (slot >> 33) as u32
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "the lower half is the time"
)]
const fn age(slot: u64, now_ms: u32) -> u32 {
    now_ms.wrapping_sub(slot as u32)
}

/// Finds the block of a state: all its states stand one after the other.
#[derive(Clone, Debug, Default)]
pub struct Firsts(Box<[u32]>);

impl Firsts {
    /// From the first state of each block, in any order.
    pub fn new(firsts: impl IntoIterator<Item = u32>) -> Self {
        let mut firsts: Vec<_> = firsts.into_iter().collect();
        firsts.sort_unstable();
        Self(firsts.into())
    }

    /// The first state of the block this state belongs to. One no block is known for stands for
    /// itself.
    #[inline]
    pub fn of(&self, state: u32) -> u32 {
        let after = self.0.partition_point(|first| *first <= state);
        let first = after.checked_sub(1).and_then(|at| self.0.get(at));
        first.copied().unwrap_or(state)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use soulkit::testing::Rng;
    use soulkit_protect::Blast;

    use super::*;

    const STONE: Need = Need {
        deed: Deed::Place,
        class: Class::Block,
        number: 1,
    };

    #[test]
    fn a_permission_names_what_is_done_in_both_orders() {
        assert_eq!(
            STONE.nodes("minecraft:stone"),
            [
                "soulguard.build.block.place.stone",
                "soulguard.build.block.stone.place"
            ]
        );
        let pearl = Need {
            deed: Deed::Use,
            class: Class::Item,
            number: 7,
        };
        assert_eq!(
            pearl.nodes("ender_pearl")[0],
            "soulguard.build.item.use.ender_pearl"
        );
    }

    #[test]
    fn what_players_do_needs_a_permission_and_what_happens_to_them_none() {
        assert_eq!(deed(Action::Place), Some(Deed::Place));
        assert_eq!(deed(Action::Break), Some(Deed::Remove));
        assert_eq!(deed(Action::UseWorkstation), Some(Deed::Interact));
        assert_eq!(deed(Action::HurtAnimal), Some(Deed::Damage));
        for action in [
            Action::MobHurtsPlayer,
            Action::HurtByBlast(Blast::Creeper),
            Action::PushBlock,
            Action::PickUp,
        ] {
            assert_eq!(deed(action), None, "{action:?}");
        }
    }

    #[test]
    fn an_answer_is_kept_for_its_time_and_until_it_is_forgotten() {
        let answers = Answers::default();
        assert_eq!(answers.get(STONE, 0, 100), None);
        // The clock may begin again meanwhile.
        let start = u32::MAX - 10;
        answers.keep(STONE, start, true);
        let after = |ms| answers.get(STONE, start.wrapping_add(ms), 100);
        assert_eq!(
            (after(0), after(99), after(100)),
            (Some(true), Some(true), None)
        );
        assert_eq!(answers.get(STONE, start, 0), None);
        answers.keep(STONE, start, false);
        assert_eq!(after(0), Some(false));
        answers.forget();
        assert_eq!(after(0), None);
    }

    #[test]
    fn a_kept_answer_is_the_last_one_given() {
        let (mut rng, answers) = (Rng::new(1), Answers::default());
        let mut given = HashMap::new();
        let mut found = 0;
        for now in 0..20_000 {
            let need = Need {
                deed: [Deed::Place, Deed::Remove, Deed::Use][rng.below(3) as usize],
                class: [Class::Block, Class::Entity, Class::Item][rng.below(3) as usize],
                number: rng.below(20),
            };
            if let Some(answer) = answers.get(need, now, 500) {
                let (at, wanted) = given[&need];
                assert!(answer == wanted && now - at < 500, "{need:?} at {now}");
                found += 1;
            } else {
                let answer = rng.below(2) == 0;
                answers.keep(need, now, answer);
                given.insert(need, (now, answer));
            }
        }
        assert!(found > 5_000, "{found}");
    }

    #[test]
    fn all_states_of_a_block_are_one() {
        let firsts = Firsts::new([10, 0, 1, 4]);
        let blocks = [0, 1, 3, 4, 9, 10, 99].map(|state| firsts.of(state));
        assert_eq!(blocks, [0, 1, 1, 4, 4, 10, 10]);
        assert_eq!(Firsts::default().of(5), 5);
    }
}
