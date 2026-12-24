//! The names of log files, and items in words.

use std::fmt::Write as _;

/// A moment on the clock of the server.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Time {
    /// Such as 2026.
    pub year: i32,
    /// From 1.
    pub month: u32,
    /// From 1.
    pub day: u32,
    /// The week of the year, 0 to 53; the first Monday begins week 1.
    pub week: u32,
    /// From 0 to 23.
    pub hour: u32,
    /// From 0.
    pub minute: u32,
    /// From 0.
    pub second: u32,
}

impl Time {
    /// The moment in front of a line of the log.
    pub fn stamp(&self) -> String {
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }
}

/// The name of a log file: `%Y` year, `%m` month, `%d` day, `%W` week, `%H` hour, `%h` hour of
/// twelve, `%i` minute, `%s` second, `%u` player, `%%` the sign itself. Anything else stays.
pub fn file_name(pattern: &str, time: &Time, player: &str) -> String {
    let mut name = String::with_capacity(pattern.len() + 16);
    let mut rest = pattern;
    while let Some((before, after)) = rest.split_once('%') {
        name.push_str(before);
        let sign = after.chars().next();
        rest = after.get(1..).unwrap_or_default();
        let two = match sign {
            Some('Y') => {
                // Writing into a text cannot fail.
                let _ = write!(name, "{:04}", time.year);
                continue;
            }
            Some('u') => {
                name.push_str(&clean(player));
                continue;
            }
            Some('%') => {
                name.push('%');
                continue;
            }
            Some('m') => time.month,
            Some('d') => time.day,
            Some('W') => time.week,
            Some('H') => time.hour,
            Some('h') => (time.hour + 11) % 12 + 1,
            Some('i') => time.minute,
            Some('s') => time.second,
            _ => {
                name.push('%');
                rest = after;
                continue;
            }
        };
        let _ = write!(name, "{two:02}");
    }
    name + rest
}

/// A name that leads to no other folder.
fn clean(player: &str) -> String {
    let sound = |letter: char| letter.is_ascii_alphanumeric() || "_-.".contains(letter);
    let name: String = player
        .chars()
        .map(|letter| if sound(letter) { letter } else { '_' })
        .take(40)
        .collect();
    match name.strip_prefix('.') {
        Some(rest) => format!("_{rest}"),
        None if name.is_empty() => "_".to_owned(),
        None => name,
    }
}

/// An item or block as players say it: "Lava Bucket" for `minecraft:lava_bucket`.
pub fn in_words(name: &str) -> String {
    let name = name.split('[').next().unwrap_or(name);
    let name = name.rsplit(':').next().unwrap_or(name);
    let mut words = String::with_capacity(name.len());
    for (index, word) in name.split(['_', '/']).enumerate() {
        if index > 0 {
            words.push(' ');
        }
        if word == "tnt" {
            words.push_str("TNT");
            continue;
        }
        let mut letters = word.chars();
        match letters.next() {
            Some(first) if index == 0 || !matches!(word, "of" | "on" | "a" | "the" | "and") => {
                words.extend(first.to_uppercase());
                words.push_str(letters.as_str());
            }
            _ => words.push_str(word),
        }
    }
    words
}

/// The text of an admin with the item for each `%s`. Placeholders such as `%size%` stay.
pub fn with_thing(text: &str, thing: &str) -> String {
    let mut parts = text.split("%s");
    let mut new = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let is_name = part.starts_with(|letter: char| letter.is_alphanumeric() || letter == '_');
        new.push_str(if is_name { "%s" } else { thing });
        new.push_str(part);
    }
    new
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIME: Time = Time {
        year: 2026,
        month: 2,
        day: 3,
        week: 5,
        hour: 0,
        minute: 7,
        second: 9,
    };

    #[test]
    fn a_log_file_is_named_by_time_and_player() {
        let name = |pattern, player| file_name(pattern, &TIME, player);
        assert_eq!(name("logs/%Y-%m-%d.log", "Anna"), "logs/2026-02-03.log");
        assert_eq!(name("%W/%H.%h.%i.%s", ""), "05/00.12.07.09");
        assert_eq!(name("%u 100%% %x é%é %", "Anna"), "Anna 100% %x é%é %");
        assert_eq!(name("logs/%u.log", "../../etc"), "logs/_._.._etc.log");
        assert_eq!(name("%u", ""), "_");
        assert_eq!(TIME.stamp(), "2026-02-03 00:07:09");
        let noon = Time { hour: 12, ..TIME };
        assert_eq!(file_name("%h", &noon, ""), "12");
    }

    #[test]
    fn items_are_named_in_words() {
        assert_eq!(in_words("minecraft:lava_bucket"), "Lava Bucket");
        assert_eq!(in_words("minecraft:oak_log[axis=y]"), "Oak Log");
        assert_eq!(in_words("minecraft:carrot_on_a_stick"), "Carrot on a Stick");
        assert_eq!(in_words("tnt_minecart"), "TNT Minecart");
        assert_eq!(
            with_thing("No %s! %server% %s", "TNT"),
            "No TNT! %server% TNT"
        );
    }
}
