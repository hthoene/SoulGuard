//! The settings of the server and of its worlds: how they are read, and how they come into force.

use std::convert::Infallible;
use std::path::PathBuf;
use std::sync::{Arc, MutexGuard};

use soulguard_commands::Worlds as Which;
use soulguard_commands::seen::Renewed;
use soulguard_core::blacklist::{self, Blacklist, Section};
use soulguard_core::set::RegionSet;
use soulguard_core::settings::{self, Blocks, Settings};
use soulguard_core::view::World;
use soulkit::config::{Current, Own};
use soulkit::files::Problem;
use soulkit::message::Message;
use soulkit_server::sdk::{self, raw};

use super::{Shared, Worlds, handle, lock};
use crate::handler::weather;
use crate::source::Server;

/// Settings and the blocks they name, and the blacklist of a world.
#[derive(Clone)]
struct Read {
    settings: Arc<Settings>,
    own: Option<Arc<Own>>,
    blocks: Arc<Blocks>,
    blacklist: Option<Arc<Blacklist>>,
}

impl Read {
    fn put(&self, world: &mut World) {
        world.settings = Arc::clone(&self.settings);
        world.own.clone_from(&self.own);
        world.blocks = Arc::clone(&self.blocks);
        world.blacklist.clone_from(&self.blacklist);
    }
}

/// Which blacklist a world gets.
enum Listed {
    /// The one with these sections; `None`: there is no file.
    Read(Option<Vec<Section>>),
    /// The one it has.
    Same,
}

/// What the files of a world say.
struct InFiles {
    name: Arc<str>,
    own: Option<Own>,
    blacklist: Listed,
}

/// Worlds whose settings want regions now, or none any more.
#[derive(Default)]
struct Switched {
    on: Vec<Arc<str>>,
    /// With what still has to be saved.
    off: Vec<(Arc<str>, RegionSet)>,
}

impl Switched {
    /// Before a world gets other settings: closes it if its regions have to be read first, and
    /// takes them out if there are to be none.
    fn note(&mut self, world: &mut World, new: &Settings) {
        let is_on = new.regions.enable;
        if world.settings.regions.enable == is_on {
            return;
        }
        let name = Arc::clone(&world.name);
        let regions = std::mem::take(&mut world.regions);
        if is_on {
            self.on.push(name);
        } else if world.is_open {
            self.off.push((name, regions));
        }
        world.is_open = !is_on;
    }
}

impl Worlds {
    /// Reads the settings of the server and of all worlds again and puts them into force at once,
    /// unless a file has a mistake: then all stay as they are. Touches files.
    pub fn renew_settings(&self) -> Renewed {
        let renewed = self.shared.renew_settings();
        if renewed.problems.is_empty() {
            self.shared.changers.settings_read();
            self.settle();
        }
        renewed
    }

    /// What follows from other settings.
    fn settle(&self) {
        for world in self.view().worlds() {
            weather::settle(self, handle(world.key));
        }
        self.saving.ask();
    }

    /// The settings of the server, with their file.
    pub fn current(&self) -> &Arc<Current<Settings>> {
        &self.shared.current
    }

    /// Puts the settings of the server into force after somebody has changed them there. What
    /// somebody has written into the files of worlds meanwhile waits until they are read again.
    /// Not on a thread that ticks.
    pub fn follow_settings(&self) {
        let reading = lock(&self.shared.reading);
        let view = self.view();
        let worlds = view.worlds().map(|world| InFiles {
            name: Arc::clone(&world.name),
            own: world.own.as_deref().cloned(),
            blacklist: Listed::Same,
        });
        self.shared.put_and_tell(worlds.collect());
        drop(reading);
        self.settle();
    }

    /// Keeps the settings of worlds as they are until it is dropped. Never for whoever owns one.
    pub fn hold_settings(&self) -> MutexGuard<'_, ()> {
        lock(&self.shared.reading)
    }

    /// Puts what these worlds say themselves into force. Belongs behind [`Self::hold_settings`].
    pub fn put_own(&self, worlds: impl IntoIterator<Item = (Arc<str>, Option<Own>)>) {
        let worlds = worlds.into_iter().map(|(name, own)| InFiles {
            name,
            own,
            blacklist: Listed::Same,
        });
        self.shared.put_and_tell(worlds.collect());
        self.settle();
    }

    /// The file with the settings of the world with this name, and its folder as problems name it.
    pub fn settings_file(&self, name: &str) -> (PathBuf, String) {
        let (folder, shown) = self.shared.folder_of(name);
        (folder.join(settings::FILE), shown)
    }
}

