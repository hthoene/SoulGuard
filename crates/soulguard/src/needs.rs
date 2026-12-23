//! Which handlers the regions and settings in use need.

use std::sync::OnceLock;

use soulguard_core::flag::{
    EXP_DROPS, Flag, NATURAL_HEALTH_REGEN, NATURAL_HUNGER_DRAIN, RECEIVE_CHAT, SEND_CHAT, SPAWN,
};
use soulguard_core::rule::chat;
use soulguard_core::view::{Needs, View};
use soulkit_protect::Follow;
use soulkit_protect_server::{Wake, handler, movement};

use crate::handler::Topic;
use crate::movement::Movement;

/// What a handler is for: those shared with other plugins and our own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    /// Asks before something is done.
    Shared(handler::Topic),
    /// Follows players.
    Movement(movement::Topic),
    /// Only SoulGuard has it.
    Own(Topic),
}

impl From<handler::Topic> for Need {
    fn from(topic: handler::Topic) -> Self {
        Self::Shared(topic)
    }
}

impl From<movement::Topic> for Need {
    fn from(topic: movement::Topic) -> Self {
        Self::Movement(topic)
    }
}

/// The handlers, which follow the state: each is awake as long as something has a say in what it
/// asks for.
#[derive(Debug)]
pub struct Handlers {
    wake: Wake<Need>,
    /// Looks at the players when something else holds around them. Set once in `load`.
    movement: OnceLock<Movement>,
}

impl Handlers {
    pub fn new(wake: Wake<Need>) -> Self {
        Self {
            wake,
            movement: OnceLock::new(),
        }
    }

    /// Who follows players from now on.
    pub fn follow_with(&self, movement: Movement) {
        self.movement.get_or_init(|| movement);
    }
}

impl Follow<View> for Handlers {
    fn before(&self, next: &View) {
        let needs = next.needs();
        self.wake.wake(|need| wants(next, &needs, need));
    }

    fn after(&self, now: &View) {
        let needs = now.needs();
        self.wake.rest(|need| wants(now, &needs, need));
        if let Some(movement) = self.movement.get() {
            movement::look(movement, needs.moves.follows);
        }
    }
}

/// Whether handlers for this have something to do.
fn wants(view: &View, needs: &Needs, need: Need) -> bool {
    let has = |flag: Flag| needs.flags.has(flag);
    match need {
        Need::Shared(topic) => topic.actions().iter().any(|&action| view.asks(action)),
        Need::Movement(topic) => {
            let asks = match topic {
                movement::Topic::Teleport => needs.moves.refuses_teleports,
                _ => needs.moves.refuses_steps,
            };
            topic.is_needed(asks, needs.moves.follows)
        }
        Need::Own(topic) => match topic {
            Topic::Chat => has(SEND_CHAT) || has(RECEIVE_CHAT),
            Topic::Command => needs.flags.meets(&chat::COMMANDS),
            Topic::Respawn => has(SPAWN),
            Topic::Regenerate => has(NATURAL_HEALTH_REGEN),
            Topic::Hunger => has(NATURAL_HUNGER_DRAIN),
            Topic::Experience => has(EXP_DROPS) || needs.takes_experience,
        },
    }
}

#[cfg(test)]
mod tests {
    use soulguard_core::flag::Value;
    use soulguard_core::region::{Region, RegionId, Shape};
    use soulguard_core::view::{World, WorldKey};

    use super::*;

    /// Two that any region wakes, two more that a closed world wakes, and others that only a flag
    /// wakes.
    const SOME: [Need; 15] = [
        Need::Shared(handler::Topic::Break),
        Need::Shared(handler::Topic::Place),
        Need::Shared(handler::Topic::PickUp),
        Need::Shared(handler::Topic::Drop),
        Need::Movement(movement::Topic::Step),
        Need::Movement(movement::Topic::Teleport),
        Need::Movement(movement::Topic::Ride),
        Need::Movement(movement::Topic::Moved),
        Need::Movement(movement::Topic::Arrive),
        Need::Own(Topic::Chat),
        Need::Own(Topic::Command),
        Need::Own(Topic::Respawn),
        Need::Own(Topic::Regenerate),
        Need::Own(Topic::Hunger),
        Need::Own(Topic::Experience),
    ];

    fn wanted(view: &View) -> Vec<Need> {
        let needs = view.needs();
        SOME.into_iter()
            .filter(|need| wants(view, &needs, *need))
            .collect()
    }

    /// The names of what is awake besides if a region says this.
    fn wanted_with(flag: &str, value: &str) -> String {
        let key = WorldKey {
            index: 0,
            generation: 0,
        };
        let mut world = World::closed(key, "world");
        world.is_open = true;
        let mut global = Region::new(RegionId::global(), Shape::Nowhere);
        let flag = Flag::find(flag).unwrap();
        let value = Value::parse(flag.kind(), value, "world").unwrap();
        assert!(global.flags.set(flag, value));
        world.regions.insert(global).unwrap();
        let mut view = View::default();
        view.insert(world);
        let names = wanted(&view).into_iter().skip(2).map(|need| match need {
            Need::Shared(topic) => format!("{topic:?}"),
            Need::Movement(topic) => format!("{topic:?}"),
            Need::Own(topic) => format!("{topic:?}"),
        });
        names.collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn a_flag_wakes_only_what_reads_it() {
        assert_eq!(wanted_with("entry", "deny"), "Step Teleport Ride");
        assert_eq!(wanted_with("enderpearl", "deny"), "Teleport");
        assert_eq!(wanted_with("greeting", "Hi"), "Teleport Ride Moved Arrive");
        assert_eq!(wanted_with("heal-delay", "1"), "Teleport Ride Moved Arrive");
        assert_eq!(wanted_with("blocked-cmds", "tp"), "Command");
        assert_eq!(wanted_with("receive-chat", "deny"), "Chat");
        assert_eq!(wanted_with("exp-drops", "deny"), "Experience");
        assert_eq!(wanted_with("item-drop", "deny"), "Drop");
        assert_eq!(wanted_with("teleport-message", "Hi"), "");
    }

    #[test]
    fn nothing_is_awake_unless_a_world_is_closed_or_has_a_region() {
        let key = WorldKey {
            index: 0,
            generation: 0,
        };
        let mut view = View::default();
        assert_eq!(wanted(&view), []);
        view.insert(World::closed(key, "world"));
        assert_eq!(wanted(&view), SOME[..4]);
        view.world_mut(key).unwrap().is_open = true;
        assert_eq!(wanted(&view), []);
    }
}
