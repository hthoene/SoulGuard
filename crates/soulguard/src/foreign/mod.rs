//! What other plugins can do with `SoulGuard`: the functions that `soulguard-api` describes, which
//! rest until one of them is called, and flags of their own.

mod agents;
mod ask;
mod change;
mod flags;
mod list;
mod page;
mod saved;
#[cfg(test)]
mod tests;
mod values;

use std::sync::Arc;

use soulguard_api as api;
use soulguard_core::set::MAX_REGIONS;
use soulguard_core::settings::Settings;
use soulguard_core::view::{View, World};
use soulkit::message::Message;
use soulkit_api::{Fault, Reason, Refused};
use soulkit_server::api::{Extensions, Gate, offer};
use soulkit_server::panel::Panel;
use soulkit_server::sdk::Concurrent;
use soulkit_server::sdk::calls::PluginKind;
use soulkit_server::sdk::prelude::*;
use soulkit_server::worlds;

use crate::bypass::Bypass;
use crate::changers::Changer;
use crate::plugin::SoulGuard;
use crate::worlds::{Unchanged, Worlds, key};
use change::{Reader, Stopped};
pub use page::REGIONS_PAGE;
use page::Server;
pub use page::settings::{SETTINGS_PAGE, WORLDS_PAGE};
pub use values::Field;
use values::Values;

/// Offers the functions and listens for plugins that add flags, which are the answer. Belongs into
/// `load`. `who` knows the worlds and what players may do.
pub fn register(
    load: &mut Load<SoulGuard, Concurrent>,
    who: &Bypass,
) -> Result<Extensions<api::NewFlags>> {
    let worlds = &who.worlds;
    let asked = worlds.clone();
    let gate = Gate::new(
        move || asked.settings(),
        |settings: &Settings| &settings.api,
    );
    offer(load, "soulguard", api::VERSION, &gate)
        .function(&api::REGIONS_AT, |plugin, _, _, asked| {
            let seen = Seen::of(&plugin.worlds, &asked.world)?;
            ask::regions_at(seen.world()?, &asked)
        })
        .function(&api::FLAGS_AT, |plugin, _, _, asked| {
            let seen = Seen::of(&plugin.worlds, &asked.world)?;
            ask::flags_at(seen.world()?, &plugin.known, &asked)
        })
        .function(&api::FLAGS_TEST, |plugin, _, _, asked| {
            let seen = Seen::of(&plugin.worlds, &asked.world)?;
            ask::flags_test(seen.world()?, &plugin.known, &asked)
        })
        .function(&api::BYPASS, |plugin, _, _, asked| bypass(plugin, &asked))
        .function(&api::GET, |plugin, _, _, which| {
            follow(&plugin.worlds, which.versions);
            let seen = Seen::of(&plugin.worlds, &which.world)?;
            list::one(seen.world()?, &which)
        })
        .function(&api::LIST, |plugin, _, _, list| {
            follow(&plugin.worlds, list.versions);
            let seen = Seen::of(&plugin.worlds, &list.world)?;
            list::some(seen.world()?, &plugin.known, &list)
        })
        .function(&api::CHANGE, |plugin, _, call, asked| {
            let is_sandboxed = call.caller_kind() == PluginKind::Sandboxed;
            change(plugin, (call.caller(), is_sandboxed), asked)
        })
        .function(&api::ARE_SAVED, |plugin, _, _, asked| {
            let seen = Seen::of(&plugin.worlds, &asked.world)?;
            let world = seen.world()?;
            if !world.settings.regions.enable {
                return Err(off(&world.name).into());
            }
            let now = list::values(world, &asked.world);
            saved::are_saved(now, plugin.worlds.written(&world.name), &asked.regions)
        })
        .register()?;
    let flags = flags::listen(load, worlds, &gate)?;
    let (changed, new_flags) = (worlds.clone(), flags.clone());
    let said = worlds.clone();
    let pages = Panel::new("soulguard")
        .table(page::regions(Server(who.clone())))
        .settings(page::settings::server(worlds))
        .table(page::settings::worlds(worlds.clone()))
        .words(move |message| {
            said.texts()
                .map_or_else(String::new, |texts| texts.for_panel(message))
        })
        .then(move || {
            changed.follow_settings();
            // The operator may let other plugins in now.
            new_flags.look_soon();
        })
        .pages();
    pages.offer(load, &gate)?;
    let named = worlds.clone();
    worlds.changers().show_with(pages, move |world, region| {
        let id = named.with(world, |world| named.id(&world.name)).flatten()?;
        Some(page::name(&id, region))
    });
    agents::register(load, &gate)?;
    Ok(flags)
}

