//! What a blacklist says about blocks and items: each event is one question, and what it refuses
//! does not happen.

use std::sync::Arc;
use std::time::{Duration, Instant};

use soulguard_core::blacklist::log::with_thing;
use soulguard_core::blacklist::{Answer, Deed, On, Section, Thing};
use soulguard_core::decide::{Identity as _, Why};
use soulguard_core::view::World;
use soulkit::message::Message;
use soulkit::pos::BlockPos;
use soulkit_protect::catalog::Held;
use soulkit_protect::{Action, BlockState, Catalog};
use soulkit_server::sdk::abi::events::{bucket_action, click, interact, menu_flag, slot};
use soulkit_server::sdk::abi::item_stack::EMPTY;
use soulkit_server::sdk::abi::players::equipment_slot;
use soulkit_server::sdk::event::action::ArmorStandManipulate;
use soulkit_server::sdk::event::{
    BlockBreak, BlockDispense, BlockPlace, EntityPickupItem, EquipmentChange, Event as _,
    InteractEvent, InventoryClick, InventoryCreative, ItemRef, PlayerBucket, PlayerDropItem,
    PlayerInteract, PlayerInteractEntity, PlayerPickupArrow,
};
use soulkit_server::sdk::{self, Ctx, ItemStack, Player, Result, Uuid, WorldHandle};
use soulkit_server::{drops, worlds};

use super::{Handlers, Topic};
use crate::journal::{self, Away, Note};
use crate::messages::{self, Told};
use crate::plugin::SoulGuard;
use crate::worlds::key;

pub(super) const MAIN_HAND: &str = "weapon.mainhand";
/// The menu of a player's own inventory. Its first slot is what they craft, the next four are what
/// they craft it from.
pub(super) const OWN_MENU: &str = "minecraft:inventory";
/// A menu with one more slot behind the player's own ones, which only shows something.
const CRAFTER: &str = "minecraft:crafter_3x3";
const CRAFTER_SLOTS: i32 = 9;
/// The slots of the player that every menu ends with.
const OWN_SLOTS: i32 = 36;
/// Armour, by the names of the slots.
const ARMOR: [(u32, &str); 4] = [
    (equipment_slot::FEET, "armor.feet"),
    (equipment_slot::LEGS, "armor.legs"),
    (equipment_slot::CHEST, "armor.chest"),
    (equipment_slot::HEAD, "armor.head"),
];
/// Whoever stands on an item they may not take is told that again after this at the earliest.
const ACQUIRE_AGAIN: Duration = Duration::from_secs(3);

