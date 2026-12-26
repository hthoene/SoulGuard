//! The settings of the server and of single worlds as pages of a panel. A change counts at once, as
//! after `/soulguard reload`. Who may make one is up to the panel, by the mark of each setting: there
//! is no command for it, only the files.

use std::collections::BTreeMap;
use std::io::{self, ErrorKind};
use std::path::PathBuf;
use std::sync::{Arc, MutexGuard};
use std::{fs, mem};

use soulguard_core::settings::{ONLY_SERVER, Settings};
use soulkit::config::Own;
use soulkit::files;
use soulkit::message::Message;
use soulkit_api::panel::{Block, Choice, Making, Mark, Noun, Options, Shape};
use soulkit_api::{Reason, Refused, Value as _};
use soulkit_server::Soon;
use soulkit_server::panel::{self, Ask, Beside, Found, No, Objects, OwnValues, Ready, Step, Table};
use soulkit_server::sdk::calls::Data;

use crate::worlds::Worlds;

/// What the page with the settings of the server is called, for ever.
pub const SETTINGS_PAGE: &str = "settings";
/// The same for those of single worlds.
pub const WORLDS_PAGE: &str = "worlds";

/// How many settings a world has of its own.
const COUNT: &str = "count";
/// Its id.
const WORLD: &str = "world";

/// The settings of the server. `then` puts them into force.
pub fn server(
    worlds: &Worlds,
    then: impl Fn() + Send + Sync + 'static,
) -> panel::Settings<Settings> {
    let said = worlds.clone();
    panel::Settings::new(SETTINGS_PAGE, "Settings", worlds.current())
        .words(move |message| {
            said.texts()
                .map_or_else(String::new, |texts| texts.plain(message))
        })
        .then(then)
}

/// A world that is loaded.
#[derive(Clone, Debug)]
pub struct Home {
    /// Its id.
    pub id: String,
    /// Its name in commands and files.
    pub name: Arc<str>,
    /// What it says itself of the settings in force.
    pub own: Option<Arc<Own>>,
}

/// Where the settings of worlds are. A test has no server.
pub trait Homes: Send + Sync + 'static {
    /// The worlds that are loaded.
    fn homes(&self) -> Vec<Home>;
    /// The settings of the server.
    fn server(&self) -> Arc<Settings>;
    /// The file with those of the world with this name, and its folder as problems name it.
    fn file(&self, name: &str) -> (PathBuf, String);
    /// Nobody else reads or changes settings of worlds until this is dropped.
    fn hold(&self) -> MutexGuard<'_, ()>;
    /// Puts what these worlds say themselves into force.
    fn put(&self, all: Vec<(Arc<str>, Option<Own>)>);
    /// A message as English text.
    fn say(&self, message: &Message) -> String;
}

impl Homes for Worlds {
    fn homes(&self) -> Vec<Home> {
        let view = self.view();
        let home = |world: &soulguard_core::view::World| {
            Some(Home {
                id: self.id(&world.name)?,
                name: Arc::clone(&world.name),
                own: world.own.clone(),
            })
        };
        view.worlds().filter_map(home).collect()
    }

    fn server(&self) -> Arc<Settings> {
        self.settings()
    }

    fn file(&self, name: &str) -> (PathBuf, String) {
        self.settings_file(name)
    }

    fn hold(&self) -> MutexGuard<'_, ()> {
        self.hold_settings()
    }

    fn put(&self, all: Vec<(Arc<str>, Option<Own>)>) {
        self.put_own(all);
    }

    fn say(&self, message: &Message) -> String {
        self.texts()
            .map_or_else(String::new, |texts| texts.plain(message))
    }
}

/// The settings of single worlds: each world with a file of its own is an object, named by its id.
pub fn worlds<H: Homes>(homes: H) -> Table<OfWorlds<H>> {
    let homes = Arc::new(OfWorlds(homes));
    let asked = Arc::clone(&homes);
    let help = "The world, such as minecraft:the_nether. It has to be loaded.";
    Table::new(WORLDS_PAGE, "Settings of worlds", homes)
        .info(|info| {
            let help = "What differs in single worlds. Everything else is as in the settings of the \
                        server.";
            info.help = Some(help.to_owned());
        })
        .object(|| 0, blocks)
        .noun(Noun::new("world", "worlds"), "All worlds are as the server.")
        .columns([WORLD, COUNT])
        .searched([WORLD])
        .can_make(Mark::Careful)
        .making(Making::new(help).title("World").options(WORLD))
        .can_remove(
            "Everything is as in the settings of the server there, at once. The file stays beside its \
             place, with .removed behind its name.",
        )
        .options(WORLD, move |options| asked.propose(options))
}

