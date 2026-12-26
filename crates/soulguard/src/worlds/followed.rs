//! Regions follow what SoulWorlds does with worlds: they go aside with a world that is deleted on
//! purpose, come back with it, and are copied with it. That holds whatever
//! `regions.new-world-starts-empty` says, for here nobody has to guess whether it is another world.
//!
//! Without SoulWorlds nothing of this happens, and it costs nothing.

use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;

use soulguard_core::store::{OTHERS, bring, copy, part};
use soulkit::files::Problem;
use soulkit::message::{Message, Tone};
use soulkit_api::{Api, Event, Function, record};
use soulkit_server::sdk::{Concurrent, Load, Result, Uuid, scheduler};
use soulkit_server::worlds;

use super::{FOLDER, Shared, VANILLA, Worlds, lock};
use crate::plugin::SoulGuard;

record! {
    /// A world as SoulWorlds names it.
    pub struct Named {
        /// Its id.
        world: String,
        /// The UUID in its folder.
        identity: Option<Uuid>,
    }
}

record! {
    /// What has become of a world. SoulWorlds' docs/api.md describes it.
    pub struct Followed {
        /// What.
        change: String,
        /// Its id.
        world: String,
        /// The UUID in its folder.
        identity: Option<Uuid>,
        /// The one it is a copy of, or what it was called before it was deleted.
        from: Option<Named>,
        /// The one that had to go for it.
        left: Option<Named>,
        /// The number under which SoulWorlds waits. An older one does not.
        news: Option<u64>,
    }
}

record! {
    /// Something SoulWorlds has told.
    pub struct News {
        /// Its number.
        news: u64,
    }
}

static SOULWORLDS: Api = Api::new("soulworlds", (1, 0));
/// SoulWorlds keeps its work written down between the two, so after a crash it tells it again.
const WAIT: Function<News, ()> = Function::open("news.wait", "");
const DONE: Function<News, ()> = Function::open("news.done", "");

/// Hears it from SoulWorlds. In `load`.
pub fn listen(load: &mut Load<SoulGuard, Concurrent>) -> Result<()> {
    let event: Event<Followed> = Event::new("soulworlds:world-fields", "");
    event.listen(load, |plugin, ctx, change| {
        if ["cloned", "deleted", "restored", "exchanged"].contains(&change.change.as_str()) {
            if let Some(news) = change.news {
                // Without it only a crash at this moment would do harm.
                let _ = SOULWORLDS.call(ctx, &WAIT, News { news });
            }
            plugin.worlds.follow(Followed::clone(change))?;
        }
        Ok(())
    })?;
    Ok(())
}

fn number(identity: Option<Uuid>) -> Option<u128> {
    identity.map(Uuid::to_u128)
}

impl Worlds {
    /// Does it in the background, one after the other in the order in which it has happened.
    fn follow(&self, change: Followed) -> Result<()> {
        lock(&self.shared.followed).push_back(change);
        let shared = Arc::clone(&self.shared);
        scheduler::run_async(move || {
            let _following = lock(&shared.following);
            let next = lock(&shared.followed).pop_front();
            if let Some(change) = next {
                shared.follow(&change);
                if let Some(news) = change.news {
                    let _ = SOULWORLDS.call_from_thread(&DONE, News { news });
                }
            }
        })?;
        Ok(())
    }
}

impl Shared {
    fn follow(&self, change: &Followed) {
        let name = self.name_of(&change.world);
        let done = match (change.change.as_str(), number(change.identity)) {
            ("deleted", Some(gone)) => self.part(&name, gone, None),
            ("exchanged", Some(next)) => self.exchange(&name, next, change),
            ("restored", Some(next)) => match &change.from {
                Some(from) if number(from.identity) != Some(next) => self.copy(from, &name),
                Some(from) => self.bring(from, &name, next).map(|has_come| {
                    if has_come {
                        self.read_regions(&name);
                    }
                }),
                None => Ok(()),
            },
            ("cloned", _) => match &change.from {
                Some(from) => self.copy(from, &name),
                None => Ok(()),
            },
            _ => Ok(()),
        };
        if let Err(error) = done {
            self.log(&[self.failed(&name, &error)]);
        }
    }

