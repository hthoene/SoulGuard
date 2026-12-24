//! What `/stoplag` removes and keeps out: whatever moves and thinks, and what lies around or is
//! about to explode. What somebody has built, tamed or parked stays.

use soulkit_protect::catalog::Harm;

/// What is removed although it is no being.
pub const THINGS: [&str; 6] = [
    "minecraft:item",
    "minecraft:experience_orb",
    "minecraft:tnt",
    "minecraft:tnt_minecart",
    "minecraft:falling_block",
    "minecraft:mannequin",
];

/// Whether something in the world is removed. `is_thing`: it is one of [`THINGS`].
pub fn removes(harm: Harm, is_thing: bool, is_tame: impl FnOnce() -> bool) -> bool {
    is_thing || harm.is_alive() && !is_tame()
}

/// Whether something does not appear in the meantime, also if it is tame or a stand for armour.
/// Items and TNT do: refusing them would take things from players.
pub fn keeps_out(harm: Harm) -> bool {
    harm.is_alive() || harm == Harm::ArmorStand
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_players_have_tamed_or_put_up_stays() {
        let wild = |harm| removes(harm, false, || false);
        for harm in [Harm::Animal, Harm::Villager, Harm::Monster] {
            assert!(wild(harm) && keeps_out(harm));
        }
        assert!(!removes(Harm::Animal, false, || true));
        let built = [Harm::Player, Harm::Frame, Harm::Vehicle, Harm::Crystal];
        for harm in built.into_iter().chain([Harm::Shot, Harm::Nothing]) {
            assert!(!wild(harm) && !keeps_out(harm));
        }
        assert!(!wild(Harm::ArmorStand) && keeps_out(Harm::ArmorStand));
        assert!(removes(Harm::Vehicle, true, || true));
    }
}