pub(super) fn register(handlers: &mut Handlers<'_>) -> Result<()> {
    handlers.add::<BlockBreak>(Topic::Blacklist(On::Break), |plugin, ctx, event| {
        let at = (event.world(), block(event.pos()));
        let state = Thing::Block(event.state());
        if plugin.is_listed(ctx, On::Break, state, at, Some(event.player())) {
            event.cancel();
        }
    })?;
    handlers.add::<BlockBreak>(Topic::Blacklist(On::DestroyWith), |plugin, ctx, event| {
        if !plugin.asks(event.world(), On::DestroyWith) {
            return;
        }
        let at = (event.world(), block(event.pos()));
        if let Ok(tool) = ctx.entity(event.player()).slot(MAIN_HAND)
            && !tool.is_empty()
            && let Ok(kind) = tool.kind()
            && plugin.is_listed(
                ctx,
                On::DestroyWith,
                Thing::Item(kind.raw()),
                at,
                Some(event.player()),
            )
        {
            event.cancel();
        }
    })?;
    handlers.add::<BlockPlace>(Topic::Blacklist(On::Place), |plugin, ctx, event| {
        let at = (event.world(), block(event.pos()));
        let state = Thing::Block(event.state());
        if plugin.is_listed(ctx, On::Place, state, at, Some(event.player())) {
            event.cancel();
        }
    })?;
    handlers.add::<PlayerBucket>(Topic::Blacklist(On::Place), |plugin, ctx, event| {
        if event.action() == bucket_action::FILL || !plugin.asks(event.world(), On::Place) {
            return;
        }
        let at = (event.world(), block(event.pos()));
        let bucket = event.bucket().kind();
        let held = bucket.map(|kind| plugin.known.kept().catalog().held(kind.raw()));
        let fluid = if held.is_ok_and(|held| held == Held::Lava) {
            "minecraft:lava"
        } else {
            "minecraft:water"
        };
        if let Ok(fluid) = sdk::BlockState::parse(fluid)
            && plugin.is_listed(
                ctx,
                On::Place,
                Thing::Block(fluid.0),
                at,
                Some(event.player()),
            )
        {
            event.cancel();
        }
    })?;
    handlers.add::<PlayerInteract>(Topic::Blacklist(On::Interact), |plugin, ctx, event| {
        if event.action() != interact::USE_ON_BLOCK || event.refuses_block() {
            return;
        }
        let at = (event.world(), block(event.pos()));
        let state = Thing::Block(event.state());
        if plugin.is_listed(ctx, On::Interact, state, at, Some(event.player())) {
            event.cancel();
        }
    })?;
    handlers.add::<PlayerInteract>(Topic::Blacklist(On::Use), |plugin, ctx, event| {
        let is_use = matches!(event.action(), interact::USE_ITEM | interact::USE_ON_BLOCK);
        if is_use
            && !event.refuses_block()
            && plugin.asks(event.world(), On::Use)
            && !uses_block(&plugin.known.kept().catalog(), ctx, event)
            && plugin.is_item_listed(ctx, On::Use, event.item(), event.player())
        {
            event.cancel();
        }
    })?;
    handlers.add::<PlayerInteractEntity>(Topic::Blacklist(On::Use), |plugin, ctx, event| {
        if plugin.is_item_listed(ctx, On::Use, event.item(), event.player()) {
            event.cancel();
        }
    })?;
    handlers.add::<PlayerDropItem>(Topic::Blacklist(On::Drop), |plugin, ctx, event| {
        if plugin.is_item_listed(ctx, On::Drop, event.item(), event.player()) {
            drops::refuse(ctx, event);
        }
    })?;
    handlers.add::<BlockDispense>(Topic::Blacklist(On::Dispense), |plugin, ctx, event| {
        let at = (event.world(), block(event.pos()));
        if let Some(item) = kind(event.item())
            && plugin.is_listed(ctx, On::Dispense, item, at, None)
        {
            event.cancel();
        }
    })?;
    acquiring(handlers)?;
    handlers.add::<EquipmentChange>(Topic::Blacklist(On::Equip), |plugin, ctx, event| {
        let being = event.entity();
        if !plugin.known.kept().players.is_online(being.to_u128()) {
            return;
        }
        for change in event.changes() {
            let armor = ARMOR.iter().find(|(slot, _)| *slot == change.slot);
            if let Some((_, slot)) = armor {
                equip(plugin, ctx, being, slot);
            }
        }
    })
}

/// How an item comes into an inventory. What is there already is left alone.
fn acquiring(handlers: &mut Handlers<'_>) -> Result<()> {
    const ACQUIRE: Topic = Topic::Blacklist(On::Acquire);
    // It comes again each tick as long as somebody stands on a refused item.
    handlers.add::<EntityPickupItem>(ACQUIRE, |plugin, ctx, event| {
        let being = event.entity();
        if plugin.known.kept().players.is_online(being.to_u128())
            && plugin.is_item_listed(ctx, On::Acquire, event.item(), being)
        {
            event.cancel();
        }
    })?;
    handlers.add::<PlayerPickupArrow>(ACQUIRE, |plugin, ctx, event| {
        if plugin.is_item_listed(ctx, On::Acquire, event.item(), event.player()) {
            event.cancel();
        }
    })?;
    handlers.add::<ArmorStandManipulate>(ACQUIRE, |plugin, ctx, event| {
        if plugin.is_item_listed(ctx, On::Acquire, event.other_item(), event.entity()) {
            event.cancel();
        }
    })?;
    handlers.add::<InventoryCreative>(ACQUIRE, |plugin, ctx, event| {
        if plugin.is_item_listed(ctx, On::Acquire, event.item(), event.player()) {
            event.cancel();
        }
    })?;
    handlers.add::<InventoryClick>(ACQUIRE, |plugin, ctx, event| {
        // What a plugin shows in its menus is not there to be taken.
        if event.flags() & menu_flag::PLUGIN != 0 {
            return;
        }
        let size = || {
            ctx.player(event.player())
                .menu()
                .size()
                .ok()?
                .try_into()
                .ok()
        };
        let is_foreign = || is_foreign(event.menu_type(), event.slot(), size);
        let (item, cursor) = (kind(event.item()), kind(event.cursor()));
        let taken = match event.click() {
            // The same onto the same puts it down.
            click::PICKUP if item != cursor && is_foreign() => event.item(),
            click::QUICK_MOVE | click::SWAP if is_foreign() => event.item(),
            click::CLONE => event.item(),
            click::PICKUP_ALL => event.cursor(),
            _ => return,
        };
        if plugin.is_item_listed(ctx, On::Acquire, taken, event.player()) {
            event.cancel();
        }
    })
}

