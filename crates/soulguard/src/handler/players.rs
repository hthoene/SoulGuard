//! What does not hurt players: with god mode, in regions, and by the settings of a world.

use std::collections::HashMap;

use soulguard_core::decide::{Acting, Here};
use soulguard_core::flag::{self, State};
use soulguard_core::rule::movement;
use soulguard_core::settings::Settings;
use soulguard_core::view::World;
use soulkit::pos::BlockPos;
use soulkit_protect::Subject;
use soulkit_protect_server::Protects as _;
use soulkit_protect_server::handler::is_stab;
use soulkit_protect_server::movement::{self as way, Place, Step, Way};
use soulkit_server::sdk::abi::blocks::heightmap;
use soulkit_server::sdk::event::{
    CombustEvent, EntityCombust, EntityDamage, EntityDamageEvent, Event as _, PlayerAttackEntity,
    PlayerDeath, PlayerJoin,
};
use soulkit_server::sdk::{Ctx, Key, Location, Player, Result, Text, Uuid, Vec3, raw};
use soulkit_server::worlds;

use super::{Handlers, Topic};
use crate::deeds;
use crate::plugin::SoulGuard;
use crate::worlds::key;

const WOLF: &str = "minecraft:wolf";
/// Gets god mode on joining, with `auto-invincible`.
const AUTO: &str = "soulguard.auto-invincible";
/// The group that gets it, with `auto-invincible-group`.
const GROUP: &str = "wg-invincible";

/// Why somebody is hurt, as far as settings tell it apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cause {
    Fall,
    Lava,
    Fire,
    Lightning,
    Drowning,
    Suffocation,
    Contact,
    Void,
}

/// The game's kinds of damage. Explosions are known to the shared catalog, and mobs to the
/// question about them.
const CAUSES: &[(Cause, &[&str])] = &[
    (Cause::Fall, &["fall", "fly_into_wall"]),
    (Cause::Lava, &["lava"]),
    (
        Cause::Fire,
        &["in_fire", "on_fire", "campfire", "hot_floor"],
    ),
    (Cause::Lightning, &["lightning_bolt"]),
    (Cause::Drowning, &["drown"]),
    (Cause::Suffocation, &["in_wall"]),
    (
        Cause::Contact,
        &["cactus", "sweet_berry_bush", "stalagmite"],
    ),
    (Cause::Void, &["out_of_world"]),
];

/// The server's numbers for the kinds of damage, read once.
#[derive(Debug)]
pub struct Causes {
    causes: HashMap<u32, Cause>,
    wolf: Option<u32>,
}

impl Causes {
    /// Asks the server for the numbers.
    pub fn read() -> Self {
        let number = |name: &str| Key::of(&format!("minecraft:{name}")).ok().map(Key::raw);
        let causes = CAUSES.iter().flat_map(|(cause, names)| {
            let numbers = names.iter().filter_map(move |name| number(name));
            numbers.map(|number| (number, *cause))
        });
        Self {
            causes: causes.collect(),
            wolf: Key::of(WOLF).ok().map(Key::raw),
        }
    }
}

pub(super) fn register(handlers: &mut Handlers<'_>) -> Result<()> {
    handlers.add::<EntityDamage>(Topic::Safety, damage)?;
    handlers.add::<EntityCombust>(Topic::Safety, ignite)?;
    // It would push them and throw them off their mount all the same.
    handlers.add::<PlayerAttackEntity>(Topic::Safety, |plugin, ctx, event| {
        if is_stab(event) && is_safe(plugin, ctx, event.entity()) {
            event.cancel();
        }
    })?;
    handlers.add::<PlayerJoin>(Topic::Joining, |plugin, _, event| {
        join(plugin, event.player());
    })?;
    handlers.add::<PlayerDeath>(Topic::Deaths, |plugin, _, event| {
        let is_quiet = |world: &World| world.settings.player_damage.disable_death_messages;
        if plugin.worlds.with(key(event.world()), is_quiet) == Some(true) {
            event.set_message(&Text::from(""));
        }
    })
}

/// Whether somebody cannot be hurt, and whether a region says so.
struct Safe {
    is_safe: bool,
    by_region: bool,
}

/// What `invincible` and `godmode` say there, and god mode.
fn safety(plugin: &SoulGuard, world: &World, player: u128, at: BlockPos) -> Safe {
    let online = plugin.known.kept().players.get(player);
    let is_god = online.is_some_and(|online| online.own.is_god());
    let acting = Acting::new(Subject::Player(player), world, &plugin.known);
    let flag = movement::safety(&Here::new(world, at), &acting);
    let by_region = flag == Some(State::Allow);
    Safe {
        is_safe: by_region || is_god && (flag.is_none() || deeds::keeps_god(player)),
        by_region,
    }
}

