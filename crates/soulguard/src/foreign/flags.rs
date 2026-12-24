//! Flags of other plugins: they come at any time and stay until the server stops.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use soulguard_api::{FLAGS_VERSION, NewFlags};
use soulguard_core::flag::{Flag, FlagSet, New};
use soulkit_server::api::{Extensions, Gate, News};
use soulkit_server::sdk::{Concurrent, Load, Result, error, info, warn};
use soulkit_server::trouble;

use crate::plugin::SoulGuard;
use crate::worlds::Worlds;

/// Hears from now on which plugins add flags. Belongs into `load`.
pub(super) fn listen(
    load: &mut Load<SoulGuard, Concurrent>,
    worlds: &Worlds,
    gate: &Gate,
) -> Result<Extensions<NewFlags>> {
    let worlds = worlds.clone();
    // At the start plugins can be asked twice, and what is wrong with them is said once.
    let told: Mutex<BTreeMap<Arc<str>, Vec<String>>> = Mutex::default();
    let flags = Extensions::new("soulguard", FLAGS_VERSION, gate, move |_, news| {
        let mut told = told.lock().unwrap_or_else(PoisonError::into_inner);
        let (plugin, adds) = match news {
            News::Came { plugin, adds, .. } => (plugin, adds),
            // Its flags stay, and so do their values.
            News::Gone { plugin } => {
                told.remove(&plugin);
                return;
            }
        };
        let (new, refused) = take_in(&plugin, &adds);
        if told.get(&plugin) != Some(&refused) {
            for line in &refused {
                warn!("{line}");
            }
            told.insert(Arc::clone(&plugin), refused);
        }
        drop(told);
        if new.is_empty() {
            return;
        }
        let names: Vec<_> = new.iter().map(Flag::name).collect();
        info!("{plugin} adds flags: {}", names.join(", "));
        if let Err(problem) = worlds.learn(new) {
            trouble::note("reading flags of other plugins", &problem);
            error!("the values of the flags of {plugin} are not read: {problem}");
        }
    });
    flags.listen(load)?;
    Ok(flags)
}

/// Takes in what a plugin adds. Answers which flags are new, and a line for each that is refused.
pub(super) fn take_in(plugin: &str, adds: &NewFlags) -> (FlagSet, Vec<String>) {
    let (mut new, mut refused) = (Vec::new(), Vec::new());
    for flag in &adds.flags {
        let about = New {
            name: &flag.name,
            kind: flag.kind.word(),
            default: flag.default.as_deref(),
            group: flag.group.as_deref(),
            help: &flag.help,
            plugin,
        };
        match Flag::add(&about) {
            Ok((flag, true)) => new.push(flag),
            Ok((_, false)) => {}
            Err(why) => refused.push(format!(
                "{plugin} adds the flag {} in vain: {why}",
                flag.name
            )),
        }
    }
    (new.into_iter().collect(), refused)
}
