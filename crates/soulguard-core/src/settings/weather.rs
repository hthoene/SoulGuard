//! Rain, thunder and lightning.

use soulkit::config::{Id, List, Switch};
use soulkit::settings;

settings! {
    pub struct Weather {
        /// Blocks lightning does not strike, such as ["oak_log", "lightning_rod"].
        prevent_lightning_strike_blocks: Vec<String> = Vec::new() => List(Id, 1000); mark(normal),
        /// Whether lightning lights no fire.
        disable_lightning_strike_fire: bool = false => Switch; mark(normal),
        /// Whether there are no thunderstorms. It can still rain.
        disable_thunderstorm: bool = false => Switch; mark(normal),
        /// Whether it neither rains nor thunders.
        disable_weather: bool = false => Switch; mark(normal),
        /// Whether pigs struck by lightning stay pigs.
        disable_pig_zombification: bool = false => Switch; mark(normal),
        /// Whether villagers struck by lightning stay villagers.
        disable_villager_witchification: bool = false => Switch; mark(normal),
        /// Whether creepers struck by lightning are not charged.
        disable_powered_creepers: bool = false => Switch; mark(normal),
        /// Whether it always rains. Where there is no weather, this does nothing.
        always_raining: bool = false => Switch; mark(normal),
        /// Whether there is always a thunderstorm. Where there are none, this does nothing.
        always_thundering: bool = false => Switch; mark(normal),
    }
}
