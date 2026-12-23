//! The plugin's life: what it registers and starts.

use soulguard_commands::COMMANDS;
use soulguard_core::settings::{FILE, Settings};
use soulkit::command::spec::Familiar;
use soulkit::config::Current;
use soulkit_server::Kit;
use soulkit_server::sdk::prelude::*;
use soulkit_server::sdk::{Concurrent, data_dir};

/// The plugin while it is loaded.
#[derive(Debug)]
pub struct SoulGuard {
    kit: Kit<soulguard_commands::SoulGuard>,
}

impl ConcurrentPlugin for SoulGuard {
    fn load(load: &mut Load<Self, Concurrent>) -> Result<Self> {
        let (settings, problems) = Current::<Settings>::open(data_dir()?.join(FILE));
        let familiar = if settings.get().commands.familiar_names {
            Familiar::With
        } else {
            Familiar::Without
        };
        let kit = Kit::with("soulguard", COMMANDS, |_| (), |effect, _| match effect {})
            .familiar(familiar);
        kit.log(&problems);
        kit.load(load)?;
        Ok(Self { kit })
    }

    fn enable(&self, _: &Ctx<'_>) -> Result<()> {
        self.kit.enable()
    }
}
