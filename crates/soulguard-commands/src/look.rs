//! How the parts of an answer look. Commands say what a part is, never how it looks; this is the
//! one place that ties the two together.

use soulguard_core::flag::Flag;
use soulkit::message::{Click, Message, Tone};

/// The title of a list.
pub fn heading(title: Message) -> Message {
    title.heading()
}

/// A name in a list that can be clicked or typed.
pub fn name(name: impl Into<Message>) -> Message {
    name.into().tone(Tone::Accent)
}

/// The name of a region that shows everything about it at a click; `info` is the command for that.
pub fn shows(name: Message, id: &str, info: String) -> Message {
    let explained = Message::new("region.info.show").arg(id);
    name.click(Click::Run(info)).hover(explained)
}

/// A line about a flag of a region; a click writes `command`, which sets the flag.
pub fn sets(line: Message, flag: Flag, command: &str) -> Message {
    let explained = match flag.plugin() {
        Some(plugin) => Message::new("region.flags.change-foreign")
            .arg(flag.name())
            .arg(plugin)
            .arg(flag.help()),
        None => Message::new("region.flags.change").arg(flag.name()),
    };
    line.click(Click::Suggest(format!("{command} ")))
        .hover(explained)
}

/// What is less important: advice, what a value belongs to, what holds by default.
pub fn hint(hint: Message) -> Message {
    hint.tone(Tone::Quiet)
}

/// The word in a refusal that is wrong.
pub fn faulty(word: impl Into<Message>) -> Message {
    word.into().tone(Tone::Marked)
}

/// Something that works, but perhaps not as meant, or is not there.
pub fn warning(warning: Message) -> Message {
    warning.tone(Tone::Error)
}

/// Parts in a row with commas between them; `none` if there are none.
pub fn list<P: Into<Message>>(parts: impl IntoIterator<Item = P>, none: &'static str) -> Message {
    let mut all = Vec::new();
    for part in parts {
        if !all.is_empty() {
            all.push(Message::text(", "));
        }
        all.push(part.into());
    }
    if all.is_empty() {
        return Message::new(none);
    }
    Message::join(all)
}

/// The first of some names in a row, and how many more there are.
pub fn first<P: Into<Message>>(names: impl ExactSizeIterator<Item = P>, most: usize) -> Message {
    let more = names.len().saturating_sub(most);
    let names = names.take(most).map(Into::into);
    let more = (more > 0).then(|| Message::new("region.info.more").arg(more));
    list(names.chain(more), "region.nobody")
}
