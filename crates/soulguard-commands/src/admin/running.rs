//! `/soulguard running`: what works in the background.

use soulkit::message::Message;

use super::SOULGUARD;
use crate::{Command, look};

pub const COMMAND: Command = Command::new(&["running", "queue"], "soulguard.running", |_, call| {
    let works = call.own().running.list();
    if works.is_empty() {
        return Ok(Message::new("admin.running.none").into());
    }
    let mut lines = vec![look::heading(Message::new("admin.running.title"))];
    lines.extend(works.into_iter().map(|(what, time)| {
        let seconds = Message::decimal(time.as_secs_f64(), 1);
        Message::new("admin.running.work").arg(look::hint(what)).arg(seconds)
    }));
    Ok(lines.into())
})
.within(&SOULGUARD)
.text("admin.running");

#[cfg(test)]
mod tests {
    use soulkit::message::Message;

    use crate::testing::{Town, lines};

    #[test]
    fn work_is_listed_until_it_ends() {
        let town = Town::new();
        let seen = town.anna().own;
        let first = seen.running.begin(Message::new("admin.running.load").arg("world"));
        let second = seen.running.begin(Message::new("admin.running.names"));
        let shown = lines("/soulguard running", &town.anna());
        assert_eq!(shown.len(), 3);
        assert!(shown[1].starts_with("Loading the regions of world, for 0."), "{shown:?}");
        drop(first);
        assert_eq!(lines("/soulguard queue", &town.anna()).len(), 2);
        drop(second);
        assert_eq!(lines("/soulguard queue", &town.anna()), ["Nothing works in the background."]);
    }
}
