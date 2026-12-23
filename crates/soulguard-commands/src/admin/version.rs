//! `/soulguard version`: which build of the plugin runs on which server.

use soulkit::command::spec::all;
use soulkit::message::Message;

use crate::{COMMANDS, Command, access};

/// For everybody who may use any command of SoulGuard.
pub const COMMAND: Command = Command::new(&["version"], "soulguard.version", |_, call| {
    if !may_any(|node| access::holds(call.caller(), node)) {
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

/// Whether somebody with these permissions may use any command of SoulGuard.
pub fn may_any(may: impl Fn(&str) -> bool) -> bool {
    all(COMMANDS).any(|command| may(command.permission))
}

#[cfg(test)]
mod tests {
    use crate::testing::{anna, lines};

    #[test]
    fn names_version_build_and_server_to_those_with_a_permission() {
        let mut anna = anna();
        let answer = ["SoulGuard 1.2.3 (native) on Soulshale 0.1.0 for Minecraft 26.4.1"];
        for line in ["/soulguard version", "/wg version", "/worldguard version"] {
            assert_eq!(lines(line, &anna), answer);
        }
        for command in soulkit::command::spec::all(crate::COMMANDS) {
            anna = anna.without(command.permission);
        }
        assert_eq!(lines("/soulguard version", &anna), ["Unknown command."]);
    }
}
