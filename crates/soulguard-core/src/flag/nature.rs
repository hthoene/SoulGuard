//! Flags of what happens without anybody behind it.

use super::list::{About, Note, flags};

flags! {
    after super::mobs::END;
    /// Lava lighting fires.
    LAVA_FIRE = About::allow("lava-fire").nature().note(Note::HighFrequency);
    /// Lightning.
    LIGHTNING = About::allow("lightning").nature();
    /// Water flowing here.
    WATER_FLOW = About::allow("water-flow").nature().note(Note::HighFrequency);
    /// Lava flowing here.
    LAVA_FLOW = About::allow("lava-flow").nature().note(Note::HighFrequency);
    /// Stone that lava becomes.
    LAVA_HARDEN = About::allow("lava-harden").nature();
    /// Layers of snow forming.
    SNOW_FALL = About::allow("snow-fall").nature();
    /// Layers of snow melting.
    SNOW_MELT = About::allow("snow-melt").nature();
    /// Ice forming.
    ICE_FORM = About::allow("ice-form").nature();
    /// Ice melting.
    ICE_MELT = About::allow("ice-melt").nature();
    /// Ice of the frost walker enchantment melting.
    FROSTED_ICE_MELT = About::allow("frosted-ice-melt").nature();
    /// Mushrooms spreading.
    MUSHROOM_GROWTH = About::allow("mushroom-growth").nature();
    /// Leaves without a tree.
    LEAF_DECAY = About::allow("leaf-decay").nature();
    /// Grass spreading.
    GRASS_GROWTH = About::allow("grass-growth").nature();
    /// Mycelium spreading.
    MYCELIUM_SPREAD = About::allow("mycelium-spread").nature();
    /// Vines of all kinds and kelp.
    VINE_GROWTH = About::allow("vine-growth").nature();
    /// Dripstone and budding amethyst.
    ROCK_GROWTH = About::allow("rock-growth").nature();
    /// Sculk and what grows from it.
    SCULK_GROWTH = About::allow("sculk-growth").nature();
    /// Crops, stems, sugar cane, cactus, bamboo, berries, cocoa, nether wart.
    CROP_GROWTH = About::allow("crop-growth").nature();
    /// Farmland turning to dirt because it is dry.
    SOIL_DRY = About::allow("soil-dry").nature();
    /// Any change of farmland's moisture.
    MOISTURE_CHANGE = About::allow("moisture-change").nature();
    /// Coral dying without water.
    CORAL_FADE = About::allow("coral-fade").nature();
    /// Copper weathering.
    COPPER_FADE = About::allow("copper-fade").nature();
}