fn blocks() -> Vec<Block> {
    let own = OwnValues::<Settings>::blocks("the settings of the server", ONLY_SERVER);
    vec![
        Block::flags(
            "own",
            "What differs here",
            Noun::new("setting", "settings"),
            own,
        ),
        Block::section(
            "about",
            "About",
            [
                Block::field(WORLD, "World", Shape::world())
                    .options()
                    .mark(Mark::Locked),
                Block::field(COUNT, "Own settings", Shape::whole(0, i64::MAX)).mark(Mark::Locked),
            ],
        ),
    ]
}

/// The settings of single worlds, as objects.
#[derive(Debug)]
pub struct OfWorlds<H>(H);

type Values = OwnValues<Settings>;

/// A file that was changed, and what it was before; `None`: there was none.
type Changed = (PathBuf, Option<Vec<u8>>);

impl<H: Homes> OfWorlds<H> {
    fn home(&self, id: &str) -> Option<Home> {
        self.0.homes().into_iter().find(|home| home.id == id)
    }

    /// What the file of a world says itself; `None` without one.
    fn stored(&self, name: &str) -> Option<Own> {
        let (path, shown) = self.0.file(name);
        Own::load(&*self.0.server(), &path, &shown, ONLY_SERVER).1
    }

    /// The worlds without a file.
    fn propose(&self, options: &Options) -> Vec<Choice> {
        let typed = options.text.as_deref().unwrap_or_default();
        let typed = typed.trim().to_lowercase();
        let has = |text: &str| text.to_lowercase().contains(&typed);
        let homes = self.0.homes().into_iter();
        let homes = homes.filter(|home| home.own.is_none() && (has(&home.id) || has(&home.name)));
        homes
            .map(|home| Choice::new(home.id).title(&*home.name))
            .collect()
    }

    /// Writes the file of a world, and says what that has changed.
    fn write(
        &self,
        step: &Step<Values>,
        ready: &Ready<Values>,
        home: &Home,
    ) -> Result<Changed, Refused> {
        let (path, shown) = self.0.file(&home.name);
        let failed = |error: &io::Error| {
            if error.kind() == ErrorKind::ResourceBusy {
                let text = format!("{shown}/config.toml was edited just now: try it again");
                return Refused::new(Reason::Busy, text);
            }
            let text = format!("{shown}/config.toml cannot be written: {error}");
            Refused::new(Reason::NotSaved, text)
        };
        let old = match fs::read(&path) {
            Ok(old) => Some(old),
            Err(error) if error.kind() == ErrorKind::NotFound => None,
            Err(error) => return Err(failed(&error)),
        };
        let [from, to] = [&ready.before, &ready.after].map(|one| one.as_ref().map(Values::own));
        let server = self.0.server();
        let left = Own::change(&path, &*server, ONLY_SERVER, from.as_ref(), to.as_ref());
        if let Some(key) = left.map_err(|error| failed(&error))?.first() {
            let text = "the file is written in a way that leaves no place for it: change it there";
            return Err(step.refuse(ready, key, text));
        }
        Ok((path, old))
    }
}

/// Puts files back that were changed before one could not be.
fn put_back(changed: Vec<Changed>) {
    for (path, old) in changed {
        // It has worked a moment ago. If it does not now, reading the files again shows it.
        let _ = match old {
            Some(old) => files::write(&path, &old),
            None => fs::remove_file(&path),
        };
    }
}

