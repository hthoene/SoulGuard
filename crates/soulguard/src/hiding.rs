//! The flag `hide-players`: nobody else sees whoever is inside, in no world and not in the list of
//! players either. The server keeps apart what each plugin hides, so somebody another plugin hides
//! stays hidden when they leave the region.

use std::collections::HashSet;
use std::convert::Infallible;
use std::sync::Arc;

use soulguard_core::decide::Acting;
use soulguard_core::rule::movement;
use soulkit_protect::State;
use soulkit_protect_server::movement::Place;
use soulkit_server::sdk::event::PlayerJoin;
use soulkit_server::sdk::scheduler::run_on;
use soulkit_server::sdk::view::PlayerView;
use soulkit_server::sdk::{Ctx, Owner, Result, Uuid, error};
use soulkit_server::{trouble, worlds};

use crate::handler::{Handlers, Topic};
use crate::movement::{Movement, at};

/// Who is hidden by a region at the moment. Copies share it.
#[derive(Clone, Debug)]
pub struct Hiding(Arc<State<HashSet<u128>>>);

impl Default for Hiding {
    fn default() -> Self {
        Self(Arc::new(State::new(HashSet::new())))
    }
}

impl Hiding {
    fn has(&self, player: u128) -> bool {
        self.0.read().contains(&player)
    }

    /// Notes it down; whether it was different before.
    fn set(&self, player: u128, is_hidden: bool) -> bool {
        if self.has(player) == is_hidden {
            return false;
        }
        let Ok(()) = self.0.change(&(), |hidden| {
            let mut hidden = hidden.clone();
            if is_hidden {
                hidden.insert(player);
            } else {
                hidden.remove(&player);
            }
            Ok::<_, Infallible>((hidden, ()))
        });
        true
    }
}

pub fn register(handlers: &mut Handlers<'_>) -> Result<()> {
    // Before anybody hears of the one who joins.
    handlers.add::<PlayerJoin>(Topic::Hide, |plugin, ctx, event| {
        let (of, player) = (&plugin.movement, event.player());
        let hidden = of.hiding.0.get();
        for &other in hidden.iter() {
            of.show_or_hide(ctx, player.to_u128(), other);
        }
        if let Ok(at) = ctx.entity(player).location() {
            let (world, block) = (at.world, worlds::block(at.pos));
            of.keep_hidden(ctx, player.to_u128(), Some(&Place { world, block }));
        }
    })
}

impl Movement {
    /// Hides a player from all others where a region says so, and shows them again elsewhere.
    /// `None`: they leave, or the plugin stops. The server forgets what it was told then.
    pub(crate) fn keep_hidden(&self, ctx: &Ctx<'_>, player: u128, place: Option<&Place>) {
        let is_hidden = place.is_some_and(|place| {
            self.bypass.worlds.look(|view| {
                at(view, place).is_some_and(|at| {
                    let acting = Acting::player(player, &self.bypass.known);
                    movement::hides(&at, &acting, || self.bypass.is_held_up(player, at.world))
                })
            })
        });
        if !self.hiding.set(player, is_hidden) || place.is_none() {
            return;
        }
        for viewer in self.bypass.known.kept().players.all() {
            if viewer != player {
                self.show_or_hide(ctx, viewer, player);
            }
        }
    }

    /// Tells one player whether they see another one.
    fn show_or_hide(&self, ctx: &Ctx<'_>, viewer: u128, player: u128) {
        if self.tell_sight(ctx, viewer, player).is_ok() {
            return;
        }
        // They are in another world.
        let of = self.clone();
        let owner = Owner::of_entity(Uuid::from_u128(viewer));
        let started = run_on(owner, 0, move |ctx| of.tell_sight(ctx, viewer, player));
        if let Err(error) = started {
            trouble::note("hiding a player", &error);
            error!("a player is not told whom regions hide: {error}");
        }
    }

    /// The same for a player in a world of `ctx`. What holds by now counts, so it does not matter in
    /// which order several of these come.
    fn tell_sight(&self, ctx: &Ctx<'_>, viewer: u128, player: u128) -> Result<()> {
        // What is said about somebody who has left would wait for them.
        if !self.bypass.known.kept().players.is_online(player) {
            return Ok(());
        }
        let (view, uuid) = (
            PlayerView::of(Uuid::from_u128(viewer)),
            Uuid::from_u128(player),
        );
        // Showing somebody would uncover whom another plugin hides from everybody by default.
        if self.hiding.has(player) || PlayerView::hidden_by_default()?.contains(&uuid) {
            view.hide_entity(ctx, uuid)
        } else {
            view.show_entity(ctx, uuid)
        }
    }
}