    /// The name regions of a world go by, also of one that was never loaded here.
    fn name_of(&self, id: &str) -> Arc<str> {
        let known = lock(&self.ids);
        let known = known.iter().find(|(_, own)| *own == id);
        if let Some((name, _)) = known {
            return Arc::clone(name);
        }
        match id.split_once(':') {
            Some(("minecraft", path)) => path.into(),
            Some((space, path)) => {
                let default = worlds::find(VANILLA[0]).and_then(worlds::usual_name);
                let path = path.replace('/', "_");
                format!("{}_{space}_{path}", default.unwrap_or_default()).into()
            }
            None => id.into(),
        }
    }

    fn own_folder(&self, name: &str) -> PathBuf {
        self.folder_of(name).0
    }

    /// Another world has taken the place of one. If both are the same one, only in another state, its
    /// regions stay.
    fn exchange(&self, name: &Arc<str>, next: u128, change: &Followed) -> io::Result<()> {
        let left = change.left.as_ref().and_then(|left| number(left.identity));
        let Some(gone) = left.filter(|gone| *gone != next) else {
            return Ok(());
        };
        if let Some(from) = &change.from {
            self.bring(from, name, next)?;
        }
        self.part(name, gone, Some(next))
    }

    /// Fetches what was put aside for a world under its former name.
    fn bring(&self, from: &Named, name: &Arc<str>, world: u128) -> io::Result<bool> {
        let former = self.name_of(&from.world);
        bring(&self.own_folder(&former), &self.own_folder(name), world)
    }

    /// Puts aside what belongs to a world that has gone, and gives the next one its own.
    fn part(&self, name: &Arc<str>, gone: u128, next: Option<u128>) -> io::Result<()> {
        let is_there = self.state.read().find(name).is_some();
        if is_there && next.is_none() && lock(&self.identities).get(name) == Some(&gone) {
            // It is back already.
            return Ok(());
        }
        self.save(name, false)?;
        let (folder, shown) = self.folder_of(name);
        let files = self.files(name);
        let mut disk = lock(&files.disk);
        let settled = part(&folder, gone, next, SystemTime::now())?;
        if settled.aside.is_none() && settled.back.is_none() {
            return Ok(());
        }
        Self::forget(&files, &mut disk, folder, &shown);
        drop(disk);
        let said = [
            ("store.gone-with-world", settled.aside),
            ("store.same-world", settled.back),
        ];
        let said = said.into_iter().filter_map(|(text, place)| {
            let what = Message::new(text).arg(format!("{shown}/{OTHERS}/{}", place?));
            Some(Problem::of(shown.as_str(), what.tone(Tone::Quiet)))
        });
        self.log(&said.collect::<Vec<_>>());
        if is_there {
            self.read_regions(name);
        }
        Ok(())
    }

    /// Gives a copy of a world the same regions, unless it has some.
    fn copy(&self, from: &Named, name: &Arc<str>) -> io::Result<()> {
        let former = self.name_of(&from.world);
        self.save(&former, false)?;
        let world = self.state.get();
        let there = world.find(name);
        if there.is_some_and(|world| !world.regions.is_empty()) {
            return Ok(());
        }
        let (folder, shown) = self.folder_of(name);
        let files = self.files(name);
        let mut disk = lock(&files.disk);
        if !copy(&self.own_folder(&former), &folder, number(from.identity))? {
            return Ok(());
        }
        Self::forget(&files, &mut disk, folder, &shown);
        drop(disk);
        let what = Message::new("store.copied").arg(format!("{FOLDER}/{former}"));
        self.log(&[Problem::of(shown, what.tone(Tone::Quiet))]);
        if there.is_some() {
            self.read_regions(name);
        }
        Ok(())
    }
}
