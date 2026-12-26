//! What is refused or noted by `blacklist.txt`, and where that is written down.

use soulkit::config::{Rule, Switch, Text, Value, Whole};
use soulkit::message::Message;
use soulkit::settings;

settings! {
    /// The file blacklist.txt in worlds/<world> names blocks and items nobody may use there, or whose
    /// use is noted. Without the file nothing here does anything.
    pub struct Blacklisted {
        /// Whether the file is a whitelist: whatever has no action "allow" there is refused.
        use_as_whitelist: bool = false => Switch; mark(careful),
        /// After how many thousandths of a second the actions log and notify name the same deed of a
        /// player again at the earliest. What happens in between is counted. 0: every time.
        repeat_after_ms: u32 = 3000 => Whole(0, 600_000); mark(normal) unit "ms",
        logging: Logging,
    }
}

settings! {
    /// Where the action log writes to.
    pub struct Logging {
        console: ConsoleLog,
        file: FileLog,
    }
}

settings! {
    pub struct ConsoleLog {
        /// Whether to the console.
        enable: bool = true => Switch; mark(normal),
    }
}

settings! {
    pub struct FileLog {
        /// Whether to files.
        enable: bool = false => Switch; mark(careful),
        /// Which file, from this folder on. %Y is the year, %m the month, %d the day, %W the week, %H the
        /// hour, %h the same up to 12, %i the minute, %s the second, %u the player and %% the sign %.
        path: String = "logs/%Y-%m-%d.log".to_owned() => FilePath; mark(power),
        /// How large a file can get, in MB. A full one is kept as <file>.old in place of an earlier one.
        /// 0: any size.
        max_size_mb: u32 = 100 => Whole(0, 1_000_000); mark(normal) unit "MB",
    }
}

/// The name of a file, with folders.
#[derive(Clone, Copy, Debug)]
pub(super) struct FilePath;

impl Rule for FilePath {
    type Value = String;

    fn read(&self, value: &Value<'_>) -> Result<String, Message> {
        let path = Text.read(value)?;
        let is_file = !path.trim().is_empty()
            && !path.ends_with(['/', '\\', '.'])
            && !path.contains(char::is_control);
        if is_file {
            Ok(path)
        } else {
            Err(Message::new("listed.not-file"))
        }
    }

    fn write(&self, value: &String) -> String {
        Text.write(value)
    }
}
