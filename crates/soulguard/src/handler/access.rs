//! Who may join, and who is an operator.

use soulguard_core::rule::access;
use soulkit::command::Sender;
use soulkit::message::Message;
use soulkit_server::by_target;
use soulkit_server::sdk::event::{Event as _, LoginEvent, PlayerCommand, PlayerJoin, PlayerLogin};
use soulkit_server::sdk::{OfflinePlayer, Result, Text, error};

use super::{Handlers, Topic};
use crate::messages;
use crate::plugin::SoulGuard;

pub(super) fn register(handlers: &mut Handlers<'_>) -> Result<()> {
    handlers.add::<PlayerLogin>(Topic::Login, |plugin, _, event| log_in(plugin, event))?;
    handlers.add::<PlayerJoin>(Topic::Deop, |plugin, _, event| {
        if !plugin.worlds.settings().security.deop_everyone_on_join {
            return;
        }
        let player = OfflinePlayer::of(event.player());
        // Who cannot be asked for is no operator any more afterwards either.
        if player.is_op().unwrap_or(true)
            && let Err(failed) = player.set_op(false)
        {
            error!("{} is still an operator: {failed}", event.name());
        }
    })?;
    handlers.add::<PlayerCommand>(Topic::Operator, |plugin, _, event| {
        let is_set = plugin.worlds.settings().security.block_in_game_op_command;
        if is_set && access::makes_operator(event.text()) {
            event.cancel();
            let line = messages::ours(Message::new("refused.operator"));
            let to = Sender::Player(event.player().to_u128());
            plugin.kit.send(to, vec![line]);
        }
    })
}

/// In a sandbox the server does this only if an admin has granted it. Said at the start, because
/// nothing else would tell.
pub fn ask_for_grants(plugin: &SoulGuard) {
    if by_target(true, false) {
        return;
    }
    let settings = &plugin.worlds.settings().security;
    for (is_set, setting, grant) in [
        (
            settings.deop_everyone_on_join,
            "security.deop-everyone-on-join",
            "server.access",
        ),
        (
            settings.block_in_game_op_command,
            "security.block-in-game-op-command",
            "commands.watch",
        ),
    ] {
        if is_set {
            let what = Message::new("admin.needs-grant").arg(setting).arg(grant);
            plugin.worlds.warn(what);
        }
    }
}

fn log_in(plugin: &SoulGuard, event: &mut LoginEvent<'_>) {
    let keys = &plugin.worlds.settings().host_keys;
    let (player, name) = (event.player().to_u128(), event.name());
    if access::is_wrong_host(keys, player, name, event.hostname()) {
        event.cancel();
        // Nobody translates texts for somebody who is not in yet.
        let text = plugin.kit.texts().plain(&Message::new("refused.address"));
        event.set_message(&Text::from(text));
        let line = Message::new("refused.address.console").arg(name);
        plugin
            .kit
            .send(Sender::Console, vec![messages::notice(line)]);
    }
}
