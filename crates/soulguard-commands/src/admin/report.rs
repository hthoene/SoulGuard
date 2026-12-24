//! `/soulguard report`: a file for whoever helps with a problem. It holds nothing about persons:
//! no names, also not of worlds, regions and groups, no addresses and nothing an admin has
//! written.

use std::fmt::Write as _;
use std::time::SystemTime;

use soulguard_core::flag::Flag;
use soulguard_core::settings::Settings;
use soulguard_core::store::time_name;
use soulguard_core::view::World;
use soulkit::command::Outcome;
use soulkit::command::caller::About;
use soulkit::config::Section as _;
use soulkit::message::Message;

use super::SOULGUARD;
use crate::seen::{AboutServer, Seen};
use crate::{Command, look};

pub const COMMAND: Command = Command::new(&["report"], "soulguard.report", |_, _| {
    Ok(Outcome::later(|caller| {
        let own = caller.own();
        let file = format!("reports/report-{}.toml", time_name(SystemTime::now()));
        let text = report(own, &caller.about(), &own.server.about());
        own.server.write(&file, &text)?;
        Ok(vec![
            Message::new("admin.report").arg(look::said(file)),
            look::hint(Message::new("admin.report.private")),
        ]
        .into())
    }))
})
.within(&SOULGUARD)
.text("admin.report");

fn report(seen: &Seen, about: &About, server: &AboutServer) -> String {
    let mut out = String::new();
    let view = &seen.view;
    // Writing to a text cannot fail.
    let _ = write!(
        out,
        "soulguard = {:?}\nbuild = {:?}\nserver = {:?}\nsystem = {:?}\nplayers = {}\n\n[plugins]\n",
        about.version, about.format, about.server, server.system, server.players
    );
    for (id, version) in &server.plugins {
        let _ = writeln!(out, "{id:?} = {version:?}");
    }
    out.push_str("\n# What differs from the defaults.\n[settings]\n");
    differences(&mut out, &Settings::default(), &view.settings);
    for (number, world) in view.worlds().enumerate() {
        about_world(&mut out, number, world);
        differences(&mut out, &view.settings, &world.settings);
    }
    out
}

fn about_world(out: &mut String, number: usize, world: &World) {
    let _ = write!(
        out,
        "\n[world-{number}]\nis-open = {}\nis-fire-stopped = {}\nregions = {}\n",
        world.is_open,
        world.is_fire_stopped,
        world.regions.len()
    );
    let _ = writeln!(out, "\n# In how many regions each flag is set.\n[world-{number}.flags]");
    for flag in Flag::all() {
        let regions = world.regions.iter();
        let count = regions.filter(|(_, region)| region.flags.get(flag).is_some()).count();
        if count > 0 {
            let _ = writeln!(out, "{flag} = {count}");
        }
    }
    let _ = writeln!(out, "\n# What differs from the server.\n[world-{number}.settings]");
}

/// The settings of `now` that are not as in `usual`.
fn differences(out: &mut String, usual: &Settings, now: &Settings) {
    for (usual, now) in usual.parts("").iter().zip(now.parts("")) {
        for entry in now.entries {
            let is_usual = usual
                .entries
                .iter()
                .any(|usual| usual.name == entry.name && usual.value == entry.value);
            if is_usual {
                continue;
            }
            let dot = if now.path.is_empty() { "" } else { "." };
            let value = if is_harmless(&entry.value) {
                &*entry.value
            } else {
                "\"changed\""
            };
            let _ = writeln!(out, "{}{dot}{} = {value}", now.path, entry.name);
        }
    }
}

/// Whether a value can tell nothing about anybody: a switch, a number, or ids of the game.
/// Everything else stays out, so that no new setting can betray something.
fn is_harmless(value: &str) -> bool {
    let is_id = |id: &str| {
        let id = id.trim().strip_prefix("\"minecraft:");
        id.and_then(|id| id.strip_suffix('"'))
            .is_some_and(|id| id.chars().all(|c| c.is_ascii_lowercase() || "_/".contains(c)))
    };
    let list = value.strip_prefix('[').and_then(|list| list.strip_suffix(']'));
    let mut ids = list.unwrap_or(value).split(',');
    matches!(value, "true" | "false" | "[]") || value.parse::<f64>().is_ok() || ids.all(is_id)
}

#[cfg(test)]
mod tests {
    use super::is_harmless;
    use crate::testing::{Town, lines};

    #[test]
    fn it_says_what_helps_and_nothing_about_persons() {
        let town = Town::new();
        town.region("kims-inn", 0, 9);
        lines("/rg flag kims-inn pvp deny", &town.anna());
        lines("/rg flag kims-inn greeting Hello from Kim", &town.anna());
        lines("/rg addowner kims-inn Kim g:friends", &town.anna());
        town.settings(|settings| {
            settings.regions.max_claim_volume = 77;
            settings.regions.wand = "minecraft:bone".to_owned();
            settings.host_keys.insert("Kim".to_owned(), "kim.example.org".to_owned());
        });
        let told = lines("/soulguard report", &town.anna());
        assert!(told[0].starts_with("The report is in reports/report-20"), "{told:?}");
        let report = town.written();
        for part in [
            "soulguard = \"1.2.3\"",
            "\"souledit\" = \"0.3.0\"",
            "[world-0]\nis-open = true",
            "regions = 1",
            "pvp = 1",
            "regions.max-claim-volume = 77",
            "regions.wand = \"minecraft:bone\"",
        ] {
            assert!(report.contains(part), "{part} is missing:\n{report}");
        }
        for name in ["Kim", "kim", "inn", "Hello", "friends", "example", "nether"] {
            assert!(!report.contains(name), "{name} stands in it:\n{report}");
        }
    }

    #[test]
    fn only_switches_numbers_and_ids_are_shown() {
        for value in ["true", "-5", "0.5", "[]", "\"minecraft:stone\"", "[\"minecraft:a\", \"minecraft:b_c\"]"] {
            assert!(is_harmless(value), "{value}");
        }
        for value in ["\"Kim\"", "[\"minecraft:a\", \"Kim\"]", "{ Kim = 5 }", "\"minecraft:a\", \"b", ""] {
            assert!(!is_harmless(value), "{value}");
        }
    }
}
