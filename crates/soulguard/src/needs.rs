//! Which handlers the regions and settings in use need.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use soulguard_core::flag::{
    CHAT_PREFIX, CHAT_SUFFIX, DENY_ITEM_DROPS, DENY_ITEM_PICKUP, DISABLE_COMPLETELY, DISABLE_THROW,
    EXP_DROPS, FALL_DAMAGE, Flag, FlagSet, GLIDE, GODMODE, HIDE_PLAYERS, INVENTORY_CRAFT,
    INVINCIBLE, ITEM_DURABILITY, JOIN_LOCATION, KEEP_EXP, KEEP_INVENTORY, LIGHTNING_DAMAGE,
    NATURAL_HEALTH_REGEN, NATURAL_HUNGER_DRAIN, PERMIT_WORKBENCHES, RECEIVE_CHAT, RESPAWN_LOCATION,
    SEND_CHAT, SPAWN,
};
use soulguard_core::rule::{chat, movement as passing, weather};
use soulguard_core::settings::{BlockSet, Blocks, PlayerDamage, Settings};
use soulguard_core::view::{Needs, View};
use soulkit_protect::{Action, Follow, Origin};
use soulkit_protect_server::{Contract, Wake, handler, movement};
use soulkit_server::by_target;

use crate::contract::Answering;
use crate::grants::{Cause, Grants};
use crate::handler::Topic;
use crate::kept::Chunks;
use crate::movement::Movement;
use crate::permits::{For, Gate};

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

impl From<Topic> for Need {
    fn from(topic: Topic) -> Self {
        Self::Own(topic)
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
    /// Answers other plugins as long as something is protected. Set once in `load`.
    contract: OnceLock<Contract<Answering>>,
    /// Counts the states so far.
    changes: AtomicU64,
    grants: Grants,
    /// Those for build permissions, which are awake together.
    permits: (Wake<For>, Gate),
    /// The chunks regions keep loaded.
    chunks: Chunks,
}

impl Handlers {
    pub fn new(wake: Wake<Need>, permits: (Wake<For>, Gate)) -> Self {
        Self {
            wake,
            movement: OnceLock::new(),
            contract: OnceLock::new(),
            changes: AtomicU64::new(0),
            grants: Grants::default(),
            permits,
            chunks: Chunks::default(),
        }
    }

    /// Who follows players from now on.
    pub fn follow_with(&self, movement: Movement) {
        self.movement.get_or_init(|| movement);
    }

    /// Looks afresh what holds around a player.
    pub fn look_at(&self, player: u128) {
        if let Some(movement) = self.movement.get() {
            movement::look_at(movement, player);
        }
    }

    /// Who answers other plugins from now on.
    pub fn answer_with(&self, contract: Contract<Answering>) {
        self.contract.get_or_init(|| contract);
    }

    /// Another number than before once the state is another one.
    pub fn changes(&self) -> u64 {
        self.changes.load(Ordering::Acquire)
    }
}

impl Follow<View> for Handlers {
    fn before(&self, next: &View) {
        let needs = next.needs();
        self.wake.wake(|need| wants(next, &needs, need));
        if next.needs_permits() {
            let (wake, gate) = &self.permits;
            gate.open();
            wake.wake(|_| true);
        }
        if next.answers()
            && let Some(contract) = self.contract.get()
        {
            contract.wake();
        }
    }

