//! Potions the setting `gameplay.block-potions` forbids. Drinking is decided at the end, throwing
//! and shooting when they begin, so nobody loses one.

use std::time::{Duration, Instant};

use soulguard_core::decide::Why;
use soulguard_core::rule::potions;
use soulguard_core::settings::Settings;
use soulguard_core::view::World;
use soulkit::message::Message;
use soulkit_server::sdk::abi::events::interact;
use soulkit_server::sdk::abi::hand;
use soulkit_server::sdk::event::{
    BlockDispense, EntityShootBow, Event as _, PlayerInteract, PlayerItemConsume,
};
use soulkit_server::sdk::{Ctx, ItemStack, Key, Result, Uuid};

use super::{Handlers, Topic};
use crate::messages::{self, Told};
use crate::plugin::SoulGuard;
use crate::worlds::key;

/// Whoever has it may use them all the same.
const NODE: &str = "soulguard.override.potions";
const HANDS: [&str; 2] = ["weapon.mainhand", "weapon.offhand"];
const THROWN: [&str; 2] = ["minecraft:splash_potion", "minecraft:lingering_potion"];

pub(super) fn register(handlers: &mut Handlers<'_>) -> Result<()> {
    handlers.add::<PlayerItemConsume>(Topic::Potion, |plugin, ctx, event| {
        if let Ok(item) = event.item().to_owned()
            && stops(plugin, ctx, event.player(), &item, event.hand())
        {
            event.cancel();
        }
    })?;
    handlers.add::<PlayerInteract>(Topic::Potion, |plugin, ctx, event| {
        if event.action() == interact::USE_ITEM
            && let Ok(item) = event.item().to_owned()
            && is_thrown(&item)
            && stops(plugin, ctx, event.player(), &item, event.hand())
        {
            event.cancel();
        }
    })?;
    handlers.add::<EntityShootBow>(Topic::Potion, |plugin, ctx, event| {
        let shooter = event.shooter();
        if plugin.known.kept().players.is_online(shooter.to_u128())
            && let Ok(arrow) = event.consumable().to_owned()
            && stops(plugin, ctx, shooter, &arrow, event.hand())
        {
            event.cancel();
        }
    })?;
    handlers.add::<BlockDispense>(Topic::Potion, |plugin, _, event| {
        let world = key(event.world());
        if let Ok(item) = event.item().to_owned()
            && plugin
                .worlds
                .with(world, |world| is_blocked(&world.settings, &item))
                == Some(true)
        {
            event.cancel();
        }
    })
}

fn is_thrown(item: &ItemStack) -> bool {
    let name = item.kind().and_then(Key::name);
    name.is_ok_and(|name| THROWN.contains(&&*name))
}

/// Whether it has one of the effects nobody may use.
fn is_blocked(settings: &Settings, item: &ItemStack) -> bool {
    let effects = &settings.gameplay.block_potions;
    if effects.is_empty() {
        return false;
    }
    let contents = item.component("minecraft:potion_contents");
    contents.is_ok_and(|contents| potions::has_any(&contents, effects))
}

/// Whether the player may not use it. If so, they are told.
fn stops(plugin: &SoulGuard, ctx: &Ctx<'_>, player: Uuid, item: &ItemStack, used: u32) -> bool {
    let user = ctx.entity(player);
    let Ok(at) = user.location() else {
        return false;
    };
    let view = plugin.worlds.view();
    let Some(world) = view.world(key(at.world)) else {
        return false;
    };
    let settings = &world.settings;
    let has_other = || {
        let other = HANDS[usize::from(used == hand::MAIN)];
        let is_same = |other: &ItemStack| {
            let kinds = other.kind().ok().zip(item.kind().ok());
            kinds.is_some_and(|(other, own)| other == own)
        };
        settings.gameplay.block_potions_overly_reliably
            && user
                .slot(other)
                .is_ok_and(|other| is_same(&other) && is_blocked(settings, &other))
    };
    if !is_blocked(settings, item) && !has_other() {
        return false;
    }
    let id = player.to_u128();
    if plugin.bypass.may(id, NODE) {
        return false;
    }
    tell(plugin, ctx, world, id);
    true
}

fn tell(plugin: &SoulGuard, ctx: &Ctx<'_>, world: &World, player: u128) {
    let refusals = &world.settings.refusals;
    let after = Duration::from_millis(refusals.repeat_after_ms.into());
    let Some(online) = plugin.known.kept().players.get(player) else {
        return;
    };
    if online.is_told(Instant::now(), Why::Setting, |last| {
        last.is_none_or(|last| last.ago >= after)
    }) {
        let told = Told {
            texts: plugin.kit.texts(),
            known: &plugin.known,
            ctx,
            player,
            world: &world.name,
        };
        let what = Message::new("refused.what.potion");
        let line = messages::ours(Message::new("refused.setting").arg(what));
        told.show(refusals.show, &line);
    }
}