/// Whether a slot of a menu is none of the player's own. `size` is the number of its slots.
fn is_foreign(menu: &str, clicked: i32, size: impl FnOnce() -> Option<i32>) -> bool {
    if clicked == slot::OUTSIDE || clicked < 0 {
        return false;
    }
    match menu {
        OWN_MENU => clicked == 0,
        CRAFTER => clicked < CRAFTER_SLOTS,
        _ => size().is_some_and(|size| clicked < size - OWN_SLOTS),
    }
}

const fn block(at: sdk::BlockPos) -> BlockPos {
    BlockPos::new(at.x, at.y, at.z)
}

/// The type of an item; `None` for nothing.
pub(super) fn kind(item: ItemRef<'_>) -> Option<Thing> {
    if item.is_empty() {
        return None;
    }
    item.kind().ok().map(|kind| Thing::Item(kind.raw()))
}

/// Whether a click opens or switches the block instead of using the item.
pub fn uses_block(catalog: &Catalog, ctx: &Ctx<'_>, event: &InteractEvent<'_>) -> bool {
    if event.action() != interact::USE_ON_BLOCK {
        return false;
    }
    let sneaks = || ctx.entity(event.player()).sneaking().unwrap_or(false);
    let action = catalog.clicked(BlockState(event.state()), Held::Other, sneaks);
    matches!(
        action,
        Some(
            Action::Operate
                | Action::OpenContainer
                | Action::UseWorkstation
                | Action::OpenEnderChest
                | Action::UseAnvil
                | Action::AdjustBlock
                | Action::Sleep
                | Action::EditSign
        )
    )
}

/// Puts armour somebody may not wear back into their inventory.
fn equip(plugin: &SoulGuard, ctx: &Ctx<'_>, player: Uuid, slot: &str) {
    let wearer = ctx.entity(player);
    let Ok(armor) = wearer.slot(slot) else {
        return;
    };
    let (Ok(kind), Ok(at)) = (armor.kind(), wearer.location()) else {
        return;
    };
    let item = Thing::Item(kind.raw());
    let place = (at.world, worlds::block(at.pos));
    if armor.is_empty() || !plugin.is_listed(ctx, On::Equip, item, place, Some(player)) {
        return;
    }
    if wearer
        .set_slot(slot, &ItemStack::from_handle(EMPTY))
        .is_ok()
        && ctx.player(player).give(&armor).is_err()
    {
        // Rather worn than lost.
        let _ = wearer.set_slot(slot, &armor);
    }
}

impl SoulGuard {
    /// Whether the blacklist of a world is about an event at all.
    fn asks(&self, world: WorldHandle, on: On) -> bool {
        let asks = |world: &World| world.blacklist.as_ref().is_some_and(|list| list.asks(on));
        self.worlds.with(key(world), asks).unwrap_or(false)
    }

    /// The same as [`Self::is_listed`] for an item, where the player is.
    fn is_item_listed(&self, ctx: &Ctx<'_>, on: On, item: ItemRef<'_>, player: Uuid) -> bool {
        let Some(item) = kind(item) else {
            return false;
        };
        let at = ctx.entity(player).location();
        at.is_ok_and(|at| {
            let place = (at.world, worlds::block(at.pos));
            self.is_listed(ctx, on, item, place, Some(player))
        })
    }

    /// Asks the blacklist of a world and does what it says. Answers whether it is refused.
    fn is_listed(
        &self,
        ctx: &Ctx<'_>,
        on: On,
        thing: Thing,
        (world, place): (WorldHandle, BlockPos),
        player: Option<Uuid>,
    ) -> bool {
        let ask = |world: &World| {
            let list = world.blacklist.as_ref()?;
            let is_ignored =
                |section: &Section| player.is_some_and(|player| self.is_ignored(player, section));
            let answer = list.ask(on, thing, is_ignored)?;
            self.answer(ctx, on, world, place, player, &answer);
            Some(answer.is_refused)
        };
        self.worlds.with(key(world), ask).flatten().unwrap_or(false)
    }

