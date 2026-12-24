//! `/soulguard reload`: reads settings, texts and regions again.

use soulkit::config::reloaded;
use soulkit::files::Problem;
use soulkit::message::Message;

use super::SOULGUARD;
use crate::{Command, later, look};

pub const COMMAND: Command = Command::new(&["reload"], "soulguard.reload", |_, call| {
    let work = Message::new("admin.running.reload");
    Ok(later(call.own(), work, |caller| {
        let server = &caller.own().server;
        let renewed = server.renew_settings();
        let mut lines = reloaded(&renewed.problems, &caller.reload_texts());
        if !renewed.at_start.is_empty() {
            let names = renewed.at_start.join(", ");
            lines.push(look::hint(Message::new("admin.restart").arg(names)));
        }
        lines.extend(renewed.notes.iter().map(Problem::message).map(look::hint));
        lines.extend(server.renew_regions());
        Ok(lines.into())
    }))
})
.within(&SOULGUARD)
.text("admin.reload");

#[cfg(test)]
mod tests {
    use std::fs;

    use soulkit::testing::folder;

    use crate::testing::{Town, lines};

    #[test]
    fn a_wrong_file_changes_nothing_and_names_its_lines() {
        let town = Town::new();
        let own = folder("reload");
        town.lies_in(&own);
        let world = own.join("worlds/world");
        fs::create_dir_all(&world).unwrap();
        let reload = || lines("/soulguard reload", &town.console());
        let block_tnt = || town.look(|world| world.settings.ignition.block_tnt);

        fs::write(own.join("config.toml"), "ignition.block-tnt = true").unwrap();
        fs::write(world.join("config.toml"), "fire.nonsense = 1\nregions.wand = 5").unwrap();
        let told = reload();
        assert_eq!(told[0], "The settings have errors, so the old ones stay in force:");
        assert_eq!(told[1], "worlds/world/config.toml:1: fire.nonsense: There is no such setting.");
        assert!(told[2].starts_with("worlds/world/config.toml:2: regions.wand: "), "{told:?}");
        assert_eq!((told.len(), block_tnt()), (4, false));

        fs::write(world.join("config.toml"), "").unwrap();
        assert_eq!(
            reload(),
            ["Settings and texts are up to date.", "world is loaded. Regions: 0."]
        );
        assert!(block_tnt());

        // The plugin has written this line itself once.
        for value in ["true", "false"] {
            let gone = format!("regions.region-events = {value}");
            fs::write(own.join("config.toml"), format!("{gone}\nignition.block-tnt = true")).unwrap();
            fs::write(world.join("config.toml"), gone).unwrap();
            let told = reload();
            assert_eq!(told[0], "Settings and texts are up to date.");
            let noted = "config.toml:1: regions.region-events: This is no longer a setting, and the \
                 line does nothing. Players are followed for other plugins whenever one listens.";
            assert_eq!(told[1..3], [noted.to_owned(), format!("worlds/world/{noted}")]);
            assert!(block_tnt());
        }
        fs::write(world.join("config.toml"), "").unwrap();
        assert!(!lines("/soulguard running", &town.console())[0].contains("reload"));

        fs::write(own.join("config.toml"), "commands.familiar-names = false").unwrap();
        assert_eq!(reload()[1], "These take effect after a restart: commands.familiar-names");
        assert!(!block_tnt());
    }
}