/// What a world says itself once only these changes come into force: what somebody has written into
/// the file besides waits until it is read again.
fn in_force(live: Option<&Own>, ready: &Ready<Values>) -> Option<Own> {
    let after = ready.after.as_ref()?.own();
    let before = ready.before.as_ref().map(Values::own).unwrap_or_default();
    let mut own: BTreeMap<_, _> = live.into_iter().flat_map(Own::iter).collect();
    for (key, _) in before.iter().filter(|(key, _)| after.get(key).is_none()) {
        own.remove(key);
    }
    own.extend(
        after
            .iter()
            .filter(|(key, value)| before.get(key) != Some(*value)),
    );
    let own = own.into_iter();
    Some(
        own.map(|(key, value)| (key.to_owned(), value.to_owned()))
            .collect(),
    )
}

impl<H: Homes> Objects for OfWorlds<H> {
    type Object = Values;

    fn list(&self, ask: &Ask) -> Found<Values> {
        let all = self.0.homes().into_iter().filter_map(|home| {
            let values = Values::new(&self.stored(&home.name)?);
            Some((home.id.clone(), (home, values)))
        });
        let value = |(home, values): &(Home, Values), path: &str| match path {
            WORLD => Some(home.id.as_str().into()),
            COUNT => Some(count(&values.own())),
            path => match values.clone().into_data() {
                Data::Fields(mut fields) => fields.remove(path),
                _ => None,
            },
        };
        let found = ask.find_with(all, value, |id, (home, _), text| {
            id.contains(text) || home.name.to_lowercase().contains(text)
        });
        let objects = found.objects.into_iter();
        let mut answer = Found::new(objects.map(|(id, (_, values))| (id, values)).collect());
        (answer.next, answer.total) = (found.next, found.total);
        answer
    }

    fn get(&self, id: &str) -> Option<Values> {
        self.stored(&self.home(id)?.name).as_ref().map(Values::new)
    }

    fn beside(&self, id: &str) -> Beside {
        let Some(home) = self.home(id) else {
            return Beside::default();
        };
        let stored = self.stored(&home.name).unwrap_or_default();
        let live = home.own.as_deref().cloned().unwrap_or_default();
        let mut beside = Values::beside(&self.0.server(), &live, &stored);
        beside.derived = BTreeMap::from([
            (WORLD.to_owned(), id.into()),
            (COUNT.to_owned(), count(&stored)),
        ]);
        beside
    }

    fn name_new(&self, typed: &str, _: &BTreeMap<String, Data>) -> Option<String> {
        let typed = typed.trim();
        let homes = self.0.homes();
        let home = homes.iter().find(|home| home.id == typed);
        let named = || {
            homes
                .iter()
                .find(|home| home.name.eq_ignore_ascii_case(typed))
        };
        home.or_else(named).map(|home| home.id.clone())
    }

    fn apply(&self, step: &mut Step<Values>) -> Result<(), No> {
        let _held = self.0.hold();
        step.compare(|id| self.get(id))?;
        let server = self.0.server();
        let mut homes = Vec::new();
        for ready in step.wanted() {
            let missing = || step.refuse_whole(ready, "no world with this name is loaded");
            homes.push(self.home(&ready.name).ok_or_else(missing)?);
            let Some(after) = &ready.after else { continue };
            after.own().over(&*server, "").map_err(|wrong| {
                let (key, text) = wrong.first().map_or_else(Default::default, |wrong| {
                    (&*wrong.key, self.0.say(&wrong.what))
                });
                step.refuse(ready, key, text)
            })?;
        }
        let mut changed = Vec::new();
        let mut own = Vec::new();
        let all = step.take();
        for (ready, home) in all.iter().zip(homes) {
            match self.write(step, ready, &home) {
                Ok(done) => changed.push(done),
                Err(refused) => {
                    put_back(mem::take(&mut changed));
                    return Err(refused.into());
                }
            }
            own.push((home.name, in_force(home.own.as_deref(), ready)));
        }
        if !own.is_empty() {
            self.0.put(own);
        }
        Ok(())
    }

    fn saving(&self) -> Option<&Soon> {
        None
    }

    fn touches_files(&self) -> bool {
        true
    }

    fn title(&self, id: &str, _: &Values) -> Option<String> {
        self.home(id).map(|home| home.name.to_string())
    }
}

fn count(own: &Own) -> Data {
    Data::Int(i64::try_from(own.iter().len()).unwrap_or(i64::MAX))
}
