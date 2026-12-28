//! `/soulguard import`: takes over the folder of the plugin admins come from.

use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use soulguard_core::import::{Lost, Merged, Named, NewBlacklist, NewSettings, Old, Plan, PlannedWorld, Stop, find};
use soulguard_core::region::RegionId;
use soulkit::arguments;
use soulkit::command::kind::Word;
use soulkit::command::{Caller, Fault, Kind, Offers, Optional, Setting, Switch};
use soulkit::config::reloaded;
use soulkit::files::Problem;
use soulkit::message::Message;

use super::SOULGUARD;
use crate::seen::Seen;
use crate::{later, Command, SoulGuard, look};

/// The folder if none is named.
const FOLDER: &str = "WorldGuard";

/// Regions named in one line of the answer; the file with everything names all of them.
const REGIONS: usize = 5;
/// Lines about what is lost in the answer.
const LINES: usize = 15;

arguments! {
    struct Input for SoulGuard {
        folder: Option<String> = Optional(Word),
        worlds: Option<Named> = Setting('w', Worlds),
        only_shows: bool = Switch('n'),
        force: bool = Switch('f'),
    }
}

pub const COMMAND: Command = Command::new(&["import"], "soulguard.import", |given, call| {
    let input = Input::read(given)?;
    let work = Message::new("admin.running.import");
    Ok(later(call.own(), work, move |caller| {
        Ok(import(caller.own(), &input)?.into())
    }))
})
.within(&SOULGUARD)
.text("admin.import")
.takes(Input::PARAMS);

/// Which old world is which one here: `old=new`, several with commas. `old=` leaves one out.
#[derive(Clone, Copy, Debug)]
struct Worlds;

impl Kind<SoulGuard> for Worlds {
    type Value = Named;

    fn parse(&self, text: &str, caller: &dyn Caller<SoulGuard>) -> Result<Named, Fault> {
        let mut named = Named::new();
        let mut start = 0;
        for part in text.split(',') {
            let at = start..start + part.len();
            start = at.end + 1;
            let wrong = |key| Fault::new(at.clone(), Message::new(key));
            let (old, new) = part
                .split_once('=')
                .filter(|(old, _)| !old.is_empty())
                .ok_or_else(|| wrong("admin.import.worlds"))?;
            let world = caller.own().view.find(new);
            if world.is_none() && !new.is_empty() {
                return Err(wrong("common.unknown-world"));
            }
            named.push((old.to_owned(), world.map(|world| Arc::clone(&world.name))));
        }
        Ok(named)
    }

    fn suggest(&self, caller: &dyn Caller<SoulGuard>, offers: &mut Offers<'_>) {
        let Some((before, _)) = offers.typed.rsplit_once('=') else {
            return;
        };
        let before = before.to_owned();
        for world in caller.own().view.worlds() {
            offers.add(&format!("{before}={}", world.name));
        }
    }

    fn explain(&self) -> Message {
        Message::new("admin.import.worlds")
    }
}

