//! Which handlers the regions and settings in use need.

use soulguard_core::view::View;
use soulkit_protect::Follow;
use soulkit_protect_server::Wake;

use crate::handler::Topic;

/// The handlers, which follow the state: each is awake as long as something has a say in what it
/// asks for.
#[derive(Debug)]
pub struct Handlers(pub Wake<Topic>);

impl Follow<View> for Handlers {
    fn before(&self, next: &View) {
        self.0.wake(|topic| wants(next, topic));
    }

    fn after(&self, now: &View) {
        self.0.rest(|topic| wants(now, topic));
    }
}

/// Whether handlers of this topic have something to do.
fn wants(view: &View, topic: Topic) -> bool {
    view.worlds().any(|world| topic.is_needed(world))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use soulguard_core::settings::{Blocks, Settings};
    use soulguard_core::view::{World, WorldKey};
    use soulkit_protect_server::handler::Topic as Shared;

    use super::*;

    #[test]
    fn nothing_is_awake_unless_a_world_is_closed_or_has_a_region() {
        let key = WorldKey {
            index: 0,
            generation: 0,
        };
        let topics = [
            Topic::Shared(Shared::Break),
            Topic::Shared(Shared::Piston),
            Topic::Hang,
        ];
        let is_awake = |view: &View| topics.map(|topic| wants(view, topic));
        let mut view = View::default();
        assert_eq!(is_awake(&view), [false; 3]);
        view.insert(World::closed(key, "world"));
        assert_eq!(is_awake(&view), [true, true, false]);
        view.world_mut(key).unwrap().is_open = true;
        assert_eq!(is_awake(&view), [false; 3]);

        let mut settings = Settings::default();
        settings.physics.no_physics_gravel = true;
        let blocks = Blocks::find(&settings, ["minecraft:gravel".to_owned()]).0;
        view.world_mut(key).unwrap().blocks = Arc::new(blocks);
        assert_eq!(is_awake(&view), [false, false, true]);
    }
}
