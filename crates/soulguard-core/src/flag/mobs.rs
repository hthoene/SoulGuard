//! Flags of mobs, fire and explosions.

use super::list::{About, Default, Note, flags};
use super::{Entries, Kind};

flags! {
    after super::protection::END;
    /// Explosions of creepers.
    CREEPER_EXPLOSION = About::allow("creeper-explosion");
    /// The dragon breaking blocks.
    ENDERDRAGON_BLOCK_DAMAGE = About::allow("enderdragon-block-damage").note(Note::Waits);
    /// Fireballs of ghasts and wither skulls.
    GHAST_FIREBALL = About::allow("ghast-fireball");
    /// The explosion of the wither itself and the blocks it breaks.
    WITHER_DAMAGE = About::allow("wither-damage");
    /// Wind charges of breezes.
    BREEZE_CHARGE_EXPLOSION = About::allow("breeze-charge-explosion");
    /// All other explosions, those of plugins too.
    OTHER_EXPLOSION = About::allow("other-explosion");
    /// Fire spreading and burning blocks away.
    FIRE_SPREAD = About::allow("fire-spread").nature().note(Note::HighFrequency);
    /// Endermen taking and placing blocks.
    ENDERMAN_GRIEF = About::allow("enderman-grief");
    /// The snow behind snow golems.
    SNOWMAN_TRAILS = About::allow("snowman-trails");
    /// Ravagers breaking blocks.
    RAVAGER_GRIEF = About::allow("ravager-grief");
    /// Mobs hurting players.
    MOB_DAMAGE = About::allow("mob-damage");
    /// Any new mob.
    MOB_SPAWNING = About::allow("mob-spawning").nature();
    /// Types of beings that do not appear.
    DENY_SPAWN = About::new(
        "deny-spawn", Kind::List(Entries::Beings), Default::Nothing,
    ).nature();
    /// Mobs and things breaking paintings.
    ENTITY_PAINTING_DESTROY = About::allow("entity-painting-destroy");
    /// Mobs and things breaking item frames.
    ENTITY_ITEM_FRAME_DESTROY = About::allow("entity-item-frame-destroy");
}