impl Shared {
    /// The blocks these settings name. Adds which of them, and of the effects, the server does not
    /// have, and which settings do nothing yet.
    fn find_blocks(settings: &Settings, file: &str, notes: &mut Vec<Problem>) -> Arc<Blocks> {
        let states = (0..).map_while(|state| raw::blocks::state_text(state).ok());
        let (blocks, unknown) = Blocks::find(settings, states);
        let effects = &settings.gameplay.block_potions;
        let known = if effects.is_empty() {
            Vec::new()
        } else {
            sdk::registry_entries("minecraft:mob_effect").unwrap_or_default()
        };
        let effects = effects.iter().filter(|name| !known.contains(name));
        let problem = |key, name| Problem::of(file, Message::new(key).arg(name));
        let blocks_missing = unknown
            .into_iter()
            .map(|name| problem("store.unknown-block", name));
        let effects_missing = effects.map(|name| problem("store.unknown-effect", name.clone()));
        let waiting =
            settings::waiting(settings).map(|name| problem("store.waits", name.to_owned()));
        notes.extend(blocks_missing.chain(effects_missing).chain(waiting));
        Arc::new(blocks)
    }

    /// The blocks the settings of the server name.
    pub(super) fn blocks(&self) -> Arc<Blocks> {
        if let Some(blocks) = &*lock(&self.blocks) {
            return Arc::clone(blocks);
        }
        // Asks the server, so without the lock.
        let mut notes = Vec::new();
        let settings = Arc::clone(&self.state.read().settings);
        let blocks = Self::find_blocks(&settings, settings::FILE, &mut notes);
        self.log(&notes);
        Arc::clone(lock(&self.blocks).get_or_insert(blocks))
    }

    /// The settings of a world with their blocks, which are those of the server if nothing differs from
    /// it. The blacklist is still missing.
    fn find(
        server: &Read,
        (settings, own): (Settings, Option<Own>),
        shown: &str,
        notes: &mut Vec<Problem>,
    ) -> Read {
        let own = own.map(Arc::new);
        if settings == *server.settings {
            return Read {
                own,
                ..server.clone()
            };
        }
        let file = format!("{shown}/{}", settings::FILE);
        let blocks = Self::find_blocks(&settings, &file, notes);
        Read {
            settings: Arc::new(settings),
            own,
            blocks,
            blacklist: None,
        }
    }

    /// The blacklist of a world with these settings, from the sections of its file.
    fn find_blacklist(
        settings: &Settings,
        sections: Option<Vec<Section>>,
        shown: &str,
        notes: &mut Vec<Problem>,
    ) -> Option<Arc<Blacklist>> {
        let is_whitelist = settings.blacklist.use_as_whitelist;
        let sections = sections.unwrap_or_default();
        if sections.is_empty() {
            if is_whitelist {
                // Otherwise nobody could do anything, not even an admin.
                let what = Message::new("listed.empty-whitelist");
                notes.push(Problem::of(format!("{shown}/{}", blacklist::FILE), what));
            }
            return None;
        }
        let (list, unknown) = Blacklist::new(sections, is_whitelist, &Server, shown);
        notes.extend(unknown);
        Some(Arc::new(list))
    }

    fn renew_settings(&self) -> Renewed {
        let _reading = lock(&self.reading);
        let mut worlds = Vec::new();
        let mut problems = self.current.reload_with(|server| {
            let mut problems = Vec::new();
            for name in self.named(&Which::All) {
                let (folder, shown) = self.folder_of(&name);
                let (_, own, wrong) = settings::load_world(server, &folder, &shown);
                problems.extend(wrong);
                let (blacklist, wrong) = blacklist::load(&folder, &shown);
                problems.extend(wrong);
                worlds.push(InFiles {
                    name,
                    own,
                    blacklist: Listed::Read(blacklist),
                });
            }
            problems
        });
        if !problems.iter().all(Problem::is_notice) {
            return Renewed {
                problems,
                ..Renewed::default()
            };
        }
        let notes = self.put(worlds);
        lock(&self.noted).clone_from(&notes);
        problems.extend(notes);
        Renewed {
            notes: problems,
            ..Renewed::default()
        }
    }

