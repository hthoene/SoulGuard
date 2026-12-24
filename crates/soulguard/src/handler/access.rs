//! Who may join, and who is an operator.

use soulguard_core::rule::access;
use soulkit::command::Sender;
use soulkit::message::Message;
use soulkit_server::sdk::event::{Event as _, LoginEvent, PlayerCommand, PlayerJoin, PlayerLogin};
use soulkit_server::sdk::{OfflinePlayer, Result, Text, error};
use soulkit_server::trouble;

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
            trouble::note("taking away operator rights", &failed);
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

fn log_in(plugin: &SoulGuard, event: &mut LoginEvent<'_>) {
    let settings = plugin.worlds.settings();
    let (player, name) = (event.player().to_u128(), event.name());
    if access::is_wrong_host(&settings.host_keys, player, name, event.hostname()) {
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
