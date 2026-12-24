//! The blocks that lists in the settings name, as the numbers of one server.

use std::collections::HashSet;

use soulkit_protect::BlockState;

use super::Settings;

/// Block states, one bit for each.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BlockSet(Vec<u64>);

/// What the settings of a world say about single blocks. Empty lists take no memory.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Blocks {
    /// `physics.no-physics-sand` and `.no-physics-gravel`: they do not fall.
    pub hang: BlockSet,
    /// `physics.vine-like-rope-ladders`: the ladder.
    pub rope: BlockSet,
    /// `physics.allow-portal-anywhere`: the nether portal.
    pub frameless: BlockSet,
    /// `physics.disable-water-damage-blocks`.
    pub waterproof: BlockSet,
    /// `fire.disable-fire-spread-blocks`.
    pub fireproof: BlockSet,
    /// `fire.lava-spread-blocks`; empty: lava flows over all of them.
    pub below_lava: BlockSet,
    /// `dynamics.snow-fall-blocks`; empty: snow lies on all of them.
    pub below_snow: BlockSet,
    /// `weather.prevent-lightning-strike-blocks`.
    pub lightning_proof: BlockSet,
}

impl BlockSet {
    /// Whether the block is in it.
    #[inline]
    pub fn has(&self, BlockState(state): BlockState) -> bool {
        let word = self.0.get(state as usize / 64);
        word.is_some_and(|word| word >> (state % 64) & 1 == 1)
    }

    /// Whether no block is in it.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn insert(&mut self, state: u32) {
        let word = state as usize / 64;
        if word >= self.0.len() {
            self.0.resize(word + 1, 0);
        }
        self.0[word] |= 1 << (state % 64);
    }
}

impl Blocks {
    /// Finds the blocks of these settings among all states of the server, which stand in the order
    /// of their numbers and are written as in `minecraft:oak_log[axis=y]`. They are looked at only
    /// if a list needs them. Answers as well which names the server does not know.
    pub fn find(
        settings: &Settings,
        states: impl IntoIterator<Item = String>,
    ) -> (Self, Vec<String>) {
        let mut found = Self::default();
        let mut hang = Vec::new();
        if settings.physics.no_physics_sand {
            hang.extend(["minecraft:sand", "minecraft:red_sand"].map(str::to_owned));
        }
        if settings.physics.no_physics_gravel {
            hang.push("minecraft:gravel".to_owned());
        }
        let only = |is_set: bool, name: &str| -> Vec<_> {
            let name = is_set.then(|| name.to_owned());
            name.into_iter().collect()
        };
        let physics = &settings.physics;
        let rope = only(physics.vine_like_rope_ladders, "minecraft:ladder");
        let frameless = only(physics.allow_portal_anywhere, "minecraft:nether_portal");
        let mut lists = [
            (&hang, &mut found.hang),
            (&rope, &mut found.rope),
            (&frameless, &mut found.frameless),
            (
                &settings.physics.disable_water_damage_blocks,
                &mut found.waterproof,
            ),
            (
                &settings.fire.disable_fire_spread_blocks,
                &mut found.fireproof,
            ),
            (&settings.fire.lava_spread_blocks, &mut found.below_lava),
            (&settings.dynamics.snow_fall_blocks, &mut found.below_snow),
            (
                &settings.weather.prevent_lightning_strike_blocks,
                &mut found.lightning_proof,
            ),
        ];
        let names = lists.iter().flat_map(|(names, _)| names.iter());
        let mut unknown: HashSet<String> = names.cloned().collect();
        if unknown.is_empty() {
            return (found, Vec::new());
        }
        for (state, number) in states.into_iter().zip(0..) {
            let name = state.split_once('[').map_or(&*state, |(name, _)| name);
            for (names, set) in &mut lists {
                if names.iter().any(|one| one == name) {
                    set.insert(number);
                    unknown.remove(name);
                }
            }
        }
        let mut unknown: Vec<_> = unknown.into_iter().collect();
        unknown.sort();
        (found, unknown)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_is_in_a_list_with_all_its_states() {
        let states = || {
            let states = ["stone", "torch", "fire[age=0]", "fire[age=1]", "red_sand"];
            states.map(|state| format!("minecraft:{state}"))
        };
        let mut settings = Settings::default();
        let nobody = std::iter::from_fn(|| panic!("asked for the states"));
        assert_eq!(Blocks::find(&settings, nobody), Default::default());

        settings.physics.no_physics_sand = true;
        settings.physics.disable_water_damage_blocks =
            vec!["minecraft:fire".into(), "mod:lamp".into()];
        let (blocks, unknown) = Blocks::find(&settings, states());
        let of = |set: &BlockSet| {
            let states = (0..200).filter(|&state| set.has(BlockState(state)));
            states.collect::<Vec<_>>()
        };
        assert_eq!(
            (of(&blocks.waterproof), of(&blocks.hang)),
            (vec![2, 3], vec![4])
        );
        assert!(blocks.below_lava.is_empty() && !blocks.hang.is_empty());
        assert_eq!(unknown, ["minecraft:sand", "mod:lamp"]);
        assert!(blocks.rope.is_empty() && blocks.frameless.is_empty());

        let mut settings = Settings::default();
        settings.physics.vine_like_rope_ladders = true;
        settings.physics.allow_portal_anywhere = true;
        let states = ["minecraft:nether_portal[axis=x]", "minecraft:ladder"];
        let (blocks, _) = Blocks::find(&settings, states.map(str::to_owned));
        assert_eq!(
            (of(&blocks.frameless), of(&blocks.rope)),
            (vec![0], vec![1])
        );
    }
}
