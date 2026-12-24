//! What names from before Minecraft 1.13, and some later ones, are called today. Only those that
//! mean the same everywhere: `grass`, for one, was a block and is a plant.

/// The colours in names of today.
const COLORS: &[&str] = &[
    "white",
    "orange",
    "magenta",
    "light_blue",
    "yellow",
    "lime",
    "pink",
    "gray",
    "light_gray",
    "cyan",
    "purple",
    "blue",
    "brown",
    "green",
    "red",
    "black",
];
/// The kinds of wood the first blocks for it had, and those the second ones had.
const WOODS: &[&str] = &["oak", "spruce", "birch", "jungle"];
const NEW_WOODS: &[&str] = &["acacia", "dark_oak"];

/// An old name, what it stood for, and the kinds of it, one for each `*`.
type Old = (
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
);

const OLD: &[Old] = &[
    ("banner", &["*_banner"], COLORS),
    ("bed", &["*_bed"], COLORS),
    ("bed_block", &["*_bed"], COLORS),
    ("beetroot_block", &["beetroots"], &[]),
    ("birch_wood_stairs", &["birch_stairs"], &[]),
    ("boat", &["oak_boat"], &[]),
    ("boat_acacia", &["acacia_boat"], &[]),
    ("boat_birch", &["birch_boat"], &[]),
    ("boat_dark_oak", &["dark_oak_boat"], &[]),
    ("boat_jungle", &["jungle_boat"], &[]),
    ("boat_spruce", &["spruce_boat"], &[]),
    ("book_and_quill", &["writable_book"], &[]),
    ("brewing_stand_item", &["brewing_stand"], &[]),
    ("burning_furnace", &["furnace"], &[]),
    ("cactus_green", &["green_dye"], &[]),
    ("carpet", &["*_carpet"], COLORS),
    ("carrot_item", &["carrot"], &[]),
    ("carrot_stick", &["carrot_on_a_stick"], &[]),
    ("cauldron_item", &["cauldron"], &[]),
    ("chain", &["iron_chain"], &[]),
    (
        "cobble_wall",
        &["cobblestone_wall", "mossy_cobblestone_wall"],
        &[],
    ),
    ("command", &["command_block"], &[]),
    ("command_chain", &["chain_command_block"], &[]),
    ("command_minecart", &["command_block_minecart"], &[]),
    ("command_repeating", &["repeating_command_block"], &[]),
    ("concrete", &["*_concrete"], COLORS),
    ("concrete_powder", &["*_concrete_powder"], COLORS),
    ("cooked_fish", &["cooked_cod", "cooked_salmon"], &[]),
    ("crops", &["wheat"], &[]),
    ("dandelion_yellow", &["yellow_dye"], &[]),
    ("daylight_detector_inverted", &["daylight_detector"], &[]),
    ("diamond_barding", &["diamond_horse_armor"], &[]),
    ("diamond_spade", &["diamond_shovel"], &[]),
    ("diode", &["repeater"], &[]),
    ("diode_block_off", &["repeater"], &[]),
    ("diode_block_on", &["repeater"], &[]),
    ("dragons_breath", &["dragon_breath"], &[]),
    ("empty_map", &["map"], &[]),
    ("enchantment_table", &["enchanting_table"], &[]),
    ("end_bricks", &["end_stone_bricks"], &[]),
    ("ender_portal", &["end_portal"], &[]),
    ("ender_portal_frame", &["end_portal_frame"], &[]),
    ("ender_stone", &["end_stone"], &[]),
    ("exp_bottle", &["experience_bottle"], &[]),
    ("explosive_minecart", &["tnt_minecart"], &[]),
    ("eye_of_ender", &["ender_eye"], &[]),
    ("fence", &["oak_fence"], &[]),
    ("fence_gate", &["oak_fence_gate"], &[]),
    ("fireball", &["fire_charge"], &[]),
    ("firework", &["firework_rocket"], &[]),
    ("firework_charge", &["firework_star"], &[]),
    ("flower_pot_item", &["flower_pot"], &[]),
    ("glowing_redstone_ore", &["redstone_ore"], &[]),
    ("gold_axe", &["golden_axe"], &[]),
    ("gold_barding", &["golden_horse_armor"], &[]),
    ("gold_boots", &["golden_boots"], &[]),
    ("gold_chestplate", &["golden_chestplate"], &[]),
    ("gold_helmet", &["golden_helmet"], &[]),
    ("gold_hoe", &["golden_hoe"], &[]),
    ("gold_leggings", &["golden_leggings"], &[]),
    ("gold_pickaxe", &["golden_pickaxe"], &[]),
    ("gold_plate", &["light_weighted_pressure_plate"], &[]),
    ("gold_spade", &["golden_shovel"], &[]),
    ("gold_sword", &["golden_sword"], &[]),
    ("grass_path", &["dirt_path"], &[]),
    ("grilled_pork", &["cooked_porkchop"], &[]),
    ("hard_clay", &["terracotta"], &[]),
    ("huge_mushroom_1", &["brown_mushroom_block"], &[]),
    ("huge_mushroom_2", &["red_mushroom_block"], &[]),
    ("ink_sack", &["ink_sac"], &[]),
    ("iron_barding", &["iron_horse_armor"], &[]),
    ("iron_door_block", &["iron_door"], &[]),
    ("iron_fence", &["iron_bars"], &[]),
    ("iron_plate", &["heavy_weighted_pressure_plate"], &[]),
    ("iron_spade", &["iron_shovel"], &[]),
    ("jungle_wood_stairs", &["jungle_stairs"], &[]),
    ("leash", &["lead"], &[]),
    ("leaves", &["*_leaves"], WOODS),
    ("leaves_2", &["*_leaves"], NEW_WOODS),
    ("log", &["*_log"], WOODS),
    ("log_2", &["*_log"], NEW_WOODS),
    ("magma", &["magma_block"], &[]),
    ("melon_block", &["melon"], &[]),
    ("mob_spawner", &["spawner"], &[]),
    (
        "monster_eggs",
        &[
            "infested_stone",
            "infested_cobblestone",
            "infested_stone_bricks",
            "infested_mossy_stone_bricks",
            "infested_cracked_stone_bricks",
            "infested_chiseled_stone_bricks",
        ],
        &[],
    ),
    ("mushroom_soup", &["mushroom_stew"], &[]),
    ("mycel", &["mycelium"], &[]),
    ("nether_fence", &["nether_brick_fence"], &[]),
    ("nether_stalk", &["nether_wart"], &[]),
    ("nether_warts", &["nether_wart"], &[]),
    ("piston_base", &["piston"], &[]),
    ("piston_extension", &["piston_head"], &[]),
    ("piston_moving_piece", &["moving_piston"], &[]),
    ("piston_sticky_base", &["sticky_piston"], &[]),
    ("pork", &["porkchop"], &[]),
    ("portal", &["nether_portal"], &[]),
    ("potato_item", &["potato"], &[]),
    ("powered_minecart", &["furnace_minecart"], &[]),
    ("quartz_ore", &["nether_quartz_ore"], &[]),
    ("rails", &["rail"], &[]),
    ("raw_beef", &["beef"], &[]),
    ("raw_chicken", &["chicken"], &[]),
    (
        "raw_fish",
        &["cod", "salmon", "tropical_fish", "pufferfish"],
        &[],
    ),
    ("record_10", &["music_disc_ward"], &[]),
    ("record_11", &["music_disc_11"], &[]),
    ("record_12", &["music_disc_wait"], &[]),
    ("record_3", &["music_disc_blocks"], &[]),
    ("record_4", &["music_disc_chirp"], &[]),
    ("record_5", &["music_disc_far"], &[]),
    ("record_6", &["music_disc_mall"], &[]),
    ("record_7", &["music_disc_mellohi"], &[]),
    ("record_8", &["music_disc_stal"], &[]),
    ("record_9", &["music_disc_strad"], &[]),
    (
        "red_rose",
        &[
            "poppy",
            "blue_orchid",
            "allium",
            "azure_bluet",
            "red_tulip",
            "orange_tulip",
            "white_tulip",
            "pink_tulip",
            "oxeye_daisy",
        ],
        &[],
    ),
    ("redstone_comparator", &["comparator"], &[]),
    ("redstone_comparator_off", &["comparator"], &[]),
    ("redstone_comparator_on", &["comparator"], &[]),
    ("redstone_lamp_off", &["redstone_lamp"], &[]),
    ("redstone_lamp_on", &["redstone_lamp"], &[]),
    ("redstone_torch_off", &["redstone_torch"], &[]),
    ("redstone_torch_on", &["redstone_torch"], &[]),
    ("rose_red", &["red_dye"], &[]),
    (
        "sapling",
        &["*_sapling"],
        &["oak", "spruce", "birch", "jungle", "acacia", "dark_oak"],
    ),
    ("scute", &["turtle_scute"], &[]),
    ("seeds", &["wheat_seeds"], &[]),
    ("sign", &["oak_sign"], &[]),
    ("sign_post", &["oak_sign"], &[]),
    (
        "silver_glazed_terracotta",
        &["light_gray_glazed_terracotta"],
        &[],
    ),
    ("silver_shulker_box", &["light_gray_shulker_box"], &[]),
    (
        "skull",
        &[
            "*_skull",
            "zombie_head",
            "player_head",
            "creeper_head",
            "dragon_head",
        ],
        &["skeleton", "wither_skeleton"],
    ),
    (
        "skull_item",
        &[
            "*_skull",
            "zombie_head",
            "player_head",
            "creeper_head",
            "dragon_head",
        ],
        &["skeleton", "wither_skeleton"],
    ),
    (
        "smooth_brick",
        &[
            "stone_bricks",
            "mossy_stone_bricks",
            "cracked_stone_bricks",
            "chiseled_stone_bricks",
        ],
        &[],
    ),
    ("smooth_stairs", &["stone_brick_stairs"], &[]),
    ("snow_ball", &["snowball"], &[]),
    ("soil", &["farmland"], &[]),
    ("speckled_melon", &["glistering_melon_slice"], &[]),
    ("spruce_wood_stairs", &["spruce_stairs"], &[]),
    ("stained_clay", &["*_terracotta"], COLORS),
    ("stained_glass", &["*_stained_glass"], COLORS),
    ("stained_glass_pane", &["*_stained_glass_pane"], COLORS),
    ("standing_banner", &["*_banner"], COLORS),
    ("stationary_lava", &["lava"], &[]),
    ("stationary_water", &["water"], &[]),
    ("stone_plate", &["stone_pressure_plate"], &[]),
    ("stone_spade", &["stone_shovel"], &[]),
    ("storage_minecart", &["chest_minecart"], &[]),
    ("sugar_cane_block", &["sugar_cane"], &[]),
    ("sulphur", &["gunpowder"], &[]),
    ("thin_glass", &["glass_pane"], &[]),
    ("totem", &["totem_of_undying"], &[]),
    ("trap_door", &["oak_trapdoor"], &[]),
    ("wall_banner", &["*_banner"], COLORS),
    ("wall_sign", &["oak_sign"], &[]),
    ("watch", &["clock"], &[]),
    ("water_lily", &["lily_pad"], &[]),
    ("web", &["cobweb"], &[]),
    (
        "wood",
        &["*_planks"],
        &["oak", "spruce", "birch", "jungle", "acacia", "dark_oak"],
    ),
    ("wood_axe", &["wooden_axe"], &[]),
    ("wood_button", &["oak_button"], &[]),
    ("wood_door", &["oak_door"], &[]),
    ("wood_hoe", &["wooden_hoe"], &[]),
    ("wood_pickaxe", &["wooden_pickaxe"], &[]),
    ("wood_plate", &["oak_pressure_plate"], &[]),
    ("wood_spade", &["wooden_shovel"], &[]),
    ("wood_stairs", &["oak_stairs"], &[]),
    ("wood_sword", &["wooden_sword"], &[]),
    ("wooden_door", &["oak_door"], &[]),
    ("wool", &["*_wool"], COLORS),
    ("workbench", &["crafting_table"], &[]),
    ("yellow_flower", &["dandelion"], &[]),
];

