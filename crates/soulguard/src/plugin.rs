//! The plugin's life: what it registers and starts.

use std::sync::Arc;

use soulguard_commands::{COMMANDS, Effect, Seen, Server};
use soulguard_core::settings;
use soulkit::command::spec::Familiar;
use soulkit::command::{Caller, Sender};
use soulkit_protect_server::movement::Walks;
use soulkit_protect_server::{Wake, handler, movement};
use soulkit_server::Kit;
use soulkit_server::sdk::prelude::*;
use soulkit_server::sdk::{Concurrent, data_dir};
use soulkit_server::texts::Markup;

use crate::around::{self, Around};
use crate::bypass::Bypass;
use crate::identity::Known;
use crate::movement::Movement;
use crate::needs::Handlers;
use crate::wand;
use crate::worlds::Worlds;

/// Below the plugin's folder: the earlier game modes of players a region has given another one.
const PLAYERS: &str = "players";

/// The plugin while it is loaded.
#[derive(Debug)]
pub struct SoulGuard {
    pub(crate) kit: Kit<soulguard_commands::SoulGuard>,
    pub(crate) worlds: Worlds,
    /// Who the players are.
    pub(crate) known: Known,
    /// Whom regions do not hold up.
    pub(crate) bypass: Bypass,
    /// Follows players.
    pub(crate) movement: Movement,
}

impl ConcurrentPlugin for SoulGuard {
    fn load(load: &mut Load<Self, Concurrent>) -> Result<Self> {
        let folder = data_dir()?;
        let (settings, problems) = settings::load(&folder);
        let familiar = if settings.commands.familiar_names {
            Familiar::With
        } else {
            Familiar::Without
        };
        let known = Known::new()?;
        let mut wake = Wake::default();
        handler::register(load, &mut wake)?;
        movement::register(load, &mut wake, |plugin: &Self| &plugin.movement)?;
        crate::handler::register(load, &mut wake)?;
        let walks = Walks::new(load, folder.join(PLAYERS))?;
        let palette = settings.colors.palette();
        let worlds = Worlds::new(folder, settings, Handlers::new(wake));
        let (own, performing) = (worlds.clone(), worlds.clone());
        let bypass = Bypass {
            worlds: worlds.clone(),
            known: known.clone(),
        };
        let server: Arc<dyn Server> = Arc::new(Around {
            worlds: worlds.clone(),
            known: known.clone(),
            bypass: bypass.clone(),
        });
        let select = load.event_kind(around::SELECT)?;
        let kit = Kit::with(
            "soulguard",
            COMMANDS,
            move |_| Seen {
                view: own.view(),
                server: Arc::clone(&server),
            },
            move |effect, ask| {
                match effect {
                    Effect::Load { worlds, force } => {
                        performing.load(worlds, force, ask.later())?;
                    }
                    Effect::Save(worlds) => performing.save(worlds, ask.later())?,
                    Effect::AtSpawn { world, area, lines } => {
                        around::tell_of_spawn(world, area, lines, ask.later())?;
                    }
                    Effect::Select {
                        world,
                        shape,
                        lines,
                    } => {
                        let is_done = match (ask.ctx(), ask.sender()) {
                            (Some(ctx), Sender::Player(player)) => {
                                around::select(ctx, select, player, world, &shape)
                            }
                            _ => false,
                        };
                        return Ok(if is_done {
                            lines
                        } else {
                            vec![around::cannot_select()]
                        });
                    }
                }
                Ok(Vec::new())
            },
        )
        .familiar(familiar);
        kit.texts().use_palette(palette);
        kit.log(&problems);
        kit.load(load)?;
        wand::register(load)?;
        // Flags have the colours admins know from elsewhere.
        kit.texts().read_markup_as(Markup::Legacy);
        worlds.tell(kit.texts());
        let movement = Movement {
            bypass: bypass.clone(),
            texts: Arc::clone(kit.texts()),
            walks,
        };
        worlds.follow_with(movement.clone());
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
        load.on::<event::PlayerJoin>().handle(|plugin, _, event| {
            let player = event.player().to_u128();
            if let Some(line) = plugin.bypass.announcement(player) {
                plugin.kit.send(Sender::Player(player), vec![line]);
            }
            Ok(())
        })?;
        Ok(Self {
            kit,
            worlds,
            known,
            bypass,
            movement,
        })
    }

    fn enable(&self, _: &Ctx<'_>) -> Result<()> {
        self.kit.enable()?;
        self.known.kept().enable()?;
        self.worlds.enable()?;
        movement::enable(&self.movement)
    }

    fn disable(&self, ctx: &Ctx<'_>) -> Result<()> {
        movement::disable(&self.movement, ctx);
        self.worlds.disable();
        Ok(())
    }
}
