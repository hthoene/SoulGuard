//! The text of the file. A section names blocks and items; below it stands what happens when:
//!
//! ```text
//! [tnt,lava_bucket]
//! ignore-groups=admins
//! on-place=deny,tell
//! message=No %s here.
//! ```

use std::ops::Range;

use soulkit::files::Problem;
use soulkit::message::Message;

use super::{Deed, Deeds, On};

/// The most sections of a file.
const MOST: usize = 10_000;

/// Some blocks and items, and what happens with them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Section {
    /// The line of its head, from 1.
    pub line: usize,
    /// Blocks and items as `oak_log`, tags as `#logs`; those of other namespaces with theirs.
    pub things: Vec<String>,
    /// In the order of [`On`]; `None`: it does not say anything about that.
    events: [Option<Deeds>; 9],
    /// Groups in lower case it is not about.
    pub ignored_groups: Vec<String>,
    /// Whoever has one of these permissions is not meant either.
    pub ignored_permissions: Vec<String>,
    /// What `tell` says.
    pub message: Option<String>,
    /// What `log` and `notify` say.
    pub comment: Option<String>,
}

impl Section {
    /// What happens then; `None` if it does not say.
    #[inline]
    pub const fn on(&self, on: On) -> Option<Deeds> {
        self.events[on as usize]
    }
}

/// Lines that do not count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    /// Where it is, from 1.
    pub line: usize,
    /// What it is about: an event or option.
    pub key: String,
    /// What is wrong.
    pub what: Message,
    /// The lines that are left out for that, counted from 0.
    pub lines: Range<usize>,
}

impl Fault {
    /// The problem as an admin finds it.
    pub fn problem(self, file: &str) -> Problem {
        Problem {
            file: file.to_owned(),
            line: Some(self.line),
            key: self.key,
            what: self.what,
        }
    }
}

/// Reads the text. A line that is wrong is left out, a section with a wrong head as a whole.
pub fn parse(text: &str) -> (Vec<Section>, Vec<Fault>) {
    let mut reader = Reader::default();
    for (index, line) in text.lines().enumerate() {
        reader.line(index, line.trim());
    }
    (reader.sections, reader.faults)
}

/// The text with the lines of these faults commented out.
pub fn mend(text: &str, faults: &[Fault]) -> String {
    let mut new = String::with_capacity(text.len() + 2 * faults.len());
    // They stand in the order of the text.
    let mut faults = faults.iter().peekable();
    for (index, line) in text.split_inclusive('\n').enumerate() {
        while faults.next_if(|fault| fault.lines.end <= index).is_some() {}
        let is_wrong = faults
            .peek()
            .is_some_and(|fault| fault.lines.contains(&index));
        if is_wrong && !line.trim().is_empty() && !line.trim_start().starts_with('#') {
            new.push_str("# ");
        }
        new.push_str(line);
    }
    new
}

/// Where the lines that follow belong.
#[derive(Default)]
enum Place {
    /// Above the first section.
    #[default]
    Top,
    /// To the last section.
    Section,
    /// To this fault: the head was wrong.
    Fault(usize),
}

#[derive(Default)]
struct Reader {
    sections: Vec<Section>,
    faults: Vec<Fault>,
    place: Place,
}

impl Reader {
    fn line(&mut self, index: usize, line: &str) {
        if line.is_empty() || line.starts_with('#') {
            return;
        }
        if let Some(head) = line.strip_prefix('[') {
            self.head(index, head);
            return;
        }
        let section = match self.place {
            Place::Top => {
                self.fault(index, "", Message::new("listed.no-section"));
                return;
            }
            Place::Fault(fault) => {
                self.faults[fault].lines.end = index + 1;
                return;
            }
            Place::Section => self.sections.last_mut(),
        };
        let Some((key, value)) = line.split_once('=') else {
            self.fault(index, "", Message::new("listed.not-line"));
            return;
        };
        let (key, value) = (key.trim_end(), value.trim_start());
        if let Some(section) = section
            && let Err(what) = section.set(&key.to_ascii_lowercase(), value)
        {
            self.fault(index, key, what);
        }
    }

    fn head(&mut self, index: usize, head: &str) {
        let things = head.strip_suffix(']').map(|names| {
            let names = names.split(',').map(thing);
            names.filter(|name| !name.is_empty()).collect::<Vec<_>>()
        });
        let what = match things {
            Some(things) if !things.is_empty() && self.sections.len() < MOST => {
                self.sections.push(Section {
                    line: index + 1,
                    things,
                    ..Section::default()
                });
                self.place = Place::Section;
                return;
            }
            None => Message::new("listed.open-head"),
            Some(things) if things.is_empty() => Message::new("listed.empty-head"),
            Some(_) => Message::new("listed.too-many").arg(MOST),
        };
        self.fault(index, "", what);
        self.place = Place::Fault(self.faults.len() - 1);
    }

    fn fault(&mut self, index: usize, key: &str, what: Message) {
        self.faults.push(Fault {
            line: index + 1,
            key: key.to_owned(),
            what,
            lines: index..index + 1,
        });
    }
}

