//! Items and workstations the lists of extra flags forbid: dropping, picking up, using and
//! throwing, the menus, and crafting in the inventory. Everything is refused before the game takes
//! or gives an item, so none is lost.

use std::time::{Duration, Instant};

use soulguard_core::blacklist::Thing;
use soulguard_core::decide::{Acting, Why};
use soulguard_core::flag::{
    DENY_ITEM_DROPS, DENY_ITEM_PICKUP, DISABLE_COMPLETELY, DISABLE_THROW, Flag, FlagSet,
    INVENTORY_CRAFT, PERMIT_WORKBENCHES,
};
use soulguard_core::rule::items::is_listed;
use soulguard_core::rule::movement::At;
use soulguard_core::settings::ExtraFlags;
use soulguard_core::types::{Bench, Types};
use soulkit_protect::BlockState;
use soulkit_server::drops;
use soulkit_server::sdk::abi::entities::item_use_end;
use soulkit_server::sdk::abi::events::{interact, menu_flag};
use soulkit_server::sdk::abi::hand;
use soulkit_server::sdk::event::action::PiercingAttack;
use soulkit_server::sdk::event::{
    BlockPlace, EntityPickupItem, EntityResurrect, Event as _, InventoryClick, InventoryOpen,
    ItemRef, PlayerAttackEntity, PlayerDropItem, PlayerInteract, PlayerLaunchProjectile,
    PlayerPickupArrow,
};
use soulkit_server::sdk::{Ctx, ItemStack, Location, Player, Result, Uuid, Vec3, debug};

use super::blacklist::{MAIN_HAND, OWN_MENU, kind};
use super::{Handlers, Topic, uses_block};
use crate::movement::Movement;
use crate::plugin::SoulGuard;

const OFF_HAND: &str = "weapon.offhand";
/// The menu of an ender chest is that of any chest, but for its title.
const CHEST: &str = "minecraft:generic_9x3";
const ENDER_CHEST: &str = "\"container.enderchest\"";
/// What makes a totem one.
const SAVES: &str = "minecraft:death_protection";
/// The flags that stop using an item on the way.
const USES: FlagSet = FlagSet::of(&[DISABLE_COMPLETELY]);
/// The slot of the own menu for what is crafted there.
const RESULT: i32 = 0;

