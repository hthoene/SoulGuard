//! `/soulguard report`: a file for whoever helps with a problem. It holds nothing about persons:
//! no names, also not of worlds, regions and groups, no addresses and nothing an admin has
//! written.

use std::fmt::Write as _;
use std::time::SystemTime;

use soulguard_core::flag::Flag;
use soulguard_core::settings::Settings;
use soulguard_core::view::World;
use soulkit::command::Outcome;
use soulkit::command::caller::About;
use soulkit::files::time_name;
use soulkit::message::Message;
use soulkit::report::{AboutServer, begin, differences};

use super::SOULGUARD;
use crate::seen::Seen;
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
    let mut out = begin("soulguard", about, server);
    let view = &seen.view;
    out.push_str("\n# What differs from the defaults.\n[settings]\n");
    differences(&mut out, &Settings::default(), &*view.settings);
    for (number, world) in view.worlds().enumerate() {
        about_world(&mut out, number, world);
        differences(&mut out, &*view.settings, &*world.settings);
    }
    seen.server.troubles().write(&mut out);
    out
}

fn about_world(out: &mut String, number: usize, world: &World) {
    // Writing to a text cannot fail.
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

#[cfg(test)]
mod tests {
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
            "what = \"saving regions\"\nkind = \"PermissionDenied\"\ntimes = 1\n",
        ] {
            assert!(report.contains(part), "{part} is missing:\n{report}");
        }
        for name in ["Kim", "kim", "inn", "Hello", "friends", "example", "nether"] {
            assert!(!report.contains(name), "{name} stands in it:\n{report}");
        }
    }
}
