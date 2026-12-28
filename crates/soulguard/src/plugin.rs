//! The plugin's life: what it registers and starts.

use std::path::Path;
use std::sync::Arc;

use soulguard_api::SAVED;
use soulguard_commands::{COMMANDS, Effect, Running, Seen, migrate_uuids};
use soulguard_core::flag::FlagSet;
use soulguard_core::settings::Settings;
use soulguard_core::{settings, store};
use soulkit::command::{Caller, Sender};
use soulkit::config::Current;
use soulkit::files::Problem;
use soulkit::message::Message;
use soulkit_protect_server::contract::GRANT;
use soulkit_protect_server::movement::Walks;
use soulkit_protect_server::{Wake, handler, movement};
use soulkit_server::api::Tell;
use soulkit_server::sdk::prelude::*;
use soulkit_server::sdk::{Concurrent, data_dir, scheduler};
use soulkit_server::texts::Markup;
use soulkit_server::{Kit, grants};

use crate::around::{self, Around};
use crate::bypass::Bypass;
use crate::contract::events::Events;
use crate::contract::{self, placeholders};
use crate::entering::Entering;
use crate::handler::Causes;
use crate::hiding::Hiding;
use crate::identity::Known;
use crate::journal::Journal;
use crate::movement::Movement;
use crate::needs::Handlers;
use crate::passing::Passing;
use crate::permits::{self, Gate, Permits};
use crate::wand;
use crate::worlds::{Worlds, listen_to_soulworlds};
use crate::{compass, deeds, foreign, nodes, why};

/// Below the plugin's folder: the earlier game modes of players a region has given another one.
const PLAYERS: &str = "players";

/// The plugin while it is loaded.
#[derive(Debug)]
pub struct SoulGuard {
    pub(crate) kit: Kit<soulguard_commands::SoulGuard>,
    pub(crate) worlds: Worlds,
    /// Who the players are.
    pub(crate) known: Known,
    /// The kinds of damage.
    pub(crate) causes: Causes,
    /// Whom regions do not hold up.
    pub(crate) bypass: Bypass,
    /// Follows players.
    pub(crate) movement: Movement,
    /// Tells other plugins.
    pub(crate) events: Events,
    /// The server as commands see it.
    pub(crate) around: Around,
    /// Writes down what blacklists note.
    pub(crate) journal: Journal,
    /// What players need a permission for.
    pub(crate) permits: Permits,
}

impl ConcurrentPlugin for SoulGuard {
    fn load(load: &mut Load<Self, Concurrent>) -> Result<Self> {
        let folder = data_dir()?;
        let (settings, begun, problems) = read(&folder);
        let known = Known::new()?;
        let mut wake = Wake::default();
        handler::register(load, &mut wake)?;
        movement::register(load, &mut wake, |plugin: &Self| &plugin.movement)?;
        crate::handler::register(load, &mut wake)?;
        let (gate, mut permits_wake) = (Gate::new(), Wake::default());
        permits::register(load, &mut permits_wake)?;
        let events = Events::new()?;
        let walks = Walks::new(load, folder.join(PLAYERS))?;
        let running = Running::default();
        let (palette, messages) = {
            let settings = settings.get();
            (settings.colors.palette(), settings.messages.clone())
        };
        let worlds = Worlds::new(
            folder,
            settings,
            begun,
            Handlers::new(wake, (permits_wake, gate.clone())),
            (events, Tell::while_heard(SAVED)?),
            running.clone(),
            known.clone(),
        );
        let (own, performing) = (worlds.clone(), worlds.clone());
        let bypass = Bypass {
            worlds: worlds.clone(),
            known: known.clone(),
        };
        let around = Around {
            worlds: worlds.clone(),
            known: known.clone(),
            bypass: bypass.clone(),
            flags: foreign::register(load, &bypass)?,
            sender: Sender::Console,
        };
        let permits = Permits::new(worlds.clone(), known.clone(), gate);
        let explains = permits.clone();
        let server = around.clone();
        let asked = around.clone();
        let select = load.event_kind(around::SELECT)?;
        let kit = Kit::with(
            "soulguard",
            COMMANDS,
            move |sender| Seen {
                view: own.view(),
                server: Arc::new(Around {
                    sender,
                    ..server.clone()
                }),
                running: running.clone(),
            },
            move |effect, ask| {
                match effect {
                    Effect::Load { worlds, force } => {
                        performing.load(worlds, force, ask.later())?;
                    }
                    Effect::Save(worlds) => performing.save(worlds, ask.later())?,
                    Effect::TakeBack { world, which } => {
                        performing.take_back(world, which, ask.later())?;
                    }
                    Effect::AtSpawn { world, area, lines } => {
                        around::tell_of_spawn(world, area, lines, ask.later())?;
                    }
                    Effect::Select {
                        world,
                        shape,
                        lines,
                    } => {
                        let who = (ask.ctx(), ask.sender());
                        let is_done = around::select(who, select, world, &shape);
                        return Ok(if is_done {
                            lines
                        } else {
                            vec![around::cannot_select()]
                        });
                    }
                    Effect::Do {
                        deed,
                        players,
                        is_told,
                    } => {
                        asked.do_to(deed, players, is_told, (ask.sender(), ask.later()))?;
                    }
                    Effect::Clear(lines) => asked.clear(lines, ask.later())?,
                    Effect::Stack(player) => deeds::stack(player, ask.later())?,
                    Effect::Point { who, to } => compass::point(who, to, ask.later())?,
                    Effect::Why(question) => {
                        why::answer((&asked.bypass, &explains), question, ask.later())?;
                    }
                    Effect::Teleport { to, line, text } => {
                        if let Sender::Player(player) = ask.sender() {
                            asked.teleport(player, to, line, text, ask.later())?;
                        }
                    }
                }
                Ok(Vec::new())
            },
        );
        kit.texts().use_palette(palette);
        kit.texts().use_name(&messages.prefix);
        kit.texts().use_default_language(&messages.default_language);
        kit.log(&problems);
        kit.load(load)?;
        nodes::register(load, &worlds.settings())?;
        wand::register(load)?;
        // Flags have the colours admins know from elsewhere.
        kit.texts().read_markup_as(Markup::Legacy);
        worlds.tell(kit.texts());
        let movement = Movement {
            bypass: bypass.clone(),
            texts: Arc::clone(kit.texts()),
            walks,
            events,
            passing: Passing::default(),
            entering: Entering::default(),
            hiding: Hiding::default(),
        };
        worlds.follow_with(movement.clone());
        worlds.answer_with(contract::contract(movement.clone()));
        placeholders::register(bypass.clone())?;
        let journal = Journal::new(data_dir()?, Arc::clone(kit.texts()), bypass.clone());
        listen(load)?;
        listen_to_soulworlds(load)?;
        Ok(Self {
            kit,
            worlds,
            known,
            causes: Causes::read(),
            bypass,
            movement,
            events,
            around,
            journal,
            permits,
        })
    }

