//! What players can do and what becomes of them in a whole world.

use soulkit::config::{Id, List, Switch};
use soulkit::settings;

settings! {
    pub struct Gameplay {
        /// Effects nobody can drink, throw or shoot, such as ["invisibility", "instant_damage"]. Potions
        /// and arrows that have one of them do not work. Whoever has soulguard.override.potions may use them
        /// all the same.
        block_potions: Vec<String> = Vec::new() => List(Id, 100); mark(normal),
        /// Whether somebody who holds a potion with such an effect cannot use one of the same kind in the
        /// other hand either.
        block_potions_overly_reliably: bool = false => Switch; mark(normal),
        /// Whether conduits have no effect. Waits for the server: Soulshale 0.1.0-beta.39 says that a
        /// beacon gives it, and beacons are not meant here.
        disable_conduit_effects: bool = false => Switch; mark(normal),
    }
}

settings! {
    pub struct PlayerDefaults {
        /// Whether a carved pumpkin on the head lets breathe under water.
        pumpkin_scuba: bool = false => Switch; mark(normal),
        /// Whether players do not heal by themselves, neither with a full stomach nor in peaceful worlds.
        disable_health_regain: bool = false => Switch; mark(normal),
    }
}

settings! {
    /// Farmland that becomes dirt, or eggs that break, when somebody walks or falls on them.
    pub struct Trampling {
        /// Whether animals and monsters do no harm to it.
        disable_creature_trampling: bool = false => Switch; mark(normal),
        /// Whether players do no harm to it.
        disable_player_trampling: bool = false => Switch; mark(normal),
    }
}