pub(super) fn register(handlers: &mut Handlers<'_>) -> Result<()> {
    handlers.add::<PlayerDropItem>(Topic::DropListed, |plugin, ctx, event| {
        let what = Some("refused.what.drop");
        if plugin.forbids(ctx, event.player(), DENY_ITEM_DROPS, event.item(), what) {
            drops::refuse(ctx, event);
        }
    })?;
    // It comes again each tick as long as somebody stands there, so nothing is said.
    handlers.add::<EntityPickupItem>(Topic::PickUpListed, |plugin, ctx, event| {
        let being = event.entity();
        if plugin.known.kept().players.is_online(being.to_u128())
            && plugin.forbids(ctx, being, DENY_ITEM_PICKUP, event.item(), None)
        {
            event.cancel();
        }
    })?;
    handlers.add::<PlayerPickupArrow>(Topic::PickUpListed, |plugin, ctx, event| {
        if plugin.forbids(ctx, event.player(), DENY_ITEM_PICKUP, event.item(), None) {
            event.cancel();
        }
    })?;
    using(handlers)?;
    handlers.add::<InventoryOpen>(Topic::OpenBench, |plugin, ctx, event| {
        if event.flags() & menu_flag::PLUGIN != 0 {
            return;
        }
        let kind = event.menu_type();
        let is_ender = kind == CHEST && event.title().contains(ENDER_CHEST);
        let bench = Bench::of_menu(kind).or(is_ender.then_some(Bench::Ender));
        let (Some(bench), Ok(mut at)) = (bench, ctx.entity(event.player()).location()) else {
            return;
        };
        if event.has_pos() {
            at.pos = corner(event.pos());
        }
        let what = if bench == Bench::Ender {
            "refused.what.ender-chest"
        } else {
            "refused.what.workbench"
        };
        let has = |types: &Types, set: &ExtraFlags| {
            types.has_bench(bench, set.permit_all_includes_enderchest)
        };
        if plugin.is_forbidden(
            ctx,
            &at,
            event.player(),
            PERMIT_WORKBENCHES,
            Some(what),
            has,
        ) {
            event.cancel();
        }
    })?;
    handlers.add::<BlockPlace>(Topic::PlaceBench, |plugin, ctx, event| {
        let Ok(mut at) = ctx.entity(event.player()).location() else {
            return;
        };
        (at.world, at.pos) = (event.world(), corner(event.pos()));
        let state = BlockState(event.state());
        let what = Some("refused.what.place");
        let has = |types: &Types, set: &ExtraFlags| {
            set.permit_workbenches_also_placing
                && types.has_bench_block(state, set.permit_all_includes_enderchest)
        };
        if plugin.is_forbidden(ctx, &at, event.player(), PERMIT_WORKBENCHES, what, has) {
            event.cancel();
        }
    })?;
    // The events about crafting do not say in which menu.
    handlers.add::<InventoryClick>(Topic::CraftInHand, |plugin, ctx, event| {
        if event.slot() != RESULT || event.menu_type() != OWN_MENU || event.item().is_empty() {
            return;
        }
        let player = event.player().to_u128();
        if let Ok(at) = ctx.entity(event.player()).location()
            && plugin.refuses(&at, player, INVENTORY_CRAFT)
            && plugin.holds_up_seldom(ctx, &at, player, Some("refused.what.craft"))
        {
            event.cancel();
        }
    })
}

/// All ways to use an item, for `disable-completely`, and throwing. Boosting oneself with a rocket
/// begins with a click as well.
fn using(handlers: &mut Handlers<'_>) -> Result<()> {
    const USE: Option<&str> = Some("refused.what.use");
    handlers.add::<PlayerInteract>(Topic::UseDisabled, |plugin, ctx, event| {
        let is_use = matches!(event.action(), interact::USE_ITEM | interact::USE_ON_BLOCK);
        if is_use
            && !event.refuses_block()
            && !event.item().is_empty()
            && !uses_block(&plugin.known.kept().catalog(), ctx, event)
            && plugin.forbids(ctx, event.player(), DISABLE_COMPLETELY, event.item(), USE)
        {
            event.cancel();
        }
    })?;
    // The whole jab of a spear, with the leap of the enchantment. Its targets are not asked then.
    handlers.add::<PiercingAttack>(Topic::UseDisabled, |plugin, ctx, event| {
        if plugin.forbids(ctx, event.entity(), DISABLE_COMPLETELY, event.item(), USE) {
            event.cancel();
        }
    })?;
    handlers.add::<PlayerAttackEntity>(Topic::UseDisabled, |plugin, ctx, event| {
        if plugin.forbids(ctx, event.player(), DISABLE_COMPLETELY, event.item(), USE) {
            event.cancel();
        }
    })?;
    handlers.add::<EntityResurrect>(Topic::UseDisabled, |plugin, ctx, event| {
        let being = event.entity();
        if !plugin.known.kept().players.is_online(being.to_u128()) {
            return;
        }
        let entity = ctx.entity(being);
        let mut hands = [MAIN_HAND, OFF_HAND]
            .into_iter()
            .filter_map(|slot| entity.slot(slot).ok());
        let saves = |item: &ItemStack| !item.is_empty() && item.component(SAVES).is_ok();
        let totem = hands.find(saves).and_then(|item| item.kind().ok());
        let (Some(totem), Ok(at)) = (totem, entity.location()) else {
            return;
        };
        let has = |types: &Types, _: &ExtraFlags| types.has_item(totem.raw());
        if plugin.is_forbidden(ctx, &at, being, DISABLE_COMPLETELY, USE, has) {
            event.cancel();
        }
    })?;
    // Comes before the item is taken from the hand.
    handlers.add::<PlayerLaunchProjectile>(Topic::Throw, |plugin, ctx, event| {
        let Ok(at) = ctx.entity(event.player()).location() else {
            return;
        };
        let thrown = event.projectile();
        let has = |types: &Types, _: &ExtraFlags| types.has_item(thrown);
        let what = Some("refused.what.throw");
        let refuses = |flag| plugin.is_forbidden(ctx, &at, event.player(), flag, what, has);
        if refuses(DISABLE_THROW) || refuses(DISABLE_COMPLETELY) {
            event.cancel();
        }
    })
}