    /// Whether a section is not about a player.
    fn is_ignored(&self, player: Uuid, section: &Section) -> bool {
        let id = player.to_u128();
        let mut groups = section.ignored_groups.iter();
        if groups.any(|group| self.known.is_in_group(id, group)) {
            return true;
        }
        let player = Player::new(player);
        let mut permissions = section.ignored_permissions.iter();
        permissions.any(|node| player.has_permission(node).unwrap_or(false))
    }

    fn answer(
        &self,
        ctx: &Ctx<'_>,
        on: On,
        world: &World,
        place: BlockPos,
        player: Option<Uuid>,
        answer: &Answer<'_>,
    ) {
        let deeds = answer.deeds;
        let online = player.and_then(|player| self.known.kept().players.get(player.to_u128()));
        if deeds.has(Deed::Log) || deeds.has(Deed::Notify) {
            let who = player.zip(online.as_ref());
            self.journal.note(Note {
                on,
                thing: answer.thing,
                player: who.map(|(player, online)| (player.to_u128(), online.name().to_owned())),
                world: Arc::clone(&world.name),
                place,
                is_refused: answer.is_refused,
                deeds,
                comment: answer.comment.map(str::to_owned),
                settings: Arc::clone(&world.settings),
            });
        }
        // The rest needs somebody to happen to.
        let (Some(player), Some(online)) = (player, online) else {
            return;
        };
        let told = Told {
            texts: self.kit.texts(),
            known: &self.known,
            ctx,
            player: player.to_u128(),
            world: &world.name,
        };
        let text = || match answer.message {
            Some(message) => {
                let message = with_thing(message, &journal::name(answer.thing));
                Message::markup(told.fill(&message, None))
            }
            None => messages::ours(
                Message::new(refusal(on, answer.is_refused)).arg(journal::name(answer.thing)),
            ),
        };
        // Nobody knows by themselves that something is missing in a whitelist.
        let is_unlisted = answer.is_refused && deeds.is_empty();
        if deeds.has(Deed::Tell) || is_unlisted {
            let refusals = &world.settings.refusals;
            let mut after = Duration::from_millis(refusals.repeat_after_ms.into());
            if on == On::Acquire {
                after = after.max(ACQUIRE_AGAIN);
            }
            let is_told = online.is_told(Instant::now(), Why::Setting, |last| {
                last.is_none_or(|last| last.ago >= after)
            });
            if is_told {
                told.show(refusals.show, &text());
            }
        }
        let is_banned = deeds.has(Deed::Ban);
        if deeds.has(Deed::Kick) || is_banned {
            self.journal.send_away(Away {
                player: player.to_u128(),
                why: text(),
                is_banned,
            });
        }
    }
}

/// What somebody is told if the list has no text of its own.
const fn refusal(on: On, is_refused: bool) -> &'static str {
    if !is_refused {
        return "listed.told.noted";
    }
    match on {
        On::Break => "listed.told.break",
        On::DestroyWith => "listed.told.destroy-with",
        On::Place => "listed.told.place",
        On::Use | On::Interact | On::Dispense => "listed.told.use",
        On::Drop => "listed.told.drop",
        On::Acquire => "listed.told.acquire",
        On::Equip => "listed.told.equip",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_slots_of_others_are_foreign() {
        let foreign = |menu, size, clicked: &[i32]| {
            let is_it = |slot: &&i32| is_foreign(menu, **slot, || Some(size));
            clicked.iter().filter(is_it).copied().collect::<Vec<_>>()
        };
        let slots = [slot::OUTSIDE, -1, 0, 1, 8, 9, 26, 27, 45, 62];
        assert_eq!(
            foreign("minecraft:generic_9x3", 63, &slots),
            [0, 1, 8, 9, 26]
        );
        assert_eq!(foreign(OWN_MENU, 46, &slots), [0]);
        assert_eq!(foreign(CRAFTER, 46, &slots), [0, 1, 8]);
        assert!(!is_foreign("minecraft:anvil", 0, || None));
    }
}
