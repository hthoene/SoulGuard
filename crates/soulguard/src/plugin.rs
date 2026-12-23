//! The plugin's life: what it registers and starts.

use std::sync::Arc;

use soulguard_commands::{COMMANDS, Effect, Seen, Server};
use soulguard_core::settings;
use soulkit::command::spec::Familiar;
use soulkit::command::{Caller, Sender};
use soulkit_server::Kit;
use soulkit_server::sdk::prelude::*;
use soulkit_server::sdk::{Concurrent, data_dir};

use crate::around::{self, Around};
use crate::worlds::Worlds;

/// The plugin while it is loaded.
#[derive(Debug)]
pub struct SoulGuard {
    kit: Kit<soulguard_commands::SoulGuard>,
    worlds: Worlds,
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
        let palette = settings.colors.palette();
        let worlds = Worlds::new(folder, settings);
        let (own, performing) = (worlds.clone(), worlds.clone());
        let server: Arc<dyn Server> = Arc::new(Around {
            worlds: worlds.clone(),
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
        worlds.tell(kit.texts());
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
        Ok(Self { kit, worlds })
    }

    fn enable(&self, _: &Ctx<'_>) -> Result<()> {
        self.kit.enable()?;
        self.worlds.enable()
    }

    fn disable(&self, _: &Ctx<'_>) -> Result<()> {
        self.worlds.disable();
        Ok(())
    }
}
