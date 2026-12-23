//! `/soulguard version`: which build of the plugin runs on which server.

use soulkit::command::spec::all;
use soulkit::message::Message;

use crate::{COMMANDS, Command};

/// For everybody who may use any command of SoulGuard.
pub const COMMAND: Command = Command::new(&["version"], "soulguard.version", |_, call| {
    if !all(COMMANDS).any(|command| call.may(command.permission)) {
        return Err(Message::new("common.unknown-command").into());
    }
    let about = call.about();
    Ok(Message::new("admin.version")
        .arg(about.version)
        .arg(about.format)
        .arg(about.server)
        .into())
})
.within(&super::SOULGUARD)
.asks_itself()
.text("admin.version");

#[cfg(test)]
mod tests {
    use soulkit::testing::{English, Somebody, type_line};

    use super::*;

    #[test]
    fn names_version_build_and_server_to_those_with_a_permission() {
        let english = English::read("soulguard", concat!(env!("CARGO_MANIFEST_DIR"), "/../../lang"));
        let anna = Somebody::player(());
        let answer = ["SoulGuard 1.2.3 (native) on Soulshale 0.1.0 for Minecraft 26.4.1"];
        for line in ["/soulguard version", "/wg version", "/worldguard version"] {
            assert_eq!(type_line(COMMANDS, line, &anna, &english).lines, answer);
        }
        let anna = anna.without("soulguard.version");
        let refused = type_line(COMMANDS, "/soulguard version", &anna, &english).lines;
        assert_eq!(refused, ["Unknown command."]);
    }
}