    fn after(&self, now: &View) {
        self.changes.fetch_add(1, Ordering::Release);
        if !now.answers()
            && let Some(contract) = self.contract.get()
        {
            contract.rest();
        }
        let needs = now.needs();
        self.wake.rest(|need| wants(now, &needs, need));
        if !now.needs_permits() {
            let (wake, gate) = &self.permits;
            gate.close();
            wake.rest(|_| false);
        }
        if let Some(movement) = self.movement.get() {
            self.chunks.follow(now, &movement.bypass.worlds);
            movement::look(movement, needs.moves.follows);
            if by_target(false, true) {
                self.grants.tell(&movement.texts, |cause| match cause {
                    Cause::Topic(topic) => wants(now, &needs, Need::Own(topic)),
                    Cause::Flags(flags) => needs.flags.meets(&flags),
                    Cause::Blacklist(deed) => now.blacklists_do(deed),
                });
            }
        }
    }
}

/// The flags about what hurts players.
const SAFETY: FlagSet = FlagSet::of(&[INVINCIBLE, GODMODE, FALL_DAMAGE, LIGHTNING_DAMAGE]);

/// Whether handlers for this have something to do.
fn wants(view: &View, needs: &Needs, need: Need) -> bool {
    let has = |flag: Flag| needs.flags.has(flag);
    let any = |is_set: fn(&Settings) -> bool| view.worlds().any(|world| is_set(&world.settings));
    let names = |list: fn(&Blocks) -> &BlockSet| {
        let mut worlds = view.worlds();
        worlds.any(|world| !list(&world.blocks).is_empty())
    };
    match need {
        Need::Shared(topic) => topic.actions().iter().any(|&action| view.asks(action)),
        Need::Movement(topic) => {
            let asks = match topic {
                movement::Topic::Teleport => needs.moves.refuses_teleports,
                _ => needs.moves.refuses_steps,
            };
            let has_effects = needs.flags.meets(&passing::EFFECTS);
            topic.is_needed(asks, needs.moves.follows, has_effects)
        }
        Need::Own(topic) => match topic {
            Topic::Chat => has(SEND_CHAT) || has(RECEIVE_CHAT),
            Topic::ChatLine => {
                (has(CHAT_PREFIX) || has(CHAT_SUFFIX))
                    && view.settings.extra_flags.chat_texts_around_lines
            }
            Topic::Command => needs.flags.meets(&chat::COMMANDS),
            Topic::Respawn => has(SPAWN) || has(RESPAWN_LOCATION),
            Topic::Appear => has(JOIN_LOCATION),
            Topic::Glide => has(GLIDE),
            Topic::Hide => has(HIDE_PLAYERS),
            Topic::Regenerate => {
                has(NATURAL_HEALTH_REGEN) || any(|set| set.default.disable_health_regain)
            }
            Topic::Hunger => has(NATURAL_HUNGER_DRAIN),
            Topic::Experience => has(EXP_DROPS) || needs.takes_experience,
            Topic::Login => any(|set| !set.host_keys.is_empty()),
            Topic::Deop => any(|set| set.security.deop_everyone_on_join),
            Topic::Operator => any(|set| set.security.block_in_game_op_command),
            Topic::Potion => any(|set| !set.gameplay.block_potions.is_empty()),
            Topic::Conduit => any(|set| set.gameplay.disable_conduit_effects),
            Topic::Wear => has(ITEM_DURABILITY) || any(|set| !set.protection.item_durability),
            Topic::Breathe => any(|set| set.auto_no_drowning_group || set.default.pumpkin_scuba),
            Topic::PlayerTramples => any(|set| {
                let all = [&set.crops, &set.turtle_egg, &set.sniffer_egg];
                all.iter().any(|set| set.disable_player_trampling)
            }),
            Topic::CreatureTramples => any(|set| {
                let all = [&set.crops, &set.turtle_egg, &set.sniffer_egg];
                all.iter().any(|set| set.disable_creature_trampling)
            }),
            Topic::Weather => any(|set| weather::is_set(&set.weather)),
            Topic::Strike => any(|set| !set.weather.prevent_lightning_strike_blocks.is_empty()),
            Topic::StrikeFire => any(|set| set.weather.disable_lightning_strike_fire),
            Topic::StruckBeing => any(|set| {
                let set = &set.weather;
                set.disable_pig_zombification || set.disable_villager_witchification
            }),
            Topic::StruckCreeper => any(|set| set.weather.disable_powered_creepers),
            Topic::Hang => names(|blocks| &blocks.hang),
            Topic::Rope => names(|blocks| &blocks.rope),
            Topic::Frameless => names(|blocks| &blocks.frameless),
            Topic::Halt => view.is_halted,
            Topic::LavaSpread => names(|blocks| &blocks.below_lava),
            Topic::SnowFall => names(|blocks| &blocks.below_snow),
            Topic::Safety => view.has_gods || needs.flags.meets(&SAFETY) || any(is_anybody_safe),
            Topic::Joining => any(is_anybody_a_god),
            Topic::Dying => has(KEEP_INVENTORY) || has(KEEP_EXP),
            Topic::Deaths => any(|set| set.player_damage.disable_death_messages),
            Topic::Lightning => view.asks(Action::LightByLightning),
            Topic::Transform => view.asks(Action::Appear(Origin::Nature)),
            Topic::Board => any(|set| set.mobs.block_vehicle_entry),
            Topic::ExitPortal => any(|set| set.mobs.block_enderdragon_portal_creation),
            Topic::Slimes => any(|set| set.mobs.block_above_ground_slimes),
            Topic::DropListed => has(DENY_ITEM_DROPS),
            Topic::PickUpListed => has(DENY_ITEM_PICKUP),
            Topic::UseDisabled => has(DISABLE_COMPLETELY),
            Topic::Throw => has(DISABLE_THROW) || has(DISABLE_COMPLETELY),
            Topic::OpenBench => has(PERMIT_WORKBENCHES),
            Topic::PlaceBench => {
                has(PERMIT_WORKBENCHES) && view.settings.extra_flags.permit_workbenches_also_placing
            }
            Topic::CraftInHand => has(INVENTORY_CRAFT),
            Topic::Blacklist(on) => view.blacklists_ask(on),
        },
    }
}

/// Whether players get god mode by themselves.
const fn is_anybody_a_god(settings: &Settings) -> bool {
    settings.auto_invincible || settings.auto_invincible_group
}

/// Whether a setting keeps harm from players or their wolves.
fn is_anybody_safe(settings: &Settings) -> bool {
    // Mobs are asked about elsewhere, and the messages come afterwards.
    let others = PlayerDamage {
        disable_mob_damage: false,
        disable_death_messages: false,
        ..settings.player_damage.clone()
    };
    settings.mobs.anti_wolf_dumbness
        || others != PlayerDamage::default()
        || is_anybody_a_god(settings)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use soulguard_core::blacklist::{self, Blacklist, On};
    use soulguard_core::flag::Value;
    use soulguard_core::region::{Region, RegionId, Shape};
    use soulguard_core::settings::Physics;
    use soulguard_core::view::{World, WorldKey};
    use soulkit_protect::catalog::{Life, Source};
    use soulkit_protect_server::handler::Topic as Shared;

    use super::*;

    /// Two that any region wakes, two more that a closed world wakes, and others that only a flag
    /// wakes.
    const SOME: [Need; 44] = [
        Need::Shared(handler::Topic::Break),
        Need::Shared(handler::Topic::Place),
        Need::Shared(handler::Topic::PickUp),
        Need::Shared(handler::Topic::Drop),
        Need::Movement(movement::Topic::Step),
        Need::Movement(movement::Topic::Teleport),
        Need::Movement(movement::Topic::Ride),
        Need::Movement(movement::Topic::Steer),
        Need::Movement(movement::Topic::Moved),
        Need::Movement(movement::Topic::Arrive),
        Need::Movement(movement::Topic::Status),
        Need::Own(Topic::Chat),
        Need::Own(Topic::Command),
        Need::Own(Topic::Respawn),
        Need::Own(Topic::Appear),
        Need::Own(Topic::Glide),
        Need::Own(Topic::Regenerate),
        Need::Own(Topic::Hunger),
        Need::Own(Topic::Experience),
        Need::Own(Topic::Login),
        Need::Own(Topic::Deop),
        Need::Own(Topic::Operator),
        Need::Own(Topic::Potion),
        Need::Own(Topic::Conduit),
        Need::Own(Topic::Wear),
        Need::Own(Topic::Breathe),
        Need::Own(Topic::PlayerTramples),
        Need::Own(Topic::CreatureTramples),
        Need::Own(Topic::Weather),
        Need::Own(Topic::Strike),
        Need::Own(Topic::StrikeFire),
        Need::Own(Topic::StruckBeing),
        Need::Own(Topic::StruckCreeper),
        Need::Own(Topic::Hang),
        Need::Own(Topic::Rope),
        Need::Own(Topic::Frameless),
        Need::Own(Topic::Halt),
        Need::Own(Topic::DropListed),
        Need::Own(Topic::PickUpListed),
        Need::Own(Topic::UseDisabled),
        Need::Own(Topic::Throw),
        Need::Own(Topic::OpenBench),
        Need::Own(Topic::PlaceBench),
        Need::Own(Topic::CraftInHand),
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
        assert_eq!(wanted_with("entry", "deny"), "Step Teleport Ride Steer");
        assert_eq!(wanted_with("enderpearl", "deny"), "Teleport");
        assert_eq!(wanted_with("greeting", "Hi"), "Teleport Ride Moved Arrive");
        assert_eq!(wanted_with("heal-delay", "1"), "Teleport Ride Moved Arrive");
        assert_eq!(wanted_with("blocked-cmds", "tp"), "Command");
        assert_eq!(wanted_with("receive-chat", "deny"), "Chat");
        assert_eq!(wanted_with("exp-drops", "deny"), "Experience");
        assert_eq!(wanted_with("item-drop", "deny"), "Drop");
        assert_eq!(wanted_with("teleport-message", "Hi"), "");
        assert_eq!(wanted_with("item-durability", "deny"), "Wear");
        assert_eq!(wanted_with("godmode", "deny"), "Teleport Ride Moved Arrive");
        assert_eq!(wanted_with("villager-trade", "deny"), "");
        assert_eq!(wanted_with("join-location", "1,2,3"), "Appear");
        assert_eq!(wanted_with("respawn-location", "1,2,3"), "Respawn");
        let follows = "Teleport Ride Moved Arrive";
        assert_eq!(wanted_with("teleport-on-exit", "1,2,3"), follows);
        assert_eq!(wanted_with("command-on-entry", "spawn"), follows);
        assert_eq!(wanted_with("play-sounds", "music.game -1"), follows);
        assert_eq!(wanted_with("fly", "deny"), follows);
        let more = |topic| format!("{follows} {topic}");
        assert_eq!(wanted_with("glide", "force"), more("Glide"));
        assert_eq!(wanted_with("blocked-effects", "speed"), more("Status"));
        for flag in ["entry-permission", "entry-min-level"] {
            assert_eq!(wanted_with(flag, "5"), "Step Teleport Ride Steer");
        }
        let all = "Step Teleport Ride Steer Moved Arrive";
        assert_eq!(wanted_with("player-count-limit", "5"), all);
        assert_eq!(wanted_with("deny-item-drops", "stick"), "DropListed");
        assert_eq!(wanted_with("deny-item-pickup", "stick"), "PickUpListed");
        assert_eq!(wanted_with("disable-throw", "egg"), "Throw");
        assert_eq!(
            wanted_with("disable-completely", "mace"),
            more("UseDisabled Throw")
        );
        assert_eq!(wanted_with("permit-workbenches", "all"), "OpenBench");
        assert_eq!(wanted_with("inventory-craft", "deny"), "CraftInHand");
        assert_eq!(wanted_with("chambered-enderpearl", "deny"), follows);
        // Switched off by default.
        assert_eq!(wanted_with("console-command-repeat", "5 say a"), "");
        assert_eq!(wanted_with("hide-players", "true"), "");
    }

    #[test]
    fn a_setting_wakes_only_what_reads_it() {
        let awake = |edit: fn(&mut Settings)| {
            let key = WorldKey {
                index: 0,
                generation: 0,
            };
            let mut world = World::closed(key, "world");
            world.is_open = true;
            edit(Arc::make_mut(&mut world.settings));
            let mut view = View::default();
            view.insert(world);
            let names = wanted(&view).into_iter().map(|need| match need {
                Need::Own(topic) => format!("{topic:?}"),
                other => format!("{other:?}"),
            });
            names.collect::<Vec<_>>().join(" ")
        };
        assert_eq!(awake(|set| set.weather.always_raining = true), "Weather");
        assert_eq!(
            awake(|set| set.weather.disable_powered_creepers = true),
            "StruckCreeper"
        );
        assert_eq!(awake(|set| set.protection.item_durability = false), "Wear");
        assert_eq!(
            awake(|set| set.default.disable_health_regain = true),
            "Regenerate"
        );
        assert_eq!(awake(|set| set.default.pumpkin_scuba = true), "Breathe");
        assert_eq!(
            awake(|set| set.turtle_egg.disable_player_trampling = true),
            "PlayerTramples"
        );
        assert_eq!(
            awake(|set| set.crops.disable_creature_trampling = true),
            "CreatureTramples"
        );
        assert_eq!(
            awake(|set| set.gameplay.block_potions.push("speed".into())),
            "Potion"
        );
        assert_eq!(
            awake(|set| set.security.deop_everyone_on_join = true),
            "Deop"
        );
    }

    #[test]
    fn a_blacklist_wakes_only_what_it_is_about() {
        struct Stone;
        impl Source for Stone {
            fn states(&self) -> impl Iterator<Item = String> {
                ["minecraft:stone".to_owned()].into_iter()
            }
            fn names(&self, _: &str) -> Vec<String> {
                Vec::new()
            }
            fn tag(&self, _: &str, _: &str) -> Option<Vec<String>> {
                None
            }
            fn key(&self, _: &str) -> Option<u32> {
                None
            }
            fn life(&self, _: &str) -> Life {
                Life::Nothing
            }
        }
        let awake = |text: &str, is_whitelist: bool| {
            let key = WorldKey {
                index: 0,
                generation: 0,
            };
            let mut world = World::closed(key, "world");
            world.is_open = true;
            let (sections, _) = blacklist::parse(text);
            let list = Blacklist::new(sections, is_whitelist, &Stone, "").0;
            world.blacklist = Some(Arc::new(list));
            let mut view = View::default();
            view.insert(world);
            let needs = view.needs();
            let topics = On::ALL.into_iter().filter(|&on| {
                let need = Need::Own(Topic::Blacklist(on));
                wants(&view, &needs, need)
            });
            topics.collect::<Vec<_>>()
        };
        let text = "[stone]\non-break=deny\non-use=\non-drop=log\n[moon]\non-place=deny";
        assert_eq!(awake(text, false), [On::Break, On::Drop]);
        assert_eq!(awake(text, true), On::ALL);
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

        let mut settings = Settings::default();
        settings.physics.no_physics_gravel = true;
        let blocks = Blocks::find(&settings, ["minecraft:gravel".to_owned()]).0;
        view.world_mut(key).unwrap().blocks = Arc::new(blocks);
        assert_eq!(wanted(&view), [Need::Own(Topic::Hang)]);

        settings.physics = Physics {
            vine_like_rope_ladders: true,
            ..Physics::default()
        };
        let states = ["minecraft:ladder[facing=north]", "minecraft:nether_portal"];
        let blocks = |settings: &Settings| {
            let states = states.map(str::to_owned);
            Arc::new(Blocks::find(settings, states).0)
        };
        view.world_mut(key).unwrap().blocks = blocks(&settings);
        assert_eq!(wanted(&view), [Need::Own(Topic::Rope)]);
        settings.physics.allow_portal_anywhere = true;
        settings.physics.vine_like_rope_ladders = false;
        view.world_mut(key).unwrap().blocks = blocks(&settings);
        assert_eq!(wanted(&view), [Need::Own(Topic::Frameless)]);
        view.world_mut(key).unwrap().blocks = Arc::default();
        view.is_halted = true;
        assert_eq!(wanted(&view), [Need::Own(Topic::Halt)]);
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
                Need::Own(Topic::ExitPortal),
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
        let mut view = View::default();
        assert!(!wants(&view, &view.needs(), safety));
        view.has_gods = true;
        assert!(wants(&view, &view.needs(), safety));
        let bats = needs(|all| all.mobs.block_creature_spawn = vec!["minecraft:bat".into()]);
        let transform = Need::Own(Topic::Transform);
        assert_eq!(bats, [Need::Shared(Shared::Appear), transform]);
        let boats = needs(|all| all.mobs.block_vehicle_entry = true);
        assert_eq!(boats, [Need::Own(Topic::Board)]);
        let end = needs(|all| all.mobs.block_enderdragon_portal_creation = true);
        assert_eq!(end, [Need::Own(Topic::ExitPortal)]);
    }
}
