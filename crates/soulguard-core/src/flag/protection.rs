//! Flags of actions that otherwise only members may do.

use super::list::{About, flags};

flags! {
    after super::overrides::END;
    /// Everything that changes something, at once.
    BUILD = About::build("build");
    /// Using blocks and beings, but not their contents.
    INTERACT = About::build("interact");
    /// Breaking blocks.
    BLOCK_BREAK = About::build("block-break");
    /// Placing blocks.
    BLOCK_PLACE = About::build("block-place");
    /// Doors, buttons, tables and the like.
    USE = About::build("use");
    /// Hurting peaceful beings.
    DAMAGE_ANIMALS = About::build("damage-animals");
    /// Contents of blocks and vehicles.
    CHEST_ACCESS = About::build("chest-access");
    /// Mounting.
    RIDE = About::build("ride");
    /// Hurting players.
    PVP = About::build("pvp");
    /// Beds, also where they explode.
    SLEEP = About::build("sleep");
    /// Respawn anchors, also where they explode.
    RESPAWN_ANCHORS = About::build("respawn-anchors");
    /// Lighting TNT and what its explosion breaks.
    TNT = About::build("tnt");
    /// Placing boats and minecarts.
    VEHICLE_PLACE = About::build("vehicle-place");
    /// Damaging and breaking boats and minecarts.
    VEHICLE_DESTROY = About::build("vehicle-destroy");
    /// Flint and steel, fire charge.
    LIGHTER = About::build("lighter");
    /// Farmland, turtle and sniffer eggs.
    BLOCK_TRAMPLING = About::build("block-trampling");
    /// Ice of the frost walker enchantment.
    FROSTED_ICE_FORM = About::build("frosted-ice-form");
    /// Turning items in frames.
    ITEM_FRAME_ROTATION = About::build("item-frame-rotation");
    /// Damage by fireworks.
    FIREWORK_DAMAGE = About::build("firework-damage");
    /// Anvils.
    USE_ANVIL = About::build("use-anvil");
    /// Tilting big dripleaves.
    USE_DRIPLEAF = About::build("use-dripleaf");
    /// What the burst of a thrown wind charge moves.
    WIND_CHARGE_BURST = About::build("wind-charge-burst");
}