/// A place in a block.
fn corner(block: soulkit_server::sdk::BlockPos) -> Vec3 {
    Vec3 {
        x: block.x.into(),
        y: block.y.into(),
        z: block.z.into(),
    }
}

impl SoulGuard {
    /// Whether a list flag forbids a player an item where they are. If so, they are told, unless
    /// `what` is `None`.
    fn forbids(
        &self,
        ctx: &Ctx<'_>,
        player: Uuid,
        flag: Flag,
        item: ItemRef<'_>,
        what: Option<&'static str>,
    ) -> bool {
        let Some(Thing::Item(item)) = kind(item) else {
            return false;
        };
        let at = ctx.entity(player).location();
        let has = |types: &Types, _: &ExtraFlags| types.has_item(item);
        at.is_ok_and(|at| self.is_forbidden(ctx, &at, player, flag, what, has))
    }

    /// The same for anything at a place.
    fn is_forbidden(
        &self,
        ctx: &Ctx<'_>,
        at: &Location,
        player: Uuid,
        flag: Flag,
        what: Option<&'static str>,
        has: impl Fn(&Types, &ExtraFlags) -> bool,
    ) -> bool {
        let player = player.to_u128();
        let is_listed = self.at_player(at, player, |at, acting| {
            let settings = &at.world.settings.extra_flags;
            is_listed(at, flag, acting, &self.known, |types| has(types, settings))
        });
        is_listed == Some(true) && self.holds_up_seldom(ctx, at, player, what)
    }

    /// Whether regions hold up this player here. If so, they are told, but not each time.
    fn holds_up_seldom(
        &self,
        ctx: &Ctx<'_>,
        at: &Location,
        player: u128,
        what: Option<&'static str>,
    ) -> bool {
        self.holds_up(ctx, at, player, what.unwrap_or_default(), |settings| {
            let after = Duration::from_millis(settings.refusals.repeat_after_ms.into());
            let online = self.known.kept().players.get(player);
            what.is_some()
                && online.is_some_and(|online| {
                    online.is_told(Instant::now(), Why::Setting, |last| {
                        last.is_none_or(|last| last.ago >= after)
                    })
                })
        })
    }
}

impl Movement {
    /// The player has come to another place: what they have begun to use elsewhere, such as a
    /// trident, does nothing here if `disable-completely` names it.
    pub(crate) fn stop_use(&self, ctx: &Ctx<'_>, player: u128, to: &At<'_>) {
        if !to.uses_any(&USES) {
            return;
        }
        let uuid = Uuid::from_u128(player);
        let Ok(Some(used)) = Player::new(uuid).item_use_hand() else {
            return;
        };
        let user = ctx.entity(uuid);
        let slot = if used == hand::OFF {
            OFF_HAND
        } else {
            MAIN_HAND
        };
        let Ok(item) = user.slot(slot).and_then(|item| item.kind()) else {
            return;
        };
        let known = &self.bypass.known;
        let acting = Acting::player(player, known);
        let has = |types: &Types| types.has_item(item.raw());
        if is_listed(to, DISABLE_COMPLETELY, &acting, known, has)
            && self.bypass.is_held_up(player, to.world)
            && let Err(error) = user.set_item_use_end(item_use_end::STOP.into())
        {
            debug!("a player goes on using an item: {error}");
        }
    }
}
