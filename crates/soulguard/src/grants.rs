//! What an admin has to grant the WASM build. The sandbox cannot ask whether it has a grant, and
//! a plugin that demands one is not loaded without it. So the console hears of a grant as soon as
//! something set needs it.

use std::sync::atomic::{AtomicBool, Ordering};

use soulguard_core::blacklist::{self, Deed};
use soulguard_core::settings;
use soulkit::files::Problem;
use soulkit::message::{Message, Tone};
use soulkit_server::Texts;

use crate::handler::Topic;

/// Who makes operators, and who sees commands of others.
const ACCESS: &str = "server.access";
const WATCH: &str = "commands.watch";

/// Who sends players away.
const KICK: &str = "players.kick";

/// What makes a grant necessary.
#[derive(Clone, Copy, Debug)]
pub enum Cause {
    /// A handler that is awake.
    Topic(Topic),
    /// An action in a blacklist.
    Blacklist(Deed),
}

/// What does nothing without a grant: the cause, and the file and entry it is set with.
const GRANTS: [(Cause, &str, &str, &str); 6] = [
    (
        Cause::Topic(Topic::Deop),
        settings::FILE,
        "security.deop-everyone-on-join",
        ACCESS,
    ),
    (
        Cause::Topic(Topic::Operator),
        settings::FILE,
        "security.block-in-game-op-command",
        WATCH,
    ),
    (
        Cause::Topic(Topic::Command),
        settings::FILE,
        "blocked-cmds, allowed-cmds",
        WATCH,
    ),
    (Cause::Blacklist(Deed::Kick), blacklist::FILE, "kick", KICK),
    (Cause::Blacklist(Deed::Ban), blacklist::FILE, "ban", ACCESS),
    (Cause::Blacklist(Deed::Ban), blacklist::FILE, "ban", KICK),
];

/// Remembers what the console has heard.
#[derive(Debug, Default)]
pub struct Grants {
    told: [AtomicBool; GRANTS.len()],
}

impl Grants {
    /// Tells the console, once each, what has to be granted for what is needed now.
    pub fn tell(&self, texts: &Texts, is_needed: impl Fn(Cause) -> bool) {
        for (told, (cause, file, what, grant)) in self.told.iter().zip(GRANTS) {
            if is_needed(cause) && !told.swap(true, Ordering::Relaxed) {
                let line = Message::new("admin.needs-grant").arg(what).arg(grant);
                texts.log(&[Problem::of(file, line.tone(Tone::Quiet))]);
            }
        }
    }
}
