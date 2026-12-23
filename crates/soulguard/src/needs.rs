//! Which handlers the regions and settings in use need.

use soulguard_core::view::{Needs, View};
use soulkit_protect::Follow;
use soulkit_protect_server::Wake;
use soulkit_protect_server::handler::Topic;

/// The handlers, which follow the state: each is awake as long as something needs it.
#[derive(Debug)]
pub struct Handlers(pub Wake<Topic>);

impl Follow<View> for Handlers {
    fn before(&self, next: &View) {
        let needs = next.needs();
        self.0.wake(|topic| wants(&needs, topic));
    }

    fn after(&self, now: &View) {
        let needs = now.needs();
        self.0.rest(|topic| wants(&needs, topic));
    }
}

/// Whether handlers of this topic have something to do.
const fn wants(needs: &Needs, topic: Topic) -> bool {
    match topic {
        Topic::Break
        | Topic::Place
        | Topic::Bucket
        | Topic::Fertilize
        | Topic::Use
        | Topic::UseBeing
        | Topic::TakeBook
        | Topic::OpenMount
        | Topic::Frame
        | Topic::Hatch
        | Topic::Pass
        | Topic::Thing => needs.protection,
        // Nobody can forbid it.
        Topic::Copy => false,
    }
}

#[cfg(test)]
mod tests {
    use soulguard_core::view::{World, WorldKey};

    use super::*;

    /// Every topic. A new one makes `wants` fail to compile and belongs here as well.
    const ALL: [Topic; 13] = [
        Topic::Break,
        Topic::Place,
        Topic::Bucket,
        Topic::Fertilize,
        Topic::Use,
        Topic::UseBeing,
        Topic::TakeBook,
        Topic::OpenMount,
        Topic::Frame,
        Topic::Hatch,
        Topic::Pass,
        Topic::Thing,
        Topic::Copy,
    ];

    fn wanted(view: &View) -> usize {
        let needs = view.needs();
        ALL.iter().filter(|topic| wants(&needs, **topic)).count()
    }

    #[test]
    fn nothing_is_awake_unless_a_world_is_closed_or_has_a_region() {
        let key = WorldKey {
            index: 0,
            generation: 0,
        };
        let mut view = View::default();
        assert_eq!(wanted(&view), 0);
        view.insert(World::closed(key, "world"));
        // All but copying.
        assert_eq!(wanted(&view), ALL.len() - 1);
        view.world_mut(key).unwrap().is_open = true;
        assert_eq!(wanted(&view), 0);
    }
}