impl Section {
    fn set(&mut self, key: &str, value: &str) -> Result<(), Message> {
        if let Some(on) = On::ALL.into_iter().find(|on| on.word() == key) {
            let deeds = deeds(value)?;
            // Everything that is said about it counts.
            let known = &mut self.events[on as usize];
            *known = Some(known.unwrap_or_default().and(deeds));
            return Ok(());
        }
        let text = || Some(value.to_owned()).filter(|text| !text.is_empty());
        match key {
            "ignore-groups" => {
                let groups = words(value).map(str::to_lowercase);
                self.ignored_groups.extend(groups);
            }
            "ignore-perms" => {
                let permissions = words(value).map(str::to_owned);
                self.ignored_permissions.extend(permissions);
            }
            "message" => self.message = text(),
            "comment" => self.comment = text(),
            _ => return Err(Message::new("listed.unknown-key")),
        }
        Ok(())
    }
}

fn deeds(value: &str) -> Result<Deeds, Message> {
    words(value).try_fold(Deeds::default(), |all, word| {
        let deed = Deed::ALL
            .into_iter()
            .find(|deed| word.eq_ignore_ascii_case(deed.word()));
        let deed = deed.ok_or_else(|| Message::new("listed.unknown-action").arg(word))?;
        Ok(all.with(deed))
    })
}

fn words(value: &str) -> impl Iterator<Item = &str> {
    value
        .split(',')
        .map(str::trim)
        .filter(|word| !word.is_empty())
}

/// A name as the server writes it, without `minecraft:`.
fn thing(name: &str) -> String {
    let name = name.trim().to_ascii_lowercase().replace([' ', '-'], "_");
    let (tag, name) = match name.strip_prefix('#') {
        Some(name) => ("#", name),
        None => ("", &*name),
    };
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    if name.is_empty() {
        String::new()
    } else {
        format!("{tag}{name}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "\
# Ours
[TNT, minecraft:Lava Bucket,#minecraft:logs]
Ignore-Groups = Admins, mods
ignore-perms=my.own.Permission
on-break = Deny,notify , LOG
on-break=tell
on-drop=
message=No %s = no fun
comment=

[bedrock]
on-use=allow
";

    #[test]
    fn a_section_is_read_as_admins_write_it() {
        let (sections, faults) = parse(TEXT);
        assert_eq!(faults, []);
        let [first, second] = &*sections else {
            panic!("{sections:?}");
        };
        assert_eq!(first.things, ["tnt", "lava_bucket", "#logs"]);
        assert_eq!(first.ignored_groups, ["admins", "mods"]);
        assert_eq!(first.ignored_permissions, ["my.own.Permission"]);
        let on_break = first.on(On::Break).unwrap();
        let has = Deed::ALL.map(|deed| on_break.has(deed));
        assert_eq!(has, [true, false, true, true, true, false, false]);
        assert_eq!(first.on(On::Drop), Some(Deeds::default()));
        assert_eq!(first.on(On::Place), None);
        assert_eq!(first.message.as_deref(), Some("No %s = no fun"));
        assert_eq!(first.comment, None);
        assert_eq!((second.line, second.things.len()), (11, 1));
    }

    #[test]
    fn what_is_wrong_is_named_with_its_line_and_the_rest_counts() {
        let text = "on-use=deny\n[tnt]\non-brake=deny\non-use=deny,fly\non-place=deny\nhello\n\
            [stone\n# so\n\non-use=deny\n[ , ]\non-use=deny\n[dirt]\non-use=log";
        let (sections, faults) = parse(text);
        let found: Vec<_> = faults
            .iter()
            .map(|fault| (fault.line, &*fault.key, fault.lines.clone()))
            .collect();
        let wanted = [
            (1, "", 0..1),
            (3, "on-brake", 2..3),
            (4, "on-use", 3..4),
            (6, "", 5..6),
            (7, "", 6..10),
            (11, "", 10..12),
        ];
        assert_eq!(found, wanted);
        assert_eq!(sections.len(), 2);
        assert!(sections[0].on(On::Place).is_some() && sections[0].on(On::Use).is_none());

        let mended = mend(text, &faults);
        assert_eq!(parse(&mended).1, []);
        assert_eq!(parse(&mended).0, sections);
        assert!(mended.contains("# [stone\n# so\n\n# on-use=deny\n# [ , ]"));
    }

    #[test]
    fn no_damage_stops_the_reader_and_every_mended_text_is_sound() {
        let mut seed = 7u64;
        let mut next = |most: usize| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(11);
            usize::try_from(seed >> 33).unwrap() % most
        };
        for _ in 0..3000 {
            let mut text: Vec<char> = TEXT.chars().collect();
            for _ in 0..next(12) {
                let at = next(text.len().max(1));
                match next(3) {
                    _ if text.is_empty() => {}
                    0 => drop(text.remove(at)),
                    1 => text.insert(at, ['\n', '[', ']', '=', ',', '#', '\r', 'é'][next(8)]),
                    _ => text.truncate(at.max(1)),
                }
            }
            let text: String = text.into_iter().collect();
            let (sections, faults) = parse(&text);
            let mended = mend(&text, &faults);
            assert_eq!(parse(&mended), (sections, vec![]), "{text}");
        }
    }
}