    /// The same as [`Self::put`], and tells the console what it has not been told yet.
    fn put_and_tell(&self, worlds: Vec<InFiles>) {
        let notes = self.put(worlds);
        let mut noted = lock(&self.noted);
        let new = notes.into_iter().filter(|note| !noted.contains(note));
        let new: Vec<_> = new.collect();
        self.log(&new);
        noted.extend(new);
    }

    /// Puts the settings of the server and those of these worlds into force at once. Answers what
    /// does not work. Only while [`Self::reading`] is locked.
    fn put(&self, worlds: Vec<InFiles>) -> Vec<Problem> {
        let mut notes = Vec::new();
        let settings = self.current.get();
        let view = self.state.get();
        let server = Read {
            blocks: Self::find_blocks(&settings, settings::FILE, &mut notes),
            settings,
            own: None,
            blacklist: None,
        };
        let worlds: Vec<_> = worlds
            .into_iter()
            .map(
                |InFiles {
                     name,
                     own,
                     blacklist,
                 }| {
                    let (folder, shown) = self.folder_of(&name);
                    let over = own.as_ref().map(|own| own.over(&*server.settings, &shown));
                    let settings = match over {
                        Some(Ok((settings, _))) => settings,
                        // It was fine when it was read.
                        Some(Err(wrong)) => {
                            notes.extend(wrong);
                            Settings::clone(&server.settings)
                        }
                        None => Settings::clone(&server.settings),
                    };
                    let mut read = Self::find(&server, (settings, own), &shown, &mut notes);
                    let now = view.find(&name);
                    let is_whitelist = |settings: &Settings| settings.blacklist.use_as_whitelist;
                    let same = now
                        .filter(|now| is_whitelist(&now.settings) == is_whitelist(&read.settings));
                    let blacklist = match (blacklist, same) {
                        (Listed::Read(sections), _) => Ok(sections),
                        (Listed::Same, Some(now)) => Err(now.blacklist.clone()),
                        // It works another way now, so it is made anew.
                        (Listed::Same, None) => match blacklist::load(&folder, &shown) {
                            (sections, wrong) if wrong.iter().all(Problem::is_notice) => {
                                Ok(sections)
                            }
                            (_, wrong) => {
                                notes.extend(wrong);
                                Err(now.and_then(|now| now.blacklist.clone()))
                            }
                        },
                    };
                    read.blacklist = match blacklist {
                        Ok(sections) => {
                            Self::find_blacklist(&read.settings, sections, &shown, &mut notes)
                        }
                        Err(list) => list,
                    };
                    (name, read)
                },
            )
            .collect();
        *lock(&self.blocks) = Some(Arc::clone(&server.blocks));
        let Ok(switched) = self.state.change(&self.handlers, |view| {
            let mut next = view.clone();
            next.settings = Arc::clone(&server.settings);
            let mut switched = Switched::default();
            for (name, read) in &worlds {
                let key = next.find(name).map(|world| world.key);
                if let Some(world) = key.and_then(|key| next.world_mut(key)) {
                    switched.note(world, &read.settings);
                    read.put(world);
                }
            }
            Ok::<_, Infallible>((next, switched))
        });
        for (name, regions) in switched.off {
            if let Some(world) = self.state.read().find(&name) {
                self.events.read(world.key);
            }
            *lock(&self.files(&name).left) = Some(regions);
        }
        for name in &switched.on {
            self.read_regions(name);
        }
        if let Some(texts) = self.texts.get() {
            texts.use_palette(server.settings.colors.palette());
            texts.use_name(&server.settings.messages.prefix);
            texts.use_default_language(&server.settings.messages.default_language);
        }
        notes
    }

    /// Reads the settings of a world that has come and puts them into force. Says what is wrong.
    pub(super) fn set_up(&self, name: &Arc<str>) {
        let _reading = lock(&self.reading);
        let (folder, shown) = self.folder_of(name);
        let server = Read {
            settings: Arc::clone(&self.state.read().settings),
            blocks: self.blocks(),
            own: None,
            blacklist: None,
        };
        let (settings, own, mut problems) = settings::load_world(&server.settings, &folder, &shown);
        let (blacklist, wrong) = blacklist::load(&folder, &shown);
        problems.extend(wrong);
        let mut read = Self::find(&server, (settings, own), &shown, &mut problems);
        read.blacklist = Self::find_blacklist(&read.settings, blacklist, &shown, &mut problems);
        self.log(&problems);
        // Without the world there is nothing to set.
        let _ = self.edit(name, |world| {
            read.put(world);
            Ok(())
        });
    }
}
