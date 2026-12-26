//! Chat and commands.

use soulguard_commands::may_any;
use soulguard_core::flag::{DENY_MESSAGE, RECEIVE_CHAT, SEND_CHAT};
use soulguard_core::rule::chat::{self, Own};
use soulguard_core::rule::movement::At;
use soulguard_core::settings::Settings;
use soulkit::message::Message;
use soulkit_server::sdk::event::{Event as _, PlayerChat, PlayerCommand, PlayerTextEvent};
use soulkit_server::sdk::{Ctx, Location, Player, Result, Uuid};
use soulkit_server::worlds;

use super::{Handlers, Topic};
use crate::messages::{Told, What};
use crate::plugin::SoulGuard;
use crate::worlds::key;

/// The permission for `/rg bypass`.
const BYPASS: &str = "soulguard.region.toggle-bypass";

pub(super) fn register(handlers: &mut Handlers<'_>) -> Result<()> {
    handlers.add::<PlayerCommand>(Topic::Command, command)?;
    handlers.add::<PlayerChat>(Topic::Chat, speak)
}

fn command(plugin: &SoulGuard, ctx: &Ctx<'_>, event: &mut PlayerTextEvent<'_>) {
    let Ok(at) = ctx.entity(event.player()).location() else {
        return;
    };
    let (player, typed) = (event.player().to_u128(), event.text());
    let is_blocked = plugin.at_player(&at, player, |at, acting| {
        at.uses_any(&chat::COMMANDS) && chat::is_blocked(&at.here(), acting, typed)
    });
    if is_blocked != Some(true) {
        return;
    }
    let may = |node: &str| plugin.bypass.may(player, node);
    let is_way_out = match chat::own(typed) {
        Some(Own::Main) => may_any(may),
        Some(Own::Bypass) => may(BYPASS),
        None => false,
    };
    if !is_way_out && plugin.stops(ctx, &at, player, "refused.what.command") {
        event.cancel();
    }
}

fn speak(plugin: &SoulGuard, ctx: &Ctx<'_>, event: &mut PlayerTextEvent<'_>) {
    let player = event.player().to_u128();
    if let Ok(at) = ctx.entity(event.player()).location()
        && plugin.refuses(&at, player, SEND_CHAT)
        && plugin.stops(ctx, &at, player, "refused.what.chat")
    {
        event.cancel();
        return;
    }
    let deaf: Vec<bool> = event
        .recipients()
        .iter()
        .map(|&to| is_deaf(plugin, to))
        .collect();
    if !deaf.contains(&true) {
        return;
    }
    let mut is_heard = false;
    for (receives, is_deaf) in event.receives().iter_mut().zip(deaf) {
        if is_deaf {
            *receives = 0;
        }
        is_heard |= *receives != 0;
    }
    let settings = plugin.worlds.settings();
    if !is_heard && settings.regions.cancel_chat_without_recipients {
        event.cancel();
    }
}

/// Whether a player gets no messages where they were at the end of the last tick.
fn is_deaf(plugin: &SoulGuard, to: Uuid) -> bool {
    let Ok(at) = Player::new(to).position() else {
        return false;
    };
    let (world, block, player) = (at.world, worlds::block(at.pos), to.to_u128());
    let is_refused = plugin.at_block(world, block, |at| {
        let acting = soulguard_core::decide::Acting::player(player, &plugin.known);
        at.refuses(RECEIVE_CHAT, &acting) && plugin.bypass.is_held_up(player, at.world)
    });
    is_refused.unwrap_or(false)
}

impl SoulGuard {
    /// Whether regions hold up this player here. If so, they are told that they may not do this.
    fn stops(&self, ctx: &Ctx<'_>, at: &Location, player: u128, what: &'static str) -> bool {
        self.holds_up(ctx, at, player, what, |_| true)
    }

    /// The same, but they are told only if `is_told` says so.
    pub(super) fn holds_up(
        &self,
        ctx: &Ctx<'_>,
        at: &Location,
        player: u128,
        what: &'static str,
        is_told: impl FnOnce(&Settings) -> bool,
    ) -> bool {
        let view = self.worlds.view();
        let Some(world) = view.world(key(at.world)) else {
            return false;
        };
        if !self.bypass.is_held_up(player, world) {
            return false;
        }
        if !is_told(&world.settings) {
            return true;
        }
        let told = Told {
            texts: self.kit.texts(),
            known: &self.known,
            ctx,
            player,
            world: &world.name,
        };
        let ours = Message::new("refused.here").arg(Message::new(what));
        let block = worlds::block(at.pos);
        told.refuse(
            &At { world, block },
            DENY_MESSAGE,
            ours,
            Some(What::Deed(what)),
        );
        true
    }
}
