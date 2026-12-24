//! What an admin has to grant the WASM build. The sandbox cannot ask whether it has a grant, and
//! a plugin that demands one is not loaded without it. So the console hears of a grant as soon as
//! something set needs it.

use std::sync::atomic::{AtomicBool, Ordering};

use soulguard_core::settings;
use soulkit::files::Problem;
use soulkit::message::{Message, Tone};
use soulkit_server::Texts;

use crate::handler::Topic;

/// Who makes operators, and who sees commands of others.
const ACCESS: &str = "server.access";
const WATCH: &str = "commands.watch";

/// What does nothing without a grant, by the handlers it wakes.
const GRANTS: [(Topic, &str, &str); 3] = [
    (Topic::Deop, "security.deop-everyone-on-join", ACCESS),
    (Topic::Operator, "security.block-in-game-op-command", WATCH),
    (Topic::Command, "blocked-cmds, allowed-cmds", WATCH),
];

/// Remembers what the console has heard.
#[derive(Debug, Default)]
pub struct Grants {
    told: [AtomicBool; GRANTS.len()],
}

impl Grants {
    /// Tells the console, once each, what the handlers that are needed now want granted.
    pub fn tell(&self, texts: &Texts, is_needed: impl Fn(Topic) -> bool) {
        for (told, (topic, what, grant)) in self.told.iter().zip(GRANTS) {
            if is_needed(topic) && !told.swap(true, Ordering::Relaxed) {
                let line = Message::new("admin.needs-grant").arg(what).arg(grant);
                texts.log(&[Problem::of(settings::FILE, line.tone(Tone::Quiet))]);
            }
        }
    }
}
