//! What flags come to at a place for somebody, as a handler decides it.

use std::sync::Arc;

use crate::decide::{Acting, Here, Identity};
use crate::flag::{Default, Flag, Kind, List, State, Value};
use crate::rule::movement::At;

/// Asks for flags at one place. The regions there are looked up once.
#[derive(Debug)]
pub struct Worth<'a> {
    here: Here<'a>,
    acting: Acting<'a>,
    is_open: bool,
}

impl<'a> Worth<'a> {
    /// For a player, or for somebody nobody knows, who is a stranger everywhere.
    pub fn new(at: &At<'a>, player: Option<u128>, identity: &'a dyn Identity) -> Self {
        Self {
            here: at.here(),
            acting: player.map_or_else(Acting::nature, |player| Acting::player(player, identity)),
            is_open: at.world.is_open,
        }
    }

    /// The value of a flag, its default included; `None` if it has neither. A list has the entries of
    /// all regions that count.
    pub fn of(&self, flag: Flag) -> Option<Value> {
        // Whoever is behind it, a flag for nature does not hold for some people only.
        let nature = Acting::nature();
        let acting = if flag.is_nature() {
            &nature
        } else {
            &self.acting
        };
        let here = &self.here;
        let value = match flag.kind() {
            Kind::State => here.state(flag, acting).map(Value::State),
            Kind::List(_) => {
                let mut entries: Vec<Arc<str>> = Vec::new();
                here.list(flag, acting, |entry| {
                    if !entries.contains(entry) {
                        entries.push(Arc::clone(entry));
                    }
                })
                .then(|| Value::List(List::from(entries)))
            }
            _ => here.value(flag, acting).cloned(),
        };
        value.or_else(|| match flag.default() {
            Default::Build if self.may_build() => Some(Value::State(State::Allow)),
            Default::Build => Some(Value::State(State::Deny)),
            Default::State(state) => Some(Value::State(state)),
            Default::Switch(on) => Some(Value::Switch(on)),
            Default::Whole(number) => Some(Value::Whole(number)),
            Default::Decimal(number) => Some(Value::Decimal(number)),
            Default::Text(text) => Some(Value::Text(text.into())),
            Default::OurText | Default::Nothing => None,
        })
    }

    /// Whether they may build here.
    pub fn may_build(&self) -> bool {
        self.is_open && self.here.may_build(&self.acting)
    }
}