/// Off the tick: reads files, and waits for them.
fn import(seen: &Seen, input: &Input) -> Result<Vec<Message>, Message> {
    let own = seen.server.folder();
    let folder = input.folder.as_deref().unwrap_or(FOLDER);
    // Beside our folder, in it or anywhere.
    let beside = seen.server.plugins().map(|plugins| plugins.join(folder));
    let others = [own.join(folder), PathBuf::from(folder)];
    let places = beside.into_iter().chain(others);
    let Some(folder) = find(places) else {
        let why = if seen.server.may_read(folder) {
            "admin.import.no-folder"
        } else {
            "admin.import.needs-grant"
        };
        return Err(Message::new(why).arg(folder));
    };
    let plan = Old::open(&folder).map_err(Stop::Files);
    let named = input.worlds.as_ref();
    let plan = plan
        .and_then(|old| Plan::new(&old, &own, &seen.view, named.unwrap_or(&Named::new())));
    let plan = match plan {
        Ok(plan) => plan,
        Err(stop) => return Ok(stopped(stop)),
    };
    let taken: Vec<_> = plan
        .worlds
        .iter()
        .filter(|world| !world.before.is_empty() && !world.after.is_nothing())
        .map(|world| &*world.name)
        .collect();
    let is_refused = !input.force && !taken.is_empty();
    if is_refused && !input.only_shows {
        return Err(Message::new("admin.import.exists").arg(look::list(taken, "region.nobody")));
    }

    let mut lost = losses(&plan);
    let mut lines = vec![look::heading(
        Message::new("admin.import.title").arg(folder.display().to_string()),
    )];
    let mut problems = Vec::new();
    if !input.only_shows {
        problems = write_settings(seen, &plan, &mut lost)?;
        problems.extend(put_regions(seen, &plan.worlds));
    }
    lines.extend(plan.worlds.iter().map(|world| about(&world.name, &world.after)));
    for name in &plan.without_world {
        lines.push(look::warning(
            Message::new("admin.import.no-world").arg(name.as_str()),
        ));
    }
    lines.extend(plan.settings.iter().map(settings_line));
    lines.extend(plan.blacklists.iter().map(blacklist_line));
    let at_start: Vec<_> = plan.settings.iter().flat_map(NewSettings::at_start).collect();
    // Otherwise the settings that were read again have said so.
    if input.only_shows && !at_start.is_empty() {
        lines.push(look::hint(
            Message::new("admin.restart").arg(at_start.join(", ")),
        ));
    }
    if plan.worlds.is_empty() && plan.settings.is_empty() && plan.blacklists.is_empty() {
        lines.push(Message::new("admin.import.nothing"));
    }
    lines.extend(problems);
    let report = report(seen, &lines, &lost);
    lines.extend(shortened(&lost));
    lines.extend(report);
    if input.only_shows {
        lines.push(Message::new("admin.import.only-shown"));
        if is_refused {
            lines.push(look::warning(
                Message::new("admin.import.needs-force").arg(look::list(taken, "region.nobody")),
            ));
        }
    } else {
        lines.push(look::hint(Message::new("admin.import.permissions")));
    }
    Ok(lines)
}

/// Why nothing has changed.
fn stopped(stop: Stop) -> Vec<Message> {
    let mut lines = match stop {
        Stop::Files(problems) => problems.iter().map(Problem::message).collect(),
        Stop::Closed(name) => vec![look::warning(Message::new("region.closed").arg(&*name))],
        Stop::Twice(name) => {
            vec![look::warning(Message::new("admin.import.twice").arg(&*name))]
        }
    };
    lines.push(look::warning(Message::new("admin.import.stopped")));
    lines
}

/// The settings and blacklists come first, so that the regions protect in the way they are meant to from the
/// beginning. Answers why they do not count, if a file has other mistakes.
fn write_settings(
    seen: &Seen,
    plan: &Plan,
    lost: &mut Vec<Loss>,
) -> Result<Vec<Message>, Message> {
    let failed = |file: &str, error: &io::Error| {
        Message::new("admin.import.not-written")
            .arg(file)
            .arg(error.to_string())
    };
    for list in &plan.blacklists {
        list.write().map_err(|error| failed(&list.file, &error))?;
    }
    for file in &plan.settings {
        let left = file.write().map_err(|error| failed(&file.file, &error))?;
        for key in left {
            let value = file.values.iter().find(|(other, _)| *other == key);
            let value = value.map_or("", |(_, value)| value);
            let what = Message::new("admin.import.by-hand").arg(value);
            lost.push(Loss::line(settings_entry(&file.file, &key, what)));
        }
    }
    if plan.settings.is_empty() && plan.blacklists.is_empty() {
        return Ok(Vec::new());
    }
    let renewed = seen.server.renew_settings();
    let notes = renewed.notes.iter().map(Problem::message).map(look::hint);
    let mut lines: Vec<_> = notes.collect();
    if !renewed.problems.is_empty() {
        lines.extend(reloaded(&renewed.problems, &[]));
    }
    Ok(lines)
}

fn settings_entry(file: &str, key: &str, what: Message) -> Message {
    Message::new("admin.import.entry")
        .arg(file)
        .arg(key)
        .arg(look::hint(what))
}

/// Puts the regions into force and into the files. Answers what went wrong.
fn put_regions(seen: &Seen, worlds: &[PlannedWorld]) -> Vec<Message> {
    let put = |world: &PlannedWorld| {
        if world.after.added == 0 {
            return Ok(());
        }
        if !world.before.is_empty() {
            seen.server.back_up(world.key)?;
        }
        seen.change(world.key, |regions| {
            *regions = if regions.is_same(&world.before) {
                world.after.regions.clone()
            } else {
                world.again(regions, &seen.view).regions
            };
            Ok(())
        })?;
        // The regions are in the file before anybody reads that they are there.
        seen.server.back_up(world.key)
    };
    let failed = worlds.iter().filter_map(|world| put(world).err());
    failed.map(look::warning).collect()
}