/// Remembers from now on who changes what, if somebody gets versions. Before the regions are read.
fn follow(worlds: &Worlds, has_versions: bool) {
    if has_versions {
        worlds.changers().follow();
    }
}

/// The regions of a world at one moment.
struct Seen {
    view: Arc<View>,
    id: String,
    key: soulguard_core::view::WorldKey,
}

impl Seen {
    /// Of the world with this id.
    fn of(all: &Worlds, id: &str) -> Result<Self, Refused> {
        let world = worlds::find(id).ok_or_else(|| not_loaded(id))?;
        Ok(Self {
            view: all.view(),
            id: id.to_owned(),
            key: key(world.0),
        })
    }

    /// The world, if its regions are known.
    fn world(&self) -> Result<&World, Refused> {
        let world = self.view.world(self.key);
        let world = world.ok_or_else(|| not_loaded(&self.id))?;
        if world.is_open {
            Ok(world)
        } else {
            Err(closed(&world.name))
        }
    }
}

fn not_loaded(id: &str) -> Refused {
    Refused::new(Reason::NotLoaded, format!("the world {id} is not loaded"))
}

fn closed(name: &str) -> Refused {
    let text = format!("the regions of the world {name} are not read yet, or their file is broken");
    Refused::new(Reason::Closed, text)
}

fn off(name: &str) -> Refused {
    let text = format!("the settings want no regions in the world {name}");
    Refused::new(Reason::Off, text)
}

/// More than `most` of something.
fn limit(most: usize, text: String) -> Refused {
    let most = u32::try_from(most).unwrap_or(u32::MAX);
    Refused::new(Reason::Limit, text).with("limit", most)
}

fn bypass(plugin: &SoulGuard, asked: &api::Passing) -> Result<api::Bypass, Fault> {
    let seen = Seen::of(&plugin.worlds, &asked.world)?;
    let world = seen.view.world(seen.key);
    let world = world.ok_or_else(|| not_loaded(&asked.world))?;
    let player = asked.player.to_u128();
    if plugin.known.kept().players.get(player).is_none() {
        let text = "the player is not in the game";
        return Err(Refused::new(Reason::Offline, text).into());
    }
    let is_held_up = plugin.bypass.is_held_up(player, world);
    Ok(api::Bypass::new(!is_held_up))
}

/// `by`: the calling plugin, and whether it is in the sandbox.
fn change(
    plugin: &SoulGuard,
    by: (&str, bool),
    asked: api::Changes,
) -> Result<api::Changed, Fault> {
    let (by, is_sandboxed) = by;
    let SoulGuard {
        worlds, known, kit, ..
    } = plugin;
    follow(worlds, asked.versions);
    let seen = Seen::of(worlds, &asked.world)?;
    let say = |message: &Message| kit.texts().plain(message);
    let reader = Reader {
        view: &seen.view,
        world: seen.world()?,
        id: &asked.world,
        identity: known,
        runs_commands: !is_sandboxed || worlds.settings().api.commands_from_sandbox,
        say: &say,
    };
    let (name, id) = (&*reader.world.name, asked.world.as_str());
    let wish = reader.read(asked.changes)?;
    let (mut changed, mut after) = (0, None);
    let done = worlds.change_by(Changer::Plugin(by), seen.key, |regions| {
        let made = change::make(regions, &wish, (name, id));
        if asked.versions {
            after = Some(regions.clone());
        }
        changed = made?;
        Ok(())
    });
    match done {
        Ok(()) | Err(Unchanged::Refused(Stopped::Same)) => {
            let mut answer = api::Changed::new(changed);
            answer.regions = after.map(|after| change::seen(&Values::of(&after, name, id), &wish));
            Ok(answer)
        }
        Err(Unchanged::Refused(Stopped::Failed(failed))) => {
            Err(change::refused(failed, &wish.changes).into())
        }
        Err(Unchanged::Refused(Stopped::Seen(now))) => {
            let last = |id: &_, field| worlds.changers().last(seen.key, id, field);
            Err(change::conflict(&Values::of(&now, name, id), &wish.expected, last).into())
        }
        Err(Unchanged::Gone) => Err(not_loaded(&asked.world).into()),
        Err(Unchanged::Off(name)) => Err(off(&name).into()),
        Err(Unchanged::Closed(name)) => Err(closed(&name).into()),
    }
}

/// The world has as many regions as it can have.
fn full() -> Refused {
    limit(
        MAX_REGIONS,
        format!("a world has at most {MAX_REGIONS} regions"),
    )
}
