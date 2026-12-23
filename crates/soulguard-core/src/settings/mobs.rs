//! What mobs do.

use soulkit::config::Switch;
use soulkit::settings;

settings! {
    pub struct Mobs {
        /// Whether snow golems leave no snow behind.
        disable_snowman_trails: bool = false => Switch,
    }
}