fn damage(plugin: &SoulGuard, ctx: &Ctx<'_>, event: &mut EntityDamageEvent<'_>) {
    let damage = event.damage_type();
    let cause = plugin.causes.causes.get(&damage).copied();
    let victim = event.entity();
    let player = victim.to_u128();
    if !plugin.known.kept().players.is_online(player) {
        if plugin.causes.wolf == Some(event.kind()) && is_dumb(plugin, ctx, event, cause) {
            event.cancel();
        }
        return;
    }
    let Ok(place) = ctx.entity(victim).location() else {
        return;
    };
    let at = worlds::block(place.pos);
    // For longer than a question, because the server is asked meanwhile.
    let view = plugin.worlds.view();
    let Some(world) = view.world(key(event.world())) else {
        return;
    };
    let settings = &world.settings;
    let safe = safety(plugin, world, player, at);
    let is_blast = || plugin.kept().catalog().is_blast(damage);
    let spares = || {
        let flag = match cause {
            Some(Cause::Fall) => flag::FALL_DAMAGE,
            Some(Cause::Lightning) => flag::LIGHTNING_DAMAGE,
            _ => return false,
        };
        let acting = Acting::new(Subject::Player(player), world, &plugin.known);
        !Here::new(world, at).allows(flag, &acting)
    };
    if safe.is_safe
        || cause.is_some_and(|cause| is_off(settings, cause))
        || settings.player_damage.disable_explosion_damage && is_blast()
        || spares()
    {
        event.cancel();
    }
    if safe.by_region && settings.regions.invincibility_removes_mobs {
        remove_mob(plugin, ctx, event.attacker());
    }
    if let Some(cause) = cause
        && rescue(plugin, ctx, world, (player, &place), cause)
    {
        event.cancel();
    }
}

/// Whether a setting says that this hurts no player.
const fn is_off(settings: &Settings, cause: Cause) -> bool {
    let off = &settings.player_damage;
    match cause {
        Cause::Fall => off.disable_fall_damage,
        Cause::Lava => off.disable_lava_damage,
        Cause::Fire => off.disable_fire_damage,
        Cause::Lightning => off.disable_lightning_damage,
        Cause::Drowning => off.disable_drowning_damage,
        Cause::Suffocation => off.disable_suffocation_damage,
        Cause::Contact => off.disable_contact_damage,
        Cause::Void => off.disable_void_damage,
    }
}

/// Whether it is a tame wolf that has run into something.
fn is_dumb(
    plugin: &SoulGuard,
    ctx: &Ctx<'_>,
    event: &EntityDamageEvent<'_>,
    cause: Option<Cause>,
) -> bool {
    let is_dumbness = matches!(
        cause,
        Some(Cause::Fall | Cause::Lava | Cause::Fire | Cause::Suffocation | Cause::Contact)
    );
    let is_spared = |world: &World| world.settings.mobs.anti_wolf_dumbness;
    is_dumbness
        && plugin.worlds.with(key(event.world()), is_spared) == Some(true)
        && ctx.entity(event.entity()).tamed().unwrap_or(false)
}

fn remove_mob(plugin: &SoulGuard, ctx: &Ctx<'_>, attacker: Uuid) {
    let mob = ctx.entity(attacker);
    let Ok(kind) = mob.kind() else {
        return;
    };
    let harm = plugin.kept().catalog().harm(kind.raw());
    if harm.is_alive() && !mob.tamed().unwrap_or(false) {
        // Fails only when it has gone already.
        let _ = mob.remove();
    }
}

/// Takes somebody out of a wall or the void, if a setting says so and they may enter there.
fn rescue(
    plugin: &SoulGuard,
    ctx: &Ctx<'_>,
    world: &World,
    (player, place): (u128, &Location),
    cause: Cause,
) -> bool {
    let settings = &world.settings.player_damage;
    let at = worlds::block(place.pos);
    let to = match cause {
        Cause::Suffocation if settings.teleport_on_suffocation => free_above(ctx, place, at),
        Cause::Void if settings.teleport_on_void_falling => {
            let spawn = || ctx.world(place.world).spawn_point().ok();
            highest(ctx, place, at).or_else(spawn)
        }
        _ => return false,
    };
    let Some(to) = to else {
        return false;
    };
    let acting = Acting::new(Subject::Player(player), world, &plugin.known);
    let there = Here::new(world, worlds::block(to.pos));
    let place_of = |at: &Location| Place {
        world: at.world,
        block: worlds::block(at.pos),
    };
    let step = Step {
        from: Some(place_of(place)),
        to: place_of(&to),
        way: Way::Teleport(way::Cause::Plugin),
    };
    if !there.allows(flag::ENTRY, &acting) || plugin.movement.admits(ctx, player, &step).is_err() {
        return false;
    }
    let uuid = Uuid::from_u128(player);
    if Player::new(uuid).move_to(&to).is_err() {
        return false;
    }
    if cause == Cause::Void && settings.reset_fall_on_void_teleport {
        // Fails only when they have left meanwhile.
        let _ = ctx.entity(uuid).set_fall_distance(0.0);
    }
    true
}

