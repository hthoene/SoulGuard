//! What worlds are called in commands, permissions and folders.

/// The name of a world as servers know it, from the id of its dimension and its folder, which is a
/// path for a world among the dimensions of the default one. `default_folder` is that of the
/// overworld. The default world's own dimensions get the usual endings.
///
/// ```
/// use soulguard_core::store::world_name;
///
/// let name = |id, folder| world_name(id, folder, "world");
/// assert_eq!(name("minecraft:overworld", "world"), "world");
/// assert_eq!(name("minecraft:the_nether", "world"), "world_nether");
/// assert_eq!(name("minecraft:the_end", "world"), "world_the_end");
/// assert_eq!(name("minecraft:caves", "world"), "world_minecraft_caves");
/// assert_eq!(name("minecraft:plots", "Plots"), "Plots");
/// assert_eq!(name("minecraft:extra", "world/dimensions/minecraft/extra"), "extra");
/// assert_eq!(name("minecraft:extra", r"world\dimensions\minecraft\extra"), "extra");
/// assert_eq!(name("minecraft:a/b", "world/dimensions/minecraft/a/b"), "a/b");
/// assert_eq!(name("sky:a/b", "world/dimensions/sky/a/b"), "world_sky_a_b");
/// ```
pub fn world_name(id: &str, folder: &str, default_folder: &str) -> String {
    let (space, path) = id.split_once(':').unwrap_or(("minecraft", id));
    let own = |default: &str| match (space, path) {
        ("minecraft", "overworld") => default.to_owned(),
        ("minecraft", "the_nether") => format!("{default}_nether"),
        ("minecraft", "the_end") => format!("{default}_the_end"),
        _ => format!("{default}_{space}_{}", path.replace('/', "_")),
    };
    // Windows separates with the other one.
    let slashed = folder.replace('\\', "/");
    match slashed.strip_suffix(&format!("/dimensions/{space}/{path}")) {
        // Only a world beside the default one has such a folder and an id of the game's.
        Some(_) if space == "minecraft" => path.to_owned(),
        Some(default) => own(default),
        None if folder == default_folder => own(folder),
        None => folder.to_owned(),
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

/// What the folder of a world was called by versions that took the path of its dimension for its
/// name, such as `world_dimensions_minecraft_extra`.
///
/// ```
/// use soulguard_core::store::former_folder_name;
///
/// let name = former_folder_name("minecraft:extra", "world");
/// assert_eq!(name, "world_dimensions_minecraft_extra");
/// ```
pub fn former_folder_name(id: &str, default_folder: &str) -> String {
    folder_name(&format!("{default_folder}/dimensions/{id}"))
}
