//! The settings of the add-on for extra flags, `config-wgefp.yml` beside the old `config.yml`.

use soulkit::files::Problem;
use soulkit::message::Message;

use super::options::Options;
use crate::flag::Flag;
use crate::settings::{Settings, SwitchedOff};

/// Below this each flag is switched on or off.
const CONTROL: &str = "all-flags-control.";
const TELEPORTS: &str = "all-flags-control.teleport-on-exit-ignore-teleports";
const GODMODE: &str = "godmode.auto-give-godmode-region-left";

/// Flags with another name there.
const RENAMED: &[(&str, &str)] = &[
    ("chambered-ender-pearl", "chambered-enderpearl"),
    ("deny-mob-spawn", "deny-mobspawn"),
];

/// Settings that do not exist here: the name, the value nobody has to know about, and the reason.
const OTHERS: &[(&str, &str, &str)] = &[
    (
        "all-flags-control.check-order",
        "allow-first",
        "import.why.later",
    ),
    (
        "all-flags-control.papi-placeholders",
        "false",
        "import.why.later",
    ),
    (
        "permit-workbenches.permit-workbench-block-placement-too",
        "false",
        "import.why.later",
    ),
    (
        "permit-workbenches.permit-all-includes-enderchest",
        "false",
        "import.why.later",
    ),
    (
        "allow-block-place.require-membership",
        "false",
        "import.why.later",
    ),
    (
        "allow-block-break.require-membership",
        "false",
        "import.why.later",
    ),
    (
        "allow-block-break.waterlogged-material-check",
        "both",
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
    let extra = &mut settings.extra_flags;
    let mut off = extra.switched_off.names().to_vec();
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
        } else if name == GODMODE || name == TELEPORTS {
            let own = if name == GODMODE {
                &mut extra.godmode_returns
            } else {
                &mut extra.teleport_on_exit_ignores_teleports
            };
            match switch {
                Ok(is_on) => *own = is_on,
                Err(_) => problem(Message::new("import.why.wrong").arg(value)),
            }
        } else {
            problem(Message::new("import.why.unknown"));
        }
    }
    extra.switched_off = SwitchedOff::new(off);
    settings
}

/// The name here of a flag there.
fn extra_flag(name: &str) -> Option<&'static str> {
    let renamed = RENAMED.iter().find(|(old, _)| *old == name);
    let name = renamed.map_or(name, |(_, new)| new);
    Flag::extra_names().find(|known| *known == name)
}
