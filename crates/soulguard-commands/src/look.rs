//! How the parts of an answer look. Commands say what a part is, never how it looks; this is the
//! one place that ties the two together.

use soulkit::message::{Message, Tone};

/// The title of a list.
pub fn heading(title: Message) -> Message {
    title.heading()
}

/// The name of a region, a flag or a player.
pub fn name(name: impl Into<Message>) -> Message {
    name.into().tone(Tone::Accent)
}

/// A value: a number, what a flag is set to.
pub fn value(value: impl Into<Message>) -> Message {
    value.into().tone(Tone::Value)
}

/// Where something is.
pub fn place(place: impl Into<Message>) -> Message {
    place.into().tone(Tone::Place)
}

/// What a value belongs to.
pub fn label(label: Message) -> Message {
    label.tone(Tone::Label)
}

/// What is less important: advice, what holds by default.
pub fn hint(hint: Message) -> Message {
    hint.tone(Tone::Quiet)
}

/// Something that works, but perhaps not as meant.
pub fn warning(warning: Message) -> Message {
    warning.tone(Tone::Error)
}

/// Parts in a row with commas between them; `none` if there are none.
pub fn list(parts: impl IntoIterator<Item = Message>, none: &'static str) -> Message {
    let mut all = Vec::new();
    for part in parts {
        if !all.is_empty() {
            all.push(Message::text(", "));
        }
        all.push(part);
    }
    if all.is_empty() {
        return hint(Message::new(none));
    }
    Message::join(all)
}