    fn enable(&self, ctx: &Ctx<'_>) -> Result<()> {
        self.known.kept().enable()?;
        self.known.read_types()?;
        // Before the regions are read, which can have values of these flags.
        self.around.flags.look(ctx);
        self.worlds.enable()?;
        self.worlds.count_listeners();
        grants::tell_missing(&self.movement.texts, [&GRANT]);
        let settings = self.worlds.settings();
        if settings.regions.uuid_migration.perform_on_next_start {
            self.migrate_uuids()?;
        }
        movement::enable(&self.movement)
    }

    fn disable(&self, ctx: &Ctx<'_>) -> Result<()> {
        movement::disable(&self.movement, ctx);
        self.worlds.disable(ctx);
        self.journal.finish();
        Ok(())
    }
}

/// Hears of worlds, players and listeners that come and go, and of new permissions.
fn listen(load: &mut Load<SoulGuard, Concurrent>) -> Result<()> {
    load.on::<event::WorldLoad>()
        .priority(Priority::LOWEST)
        .handle(|plugin, _, event| plugin.worlds.loaded(event.world()))?;
    load.on::<event::WorldUnload>()
        .priority(Priority::MONITOR)
        .ignore_cancelled()
        .handle(|plugin, _, event| {
            plugin.worlds.unloaded(event.world());
            Ok(())
        })?;
    load.on::<event::ResourcesReloaded>()
        .handle(|plugin, _, _| plugin.worlds.read_tags())?;
    load.on::<event::HandlersChanged>().handle(|plugin, _, _| {
        plugin.worlds.count_listeners();
        Ok(())
    })?;
    load.on::<event::PermissionsChanged>()
        .handle(|plugin, _, event| {
            let players = &plugin.known.kept().players;
            if let Some(online) = players.get(event.player().to_u128()) {
                online.own.forget();
            }
            Ok(())
        })?;
    load.on::<event::PlayerLeave>()
        .priority(Priority::MONITOR)
        .handle(|plugin, _, event| {
            if plugin.worlds.look(|view| view.has_gods) {
                deeds::count_gods(&plugin.bypass, Some(event.player().to_u128()));
            }
            Ok(())
        })?;
    load.on::<event::PlayerJoin>().handle(|plugin, _, event| {
        let player = event.player().to_u128();
        if let Some(line) = plugin.bypass.announcement(player) {
            plugin.kit.send(Sender::Player(player), vec![line]);
        }
        Ok(())
    })?;
    Ok(())
}

/// The settings, the flags that are new since the last start, and what is wrong with the files.
fn read(folder: &Path) -> (Current<Settings>, FlagSet, Vec<Problem>) {
    let (settings, mut problems) = settings::load(folder);
    let (begun, problem) = store::begun(folder);
    problems.extend(problem);
    (settings, begun, problems)
}

impl SoulGuard {
    /// Does what the setting `perform-on-next-start` asks for, in the background, and says on the
    /// console how it went.
    fn migrate_uuids(&self) -> Result<()> {
        let texts = Arc::clone(self.kit.texts());
        let worlds = self.worlds.clone();
        let seen = Seen {
            view: worlds.view(),
            server: Arc::new(self.around.clone()),
            running: Running::default(),
        };
        scheduler::run_async(move || {
            let done = migrate_uuids(&seen);
            // Whoever Mojang did not answer for gets another try at the next start.
            let still_set = done.is_complete && !settings::end_uuid_migration(worlds.current());
            texts.send(Sender::Console, done.lines);
            if still_set {
                worlds.warn(Message::new("region.migrateuuid.still-set"));
            }
        })?;
        Ok(())
    }
}
