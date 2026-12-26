//! What hurts players.

use soulkit::config::Switch;
use soulkit::settings;

settings! {
    /// What does not hurt players in the whole world, and what follows.
    pub struct PlayerDamage {
        /// Whether falling does not hurt.
        disable_fall_damage: bool = false => Switch; mark(normal),
        /// Whether lava does not hurt.
        disable_lava_damage: bool = false => Switch; mark(normal),
        /// Whether fire, campfires and burning do not hurt.
        disable_fire_damage: bool = false => Switch; mark(normal),
        /// Whether lightning does not hurt.
        disable_lightning_damage: bool = false => Switch; mark(normal),
        /// Whether players do not drown.
        disable_drowning_damage: bool = false => Switch; mark(normal),
        /// Whether being stuck in blocks does not hurt.
        disable_suffocation_damage: bool = false => Switch; mark(normal),
        /// Whether cactus, berry bushes and dripstone do not hurt.
        disable_contact_damage: bool = false => Switch; mark(normal),
        /// Whether the void does not hurt.
        disable_void_damage: bool = false => Switch; mark(normal),
        /// Whether explosions do not hurt.
        disable_explosion_damage: bool = false => Switch; mark(normal),
        /// Whether mobs do not hurt.
        disable_mob_damage: bool = false => Switch; mark(normal),
        /// Whether nobody reads in the chat how somebody died.
        disable_death_messages: bool = false => Switch; mark(normal),
        /// Whether somebody who is stuck in blocks is put on the nearest free place above.
        teleport_on_suffocation: bool = false => Switch; mark(normal),
        /// Whether somebody who falls into the void is put on the highest safe place above it, or
        /// at the spawn of the world if there is none.
        teleport_on_void_falling: bool = false => Switch; mark(normal),
        /// Whether their fall ends with that, so that the next step does not hurt.
        reset_fall_on_void_teleport: bool = false => Switch; mark(normal),
    }
}
