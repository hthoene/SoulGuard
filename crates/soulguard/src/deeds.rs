//! What commands do to players: each of them where the player is, and an answer as soon as all of
//! them are done.

use std::sync::{Arc, Mutex, PoisonError};

use soulguard_commands::{Deed, Pile, join};
use soulkit::command::Sender;
use soulkit::command::caller::OnlinePlayer;
use soulkit::message::Message;
use soulkit_server::Reply;
use soulkit_server::sdk::{Ctx, ItemStack, Owner, Player, Result, Uuid, abi, scheduler};

use crate::around::Around;
use crate::bypass::Bypass;

/// The slots of the inventory that `/stack` tidies: not armour and not the other hand.
const SLOTS: usize = 36;
const MOST: &str = "minecraft:max_stack_size";
/// A full bar of food.
const FULL: u8 = 20;
/// Keeps god mode where the flags `invincible` or `godmode` are deny.
const OVERRIDE: &str = "soulguard.god.override-regions";

/// Collects whom it reached. Once nobody has it any more, everybody is told.
struct Reached {
    around: Around,
    deed: Deed,
    is_told: bool,
    by: Sender,
    reply: Reply,
    /// With their places in the line, for the order of the answer.
    players: Mutex<Vec<(usize, OnlinePlayer)>>,
}

impl Reached {
    fn add(&self, at: usize, player: OnlinePlayer) {
        let players = self.players.lock();
        let mut players = players.unwrap_or_else(PoisonError::into_inner);
        players.push((at, player));
    }
}

impl Drop for Reached {
    fn drop(&mut self) {
        let players = self.players.get_mut();
        let mut players = std::mem::take(players.unwrap_or_else(PoisonError::into_inner));
        players.sort_by_key(|(at, _)| *at);
        let players: Vec<_> = players.into_iter().map(|(_, player)| player).collect();
        if self.is_told {
            let by = match self.by {
                Sender::Player(by) => self.around.known.kept().players.get(by),
                _ => None,
            };
            let by = by.as_ref().map(|by| by.name());
            for player in &players {
                let to = Sender::Player(player.id);
                if to != self.by {
                    self.around.worlds.send(to, vec![self.deed.told(by)]);
                }
            }
        }
        self.reply.send(vec![self.deed.answer(self.by, &players)]);
    }
}

impl Around {
    /// Does something to players and answers.
    pub fn do_to(
        &self,
        deed: Deed,
        players: Vec<OnlinePlayer>,
        is_told: bool,
        (by, reply): (Sender, Reply),
    ) -> Result<()> {
        let reached = Arc::new(Reached {
            around: self.clone(),
            deed,
            is_told,
            by,
            reply,
            players: Mutex::default(),
        });
        for (at, player) in players.into_iter().enumerate() {
            let is_online = match deed {
                Deed::Protect => self.set_god(player.id, true),
                Deed::Expose => self.set_god(player.id, false),
                Deed::Heal | Deed::Kill => {
                    let reached = Arc::clone(&reached);
                    let owner = Owner::of_entity(Uuid::from_u128(player.id));
                    scheduler::run_on(owner, 0, move |ctx| {
                        if change_health(ctx, deed, player.id)? {
                            reached.add(at, player);
                        }
                        Ok(())
                    })?;
                    continue;
                }
            };
            if is_online {
                reached.add(at, player);
            }
        }
        count_gods(&self.bypass, None);
        Ok(())
    }

    /// Answers whether they are in the game.
    fn set_god(&self, player: u128, on: bool) -> bool {
        let online = self.known.kept().players.get(player);
        online.is_some_and(|online| {
            online.own.set_god(on);
            true
        })
    }
}

/// Wakes what keeps harm from players as long as somebody has god mode. `leaving` does not count
/// any more.
pub fn count_gods(all: &Bypass, leaving: Option<u128>) {
    let players = &all.known.kept().players;
    all.worlds.count_gods(|| {
        let mut all = players.all().into_iter();
        all.any(|player| {
            let online = players.get(player);
            leaving != Some(player) && online.is_some_and(|online| online.own.is_god())
        })
    });
}

/// Whether a player keeps god mode where a region takes it away.
pub fn keeps_god(player: u128) -> bool {
    let player = Player::new(Uuid::from_u128(player));
    player.has_permission(OVERRIDE).unwrap_or(false)
}

/// Heals or kills a player, unless they are dead already. Answers whether it did.
fn change_health(ctx: &Ctx<'_>, deed: Deed, player: u128) -> Result<bool> {
    let being = ctx.entity(Uuid::from_u128(player));
    if being.health()? <= 0.0 {
        return Ok(false);
    }
    if deed == Deed::Kill {
        being.set_health(0.0)?;
        return Ok(true);
    }
    being.set_health(being.max_health()?)?;
    let eater = ctx.player(Uuid::from_u128(player));
    eater.set_food(FULL.into())?;
    eater.set_saturation(FULL.into())?;
    Ok(true)
}

/// Puts equal items of a player together and answers.
pub fn stack(player: u128, reply: Reply) -> Result<()> {
    let player = Uuid::from_u128(player);
    scheduler::run_on(Owner::of_entity(player), 0, move |ctx| {
        let has_moved = tidy(ctx, player)?;
        reply.send(vec![Message::new(if has_moved {
            "player.stack.done"
        } else {
            "player.stack.nothing"
        })]);
        Ok(())
    })?;
    Ok(())
}

/// All within one call, so that nobody touches the inventory meanwhile.
fn tidy(ctx: &Ctx<'_>, player: Uuid) -> Result<bool> {
    let being = ctx.entity(player);
    let name = |slot: usize| format!("container.{slot}");
    let items: Vec<ItemStack> = (0..SLOTS)
        .map(|slot| being.slot(&name(slot)))
        .collect::<Result<_>>()?;
    let mut piles = Vec::with_capacity(SLOTS);
    for item in &items {
        if item.is_empty() {
            piles.push(None);
            continue;
        }
        let mut kind = piles.len();
        for (earlier, pile) in piles.iter().enumerate() {
            if pile.is_some() && items[earlier].same(item)? {
                kind = earlier;
                break;
            }
        }
        let count = item.count()?;
        // One that does not say how many fit stays as it is.
        let most = item.component(MOST).ok();
        let most = most.and_then(|most| most.parse().ok()).unwrap_or(count);
        piles.push(Some(Pile { kind, count, most }));
    }
    let before = piles.clone();
    if !join(&mut piles) {
        return Ok(false);
    }
    let empty = ItemStack::from_handle(abi::item_stack::EMPTY);
    for (slot, (now, before)) in piles.iter().zip(&before).enumerate() {
        let Some(now) = now.filter(|_| now != before) else {
            continue;
        };
        let item = if now.count == 0 {
            &empty
        } else {
            items[slot].set_count(now.count)?;
            &items[slot]
        };
        being.set_slot(&name(slot), item)?;
    }
    Ok(true)
}
