//! What the folders of worlds are called.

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
