//! Which handlers the regions and settings in use need.

use std::sync::OnceLock;

use soulguard_core::flag::{
    EXP_DROPS, FALL_DAMAGE, Flag, INVINCIBLE, NATURAL_HEALTH_REGEN, NATURAL_HUNGER_DRAIN,
    RECEIVE_CHAT, SEND_CHAT, SPAWN,
};
use soulguard_core::rule::chat;
use soulguard_core::settings::PlayerDamage;
use soulguard_core::view::{Needs, View, World};
use soulkit_protect::{Action, Follow, Origin};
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
    let any = |is_so: &dyn Fn(&World) -> bool| view.worlds().any(is_so);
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
            Topic::Hang => any(&|world| !world.blocks.hang.is_empty()),
            Topic::LavaSpread => any(&|world| !world.blocks.below_lava.is_empty()),
            Topic::SnowFall => any(&|world| !world.blocks.below_snow.is_empty()),
            Topic::Safety => has(INVINCIBLE) || has(FALL_DAMAGE) || any(&is_anybody_safe),
            Topic::Joining => any(&is_anybody_a_god),
            Topic::Deaths => any(&|world| world.settings.player_damage.disable_death_messages),
            Topic::Lightning => view.asks(Action::LightByLightning),
            Topic::Transform => view.asks(Action::Appear(Origin::Nature)),
            Topic::Board => any(&|world| world.settings.mobs.block_vehicle_entry),
            Topic::Slimes => any(&|world| world.settings.mobs.block_above_ground_slimes),
        },
    }
}

/// Whether players get god mode by themselves.
fn is_anybody_a_god(world: &World) -> bool {
    world.settings.auto_invincible || world.settings.auto_invincible_group
}

/// Whether a setting keeps harm from players or their wolves.
fn is_anybody_safe(world: &World) -> bool {
    let settings = &world.settings;
    // Mobs are asked about elsewhere, and the messages come afterwards.
    let others = PlayerDamage {
        disable_mob_damage: false,
        disable_death_messages: false,
        ..settings.player_damage.clone()
    };
    settings.mobs.anti_wolf_dumbness || others != PlayerDamage::default() || is_anybody_a_god(world)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use soulguard_core::flag::Value;
    use soulguard_core::region::{Region, RegionId, Shape};
    use soulguard_core::settings::{Blocks, Settings};
    use soulguard_core::view::WorldKey;
    use soulkit_protect_server::handler::Topic as Shared;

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
    #[test]
    fn settings_wake_what_they_are_about() {
        let needs = |edit: fn(&mut Settings)| {
            let mut settings = Settings::default();
            edit(&mut settings);
            let key = WorldKey {
                index: 0,
                generation: 0,
            };
            let mut world = World::closed(key, "world");
            world.is_open = true;
            world.blocks = Arc::new(Blocks::find(&settings, ["minecraft:gravel".to_owned()]).0);
            world.settings = Arc::new(settings);
            let mut view = View::default();
            view.insert(world);
            let needs = view.needs();
            let all = [
                Need::Shared(Shared::Explosion),
                Need::Shared(Shared::Hurt),
                Need::Shared(Shared::Appear),
                Need::Shared(Shared::Push),
                Need::Own(Topic::Hang),
                Need::Own(Topic::Safety),
                Need::Own(Topic::Joining),
                Need::Own(Topic::Transform),
                Need::Own(Topic::Board),
            ];
            let wanted = all.into_iter().filter(|need| wants(&view, &needs, *need));
            wanted.collect::<Vec<_>>()
        };
        assert_eq!(needs(|_| ()), []);
        let explosion = Need::Shared(Shared::Explosion);
        assert_eq!(needs(|all| all.ignition.block_tnt = true), [explosion]);
        let hurt = Need::Shared(Shared::Hurt);
        let mobs = needs(|all| all.player_damage.disable_mob_damage = true);
        assert_eq!(mobs, [hurt]);
        let gravel = needs(|all| all.physics.no_physics_gravel = true);
        assert_eq!(gravel, [Need::Own(Topic::Hang)]);
        let safety = Need::Own(Topic::Safety);
        let lava = needs(|all| all.player_damage.disable_lava_damage = true);
        assert_eq!(lava, [safety]);
        let gods = needs(|all| all.auto_invincible = true);
        assert_eq!(gods, [safety, Need::Own(Topic::Joining)]);
        let bats = needs(|all| all.mobs.block_creature_spawn = vec!["minecraft:bat".into()]);
        let transform = Need::Own(Topic::Transform);
        assert_eq!(bats, [Need::Shared(Shared::Appear), transform]);
        let boats = needs(|all| all.mobs.block_vehicle_entry = true);
        assert_eq!(boats, [Need::Own(Topic::Board)]);
    }
}
