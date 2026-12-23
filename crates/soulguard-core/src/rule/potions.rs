//! Which effects a potion has, for `gameplay.block-potions`.

/// The effects of the game's potions by their names without `strong_` and `long_`. Those not here
/// are called like their effect.
const OTHER_NAMES: &[(&str, &[&str])] = &[
    ("swiftness", &["speed"]),
    ("healing", &["instant_health"]),
    ("harming", &["instant_damage"]),
    ("leaping", &["jump_boost"]),
    ("turtle_master", &["slowness", "resistance"]),
];

/// Whether what is in a potion, as its item says it in `potion_contents`, has one of these effects,
/// each with its namespace.
pub fn has_any(contents: &str, effects: &[String]) -> bool {
    let is_listed = |effect: &str| {
        let effect = effect.strip_prefix("minecraft:").unwrap_or(effect);
        let mut listed = effects.iter();
        listed.any(|one| one.strip_prefix("minecraft:").unwrap_or(one) == effect)
    };
    // Its own effects are named by `id`, the kind of potion by `potion`. No other text in there
    // looks like that: a name of the potion has escaped quotes.
    after(contents, "id").any(is_listed)
        || after(contents, "potion").any(|potion| {
            let name = potion.strip_prefix("minecraft:").unwrap_or(potion);
            let name = name.strip_prefix("strong_").unwrap_or(name);
            let name = name.strip_prefix("long_").unwrap_or(name);
            match OTHER_NAMES.iter().find(|(other, _)| *other == name) {
                Some((_, effects)) => effects.iter().any(|effect| is_listed(effect)),
                None => is_listed(name),
            }
        })
}

/// The texts that stand behind this key.
fn after<'a>(contents: &'a str, key: &str) -> impl Iterator<Item = &'a str> {
    let starts = contents.match_indices(key);
    starts.filter_map(move |(at, _)| {
        let before = contents[..at].trim_end_matches('"').trim_end();
        let is_key = before.ends_with(['{', ',']);
        let rest = contents[at + key.len()..].trim_start_matches('"');
        let value = rest.trim_start().strip_prefix(':')?.trim_start();
        let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let value = value[1..].split(quote).next()?;
        is_key.then_some(value)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_potion_has_the_effects_of_its_kind_and_its_own() {
        let listed = ["speed", "resistance", "poison"].map(|name| format!("minecraft:{name}"));
        let has = |contents: &str| has_any(contents, &listed);
        assert!(has(r#"{potion:"minecraft:swiftness"}"#));
        assert!(has(r#"{potion: "minecraft:strong_swiftness"}"#));
        assert!(has(r#"{"potion":"minecraft:long_turtle_master"}"#));
        assert!(has(r#"{potion:"minecraft:long_poison"}"#));
        assert!(has(
            r#"{custom_effects:[{amplifier:1b,id:"minecraft:luck"},{id:"minecraft:poison",duration:20}]}"#
        ));
        assert!(!has(r#"{potion:"minecraft:healing"}"#));
        assert!(!has(r#"{potion:"minecraft:water"}"#));
        assert!(!has(r#"{custom_name:"poison",potion:"minecraft:luck"}"#));
        assert!(!has("{}") && !has(""));
    }
}
