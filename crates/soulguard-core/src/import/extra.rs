//! The settings of the add-on for extra flags, `config-wgefp.yml` beside the old `config.yml`.

use soulkit::files::Problem;
use soulkit::message::Message;

use super::options::{self, Options};
use crate::flag::Flag;
use crate::settings::{Settings, SwitchedOff};

/// Below this each flag is switched on or off.
const CONTROL: &str = "all-flags-control.";

/// Flags with another name there.
const RENAMED: &[(&str, &str)] = &[
    ("chambered-ender-pearl", "chambered-enderpearl"),
    ("deny-mob-spawn", "deny-mobspawn"),
];

/// Settings with their name here.
const NAMES: &[(&str, &str)] = &[
    (
        "all-flags-control.teleport-on-exit-ignore-teleports",
        "extra-flags.teleport-on-exit-ignores-teleports",
    ),
    ("all-flags-control.check-order", "extra-flags.check-order"),
    (
        "godmode.auto-give-godmode-region-left",
        "extra-flags.godmode-returns",
    ),
    (
        "allow-block-place.require-membership",
        "extra-flags.allow-block-place-needs-membership",
    ),
    (
        "allow-block-break.require-membership",
        "extra-flags.allow-block-break-needs-membership",
    ),
    (
        "allow-block-break.waterlogged-material-check",
        "extra-flags.waterlogged-check",
    ),
    (
        "permit-workbenches.permit-workbench-block-placement-too",
        "extra-flags.permit-workbenches-also-placing",
    ),
    (
        "permit-workbenches.permit-all-includes-enderchest",
        "extra-flags.permit-all-includes-enderchest",
    ),
];

/// Settings that do not exist here: the name, the value nobody has to know about, and the reason.
const OTHERS: &[(&str, &str, &str)] = &[
    (
        "all-flags-control.papi-placeholders",
        "false",
        "import.why.later",
    ),
    (
        "keep-inventory.combat-log-restore",
        "true",
        "import.why.other-plugin",
    ),
    ("worldedit.documentation-only", "true", "import.why.editor"),
    ("worldedit.silent-deny", "false", "import.why.editor"),
    (
        "logging.verbose-startup-logs",
        "false",
        "import.why.statistics",
    ),
];

/// These settings with what the file says. What cannot be taken over goes to `lost`.
pub(super) fn over(file: &Options, mut settings: Settings, lost: &mut Vec<Problem>) -> Settings {
    let mut off = settings.extra_flags.switched_off.names().to_vec();
    for (key, line, value) in file.values() {
        // Both forms of a section's name are around.
        let (section, rest) = key.split_once('.').unwrap_or((&key, ""));
        let section = section.strip_suffix("-settings").unwrap_or(section);
        let name = format!("{section}.{rest}");
        let switch = value.parse::<bool>();
        let mut problem = |what| lost.push(file.problem(&key, line, what));
        let other = OTHERS.iter().find(|(other, ..)| *other == name);
        if value.is_empty() {
        } else if let Some((_, usual, why)) = other {
            if value != *usual {
                problem(Message::new(*why));
            }
        } else if let Some(flag) = name.strip_prefix(CONTROL).and_then(extra_flag) {
            match switch {
                Ok(true) => off.retain(|name| *name != flag),
                Ok(false) if !off.contains(&flag) => off.push(flag),
                Ok(false) => {}
                Err(_) => problem(Message::new("import.why.wrong").arg(value)),
            }
        } else if let Some((_, own)) = NAMES.iter().find(|(there, _)| *there == name) {
            let written = match switch {
                Ok(is_on) => is_on.to_string(),
                Err(_) => format!("{:?}", value.to_ascii_lowercase()),
            };
            match options::with(&settings, own, &written) {
                Some(new) => settings = new,
                None => problem(Message::new("import.why.wrong").arg(value)),
            }
        } else {
            problem(Message::new("import.why.unknown"));
        }
    }
    settings.extra_flags.switched_off = SwitchedOff::new(off);
    settings
}

/// The name here of a flag there.
fn extra_flag(name: &str) -> Option<&'static str> {
    let renamed = RENAMED.iter().find(|(old, _)| *old == name);
    let name = renamed.map_or(name, |(_, new)| new);
    Flag::extra_names().find(|known| *known == name)
}
