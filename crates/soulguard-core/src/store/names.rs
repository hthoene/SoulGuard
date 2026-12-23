//! What worlds are called in commands, permissions and folders.

/// The name of a world as servers know it, from the id of its dimension and its folder.
/// `default_folder` is that of the overworld. The default world's dimensions share it, so they get
/// the usual endings.
///
/// ```
/// use soulguard_core::store::world_name;
///
/// let name = |id, folder| world_name(id, folder, "world");
/// assert_eq!(name("minecraft:overworld", "world"), "world");
/// assert_eq!(name("minecraft:the_nether", "world"), "world_nether");
/// assert_eq!(name("minecraft:the_end", "world"), "world_the_end");
/// assert_eq!(name("sky:islands", "world"), "world_sky_islands");
/// assert_eq!(name("minecraft:plots", "plots"), "plots");
/// ```
pub fn world_name(id: &str, folder: &str, default_folder: &str) -> String {
    if folder != default_folder {
        return folder.to_owned();
    }
    match id {
        "minecraft:overworld" => folder.to_owned(),
        "minecraft:the_nether" => format!("{folder}_nether"),
        "minecraft:the_end" => format!("{folder}_the_end"),
        other => format!("{folder}_{}", other.replace([':', '/'], "_")),
    }
}

/// The name of a world's folder below `worlds`: its name without characters that some system
/// does not allow in a folder, or that would lead elsewhere.
///
/// ```
/// use soulguard_core::store::folder_name;
///
/// assert_eq!(folder_name("My World-2"), "My World-2");
/// assert_eq!(folder_name("../a:b"), ".._a_b");
/// assert_eq!(folder_name(".."), "__");
/// ```
pub fn folder_name(world: &str) -> String {
    if world.is_empty() || world.chars().all(|c| c == '.') {
        return "_".repeat(world.len().max(1));
    }
    let is_wrong = |c: char| c.is_control() || r#"/\:*?"<>|"#.contains(c);
    world.replace(is_wrong, "_")
}