/// What an old name means today; nothing if that is not certain. Only for a name the server does
/// not know.
pub fn today(name: &str) -> Vec<String> {
    let Ok(found) = OLD.binary_search_by_key(&name, |(old, ..)| old) else {
        return Vec::new();
    };
    let (_, names, kinds) = OLD[found];
    let mut today = Vec::new();
    for name in names {
        match name.split_once('*') {
            Some((before, after)) => {
                today.extend(kinds.iter().map(|kind| format!("{before}{kind}{after}")));
            }
            None => today.push((*name).to_owned()),
        }
    }
    today
}

/// Names of beings, the old one first.
const BEINGS: &[(&str, &str)] = &[
    ("evocation_illager", "evoker"),
    ("illusion_illager", "illusioner"),
    ("mushroom_cow", "mooshroom"),
    ("pig_zombie", "zombified_piglin"),
    ("snowman", "snow_golem"),
    ("villager_golem", "iron_golem"),
    ("vindication_illager", "vindicator"),
    ("zombie_pigman", "zombified_piglin"),
];

/// What the old name of a being is today.
pub fn being(name: &str) -> Option<&'static str> {
    let mut all = BEINGS.iter();
    all.find(|(old, _)| *old == name).map(|(_, today)| *today)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_old_names_stand_in_order_and_lead_to_others() {
        assert!(OLD.is_sorted_by(|(one, ..), (next, ..)| one < next));
        for (name, today, kinds) in OLD {
            assert!(!today.contains(name), "{name}");
            let has_kinds = today.iter().any(|today| today.contains('*'));
            assert_eq!(has_kinds, !kinds.is_empty(), "{name}");
        }
        assert_eq!(today("workbench"), ["crafting_table"]);
        assert_eq!(today("log_2"), ["acacia_log", "dark_oak_log"]);
        assert_eq!(today("wool").len(), 16);
        assert_eq!(today("grass"), [""; 0]);
    }
}