/// How many regions of a world come over.
fn about(world: &str, after: &Merged) -> Message {
    let line = |key: &'static str| Message::new(key).arg(world);
    if after.is_nothing() {
        line("admin.import.no-regions")
    } else if after.same == 0 {
        line("admin.import.regions").arg(after.added)
    } else {
        line("admin.import.more-regions")
            .arg(after.added)
            .arg(after.same)
    }
}

fn settings_line(new: &NewSettings) -> Message {
    let values = new.values.iter();
    let values: Vec<_> = values.map(|(key, value)| format!("{key} = {value}")).collect();
    Message::new("admin.import.settings")
        .arg(new.file.as_str())
        .arg(values.join(", "))
}

fn blacklist_line(new: &NewBlacklist) -> Message {
    Message::new("admin.import.blacklist")
        .arg(&*new.world)
        .arg(new.sections)
}

/// Something that is not taken over.
struct Loss {
    /// In the answer.
    short: Message,
    /// In the file.
    long: Message,
}

impl Loss {
    fn line(line: Message) -> Self {
        Self {
            short: line.clone(),
            long: line,
        }
    }

    fn of_regions(world: &str, lost: &Lost) -> Self {
        let line = |most: usize| {
            let names = lost.regions.iter().map(RegionId::as_str);
            let what = if lost.what.is_empty() {
                look::hint(lost.why.clone())
            } else {
                Message::join([
                    Message::text(format!("{}: ", lost.what)),
                    look::hint(lost.why.clone()),
                ])
            };
            Message::new("admin.import.in-regions")
                .arg(world)
                .arg(what)
                .arg(lost.regions.len())
                .arg(look::first(names, most))
        };
        Self {
            short: line(REGIONS),
            long: line(usize::MAX),
        }
    }
}

fn losses(plan: &Plan) -> Vec<Loss> {
    let mut lost = Vec::new();
    for world in &plan.worlds {
        let of_world = world.after.lost.iter();
        lost.extend(of_world.map(|lost| Loss::of_regions(&world.name, lost)));
    }
    let settings = plan.lost.iter();
    lost.extend(settings.map(|problem| Loss::line(problem.message())));
    lost
}

/// The first of what is lost.
fn shortened(lost: &[Loss]) -> Vec<Message> {
    if lost.is_empty() {
        return vec![Message::new("admin.import.complete")];
    }
    let mut lines = vec![look::warning(
        Message::new("admin.import.lost").arg(lost.len()),
    )];
    let shown = lost.iter().take(LINES);
    lines.extend(shown.map(|loss| look::warning(loss.short.clone())));
    if lost.len() > LINES {
        lines.push(look::warning(
            Message::new("store.more").arg(lost.len() - LINES),
        ));
    }
    lines
}

