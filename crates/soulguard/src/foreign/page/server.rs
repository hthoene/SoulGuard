//! What the page asks the server.

use std::sync::Arc;

use soulguard_core::decide::Identity;
use soulguard_core::view::View;
use soulkit::message::Message;
use soulkit_server::Soon;
use soulkit_server::panel::Asker;

use super::Ground;
use crate::bypass::Bypass;
use crate::names;
use crate::worlds::Exchange;

/// The real worlds and players.
#[derive(Debug)]
pub struct Server(pub Bypass);

impl Ground for Server {
    fn view(&self) -> Arc<View> {
        self.0.worlds.view()
    }

    fn id(&self, world: &str) -> Option<String> {
        self.0.worlds.id(world)
    }

    fn identity(&self) -> &dyn Identity {
        &self.0.known
    }

    fn say(&self, message: &Message) -> String {
        let texts = self.0.worlds.texts();
        texts.map_or_else(String::new, |texts| texts.plain(message))
    }

    fn is_online(&self, player: u128) -> bool {
        self.0.known.kept().players.is_online(player)
    }

    fn holds(&self, player: u128, node: &str) -> bool {
        self.0.may(player, node)
    }

    fn name(&self, player: u128) -> Option<String> {
        names::known(player)
    }

    fn player(&self, name: &str) -> Option<u128> {
        (!name.is_empty()).then(|| names::seen(name)).flatten()
    }

    fn players(&self) -> Vec<u128> {
        self.0.known.kept().players.all()
    }

    fn exchange(&self, who: &Asker, all: &[Exchange]) -> bool {
        self.0.worlds.exchange(who, all)
    }

    fn saving(&self) -> &Soon {
        self.0.worlds.saving()
    }

    fn problem(&self, world: &Arc<str>) -> Option<String> {
        let written = self.0.worlds.written(world);
        let view = self.view();
        let is_other = !written.regions.is_same(&view.find(world)?.regions);
        let problem = written.problem.filter(|_| is_other)?;
        Some(problem.to_string())
    }
}