/// The place in the middle of this block, looking the same way.
fn standing(place: &Location, at: BlockPos) -> Location {
    let pos = Vec3 {
        x: f64::from(at.x) + 0.5,
        y: f64::from(at.y),
        z: f64::from(at.z) + 0.5,
    };
    Location { pos, ..*place }
}

/// Whether nothing is in the way in this block. In doubt something is.
fn is_free(ctx: &Ctx<'_>, place: &Location, at: BlockPos) -> bool {
    let pos = worlds::sdk_block(at);
    let Ok(state) = ctx.world(place.world).block(pos) else {
        return false;
    };
    let mut is_free = true;
    let shape = raw::blocks::state_shape(state.0, pos, &mut |_| is_free = false);
    let text = raw::blocks::state_text(state.0).unwrap_or_default();
    shape.is_ok()
        && is_free
        && !["minecraft:lava", "minecraft:fire"]
            .iter()
            .any(|bad| text.starts_with(bad))
}

/// The nearest place above with room for somebody.
fn free_above(ctx: &Ctx<'_>, place: &Location, at: BlockPos) -> Option<Location> {
    /// So far is looked at most; no wall is higher.
    const FAR: i32 = 384;
    let above = (1..FAR).map(|up| at.offset([0, up, 0]));
    let mut free = above.map(|at| (at, is_free(ctx, place, at)));
    let mut below = false;
    let head = free.find(|&(_, is_free)| std::mem::replace(&mut below, is_free) && is_free);
    head.map(|(head, _)| standing(place, head.offset([0, -1, 0])))
}

/// The top of the column somebody has fallen out of.
fn highest(ctx: &Ctx<'_>, place: &Location, at: BlockPos) -> Option<Location> {
    let mut heights = [i32::MIN; 256];
    let (x, z) = (at.x >> 4, at.z >> 4);
    raw::blocks::heights(ctx, place.world, x, z, heightmap::OCEAN_FLOOR, &mut heights).ok()?;
    let column = (at.z & 15) * 16 + (at.x & 15);
    let height = *heights.get(usize::try_from(column).ok()?)?;
    let top = BlockPos::new(at.x, height, at.z);
    let is_ground = !is_free(ctx, place, top.offset([0, -1, 0]));
    let has_room = [0, 1]
        .iter()
        .all(|&up| is_free(ctx, place, top.offset([0, up, 0])));
    (height > at.y && is_ground && has_room).then(|| standing(place, top))
}

fn ignite(plugin: &SoulGuard, ctx: &Ctx<'_>, event: &mut CombustEvent<'_>) {
    if is_safe(plugin, ctx, event.entity()) {
        event.cancel();
    }
}

/// Whether this is a player who cannot be hurt where they are.
fn is_safe(plugin: &SoulGuard, ctx: &Ctx<'_>, being: Uuid) -> bool {
    let player = being.to_u128();
    if !plugin.known.kept().players.is_online(player) {
        return false;
    }
    let Ok(place) = ctx.entity(being).location() else {
        return false;
    };
    let view = plugin.worlds.view();
    let world = view.world(key(place.world));
    world.is_some_and(|world| safety(plugin, world, player, worlds::block(place.pos)).is_safe)
}

/// God mode for those who get it by themselves.
fn join(plugin: &SoulGuard, player: Uuid) {
    let view = plugin.worlds.view();
    // Both settings hold for the whole server, so any world says it.
    let Some(settings) = view.worlds().next().map(|world| &world.settings) else {
        return;
    };
    let id = player.to_u128();
    let has_permission = || Player::new(player).has_permission(AUTO).unwrap_or(false);
    let is_member = || {
        use soulguard_core::decide::Identity as _;
        plugin.known.is_in_group(id, GROUP)
    };
    if (settings.auto_invincible && has_permission()
        || settings.auto_invincible_group && is_member())
        && let Some(online) = plugin.known.kept().players.get(id)
    {
        online.own.set_god(true);
        deeds::count_gods(&plugin.bypass, None);
    }
}