/// Writes everything into a file and says where that is.
fn report(seen: &Seen, lines: &[Message], lost: &[Loss]) -> Option<Message> {
    if lost.is_empty() {
        return None;
    }
    let title = Message::new("admin.import.lost").arg(lost.len());
    let lost = lost.iter().map(|loss| loss.long.clone());
    let all: Vec<_> = lines.iter().cloned().chain([title]).chain(lost).collect();
    Some(match seen.server.write_report(&all) {
        Ok(file) => look::hint(Message::new("admin.import.report").arg(file)),
        Err(why) => look::warning(why),
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use soulkit::testing::folder;

    use crate::testing::{Town, lines};

    const REGIONS: &str = "\
regions:
  town:
    type: cuboid
    min: {x: 0, y: 0, z: 0}
    max: {x: 9, y: 9, z: 9}
    flags: {pvp: deny, worth: 5, teleport: {world: old, x: 1.0, y: 2.0, z: 3.0}}
  inn: {type: cuboid, min: {x: 1, y: 1, z: 1}, max: {x: 2, y: 2, z: 2}, parent: town}
";

    /// A town whose plugins lie in a folder, with an old one beside ours.
    fn town(name: &str, world: &str, config: &str) -> (Town, std::path::PathBuf) {
        let plugins = folder(name);
        let old = plugins.join("WorldGuard");
        fs::create_dir_all(old.join("worlds").join(world)).unwrap();
        fs::create_dir_all(plugins.join("soulguard")).unwrap();
        fs::write(old.join("config.yml"), config).unwrap();
        fs::write(old.join("worlds").join(world).join("regions.yml"), REGIONS).unwrap();
        let town = Town::new();
        town.lies_in(&plugins.join("soulguard"));
        (town, plugins)
    }

    fn config(plugins: &Path) -> String {
        fs::read_to_string(plugins.join("soulguard/config.toml")).unwrap_or_default()
    }

    #[test]
    fn regions_and_settings_come_over_and_what_is_lost_is_named() {
        let settings = "regions:\n  high-frequency-flags: true\nsummary-on-start: false\n";
        let (town, plugins) = town("import", "old", settings);
        assert_eq!(
            lines("/soulguard import -n", &town.console())[1],
            "The old world old has no world with its name here. -w old=<name> says which one it is, -w old= leaves it out."
        );
        assert_eq!(town.show("town"), "none");

        let shown = lines("/soulguard import -n -w old=world", &town.console());
        assert!(shown.contains(&"Nothing has changed yet.".to_owned()), "{shown:#?}");
        assert_eq!((town.show("town").as_str(), config(&plugins)), ("none", String::new()));

        let told = lines("/soulguard import -w old=world", &town.console());
        assert_eq!(
            told[1..],
            [
                "world: regions taken over: 2.",
                "config.toml: regions.high-frequency-flags = true",
                "Not taken over, or without effect here: 2",
                "world: worth: SoulGuard does not know this flag. It stays in the file. Regions: town",
                "WorldGuard/config.yml:3: summary-on-start: SoulGuard says one line on the console and sends no statistics.",
                "The whole list is in import-report.txt.",
                "Permissions begin with soulguard. now instead of worldguard., otherwise they have the same names.",
            ]
        );
        assert_eq!(
            town.show("town"),
            "town 0,0,0 9,9,9 pvp=deny teleport=1,2,3,0,0"
        );
        assert_eq!(town.show("inn"), "inn 1,1,1 2,2,2 parent town");
        assert!(config(&plugins).ends_with("high-frequency-flags = true\n"));
        assert!(town.report().contains("worth"));

        // Again.
        let refused = lines("/soulguard import -w old=world", &town.console());
        assert_eq!(
            refused,
            ["There are regions already: world. Nothing has changed; -f adds the missing ones and never replaces one."]
        );
        let again = lines("/soulguard import -f -w old=world", &town.console());
        assert_eq!(again[1], "world: regions taken over: 0, here already: 2.");
    }

    #[test]
    fn a_broken_file_changes_nothing() {
        let settings = "regions: {high-frequency-flags: true}\n";
        let (town, plugins) = town("import-broken", "world", settings);
        let file = plugins.join("WorldGuard/worlds/world/regions.yml");
        fs::write(&file, REGIONS.replace("type: cuboid,", "")).unwrap();
        let told = lines("/soulguard import", &town.console());
        assert!(told[0].starts_with("WorldGuard/worlds/world/regions.yml:7: inn: "), "{told:?}");
        assert_eq!(told[1], "Nothing has changed.");
        assert_eq!((town.show("town").as_str(), config(&plugins)), ("none", String::new()));

        fs::write(&file, REGIONS).unwrap();
        fs::write(plugins.join("WorldGuard/config.yml"), "regions: {sql: {use: true}}").unwrap();
        let told = lines("/soulguard import", &town.console());
        assert!(told[0].contains("/rg migratedb mysql yaml"), "{told:?}");
        assert_eq!(town.show("town"), "none");
    }

    #[test]
    fn the_folder_and_the_worlds_have_to_be_there() {
        let town = Town::new();
        town.lies_in(&folder("import-none"));
        let told = lines("/soulguard import", &town.console());
        assert!(told[0].starts_with("There is no folder WorldGuard"), "{told:?}");
        let told = lines("/soulguard import -w old=moon", &town.console());
        assert_eq!(told[0], "No loaded world has this name.");
        let told = lines("/soulguard import -w old", &town.console());
        assert_eq!(told[0], "old=new, several with commas; old= leaves a world out");
    }
}
