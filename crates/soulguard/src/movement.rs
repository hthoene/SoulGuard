//! Regions as the ones who are asked for steps, and what players hear and get on the way.

use std::sync::Arc;
use std::time::Duration;

use soulguard_core::decide::{Acting, Why};
use soulguard_core::flag;
use soulguard_core::rule::movement::{self, At, How, Said};
use soulguard_core::rule::{entering, passing};
use soulguard_core::settings::Settings;
use soulguard_core::view::{View, World};
use soulkit::message::Message;
use soulkit::pos::BlockPos;
use soulkit_protect::effect::Wants;
use soulkit_protect_server::movement::{Cause, Place, Step, Walks, Way};
use soulkit_protect_server::{Follows, Kept, Told};
use soulkit_server::Texts;
use soulkit_server::sdk::{Ctx, Player, Result, Uuid, WorldHandle, packets};

use crate::bypass::Bypass;
use crate::contract::events::Events;
use crate::deeds;
use crate::entering::Entering;
use crate::handler::gliding;
use crate::hiding::Hiding;
use crate::messages::{self, Told as Texted};
use crate::passing::Passing;
use crate::plugin::SoulGuard;
use crate::worlds::key;

/// Whoever may see who enters and leaves regions that say so.
pub const NOTIFY: &str = "soulguard.notify";
/// Ticks a title appears, stays and disappears, as the game shows its own.
const TITLE: (i32, i32, i32) = (10, 70, 20);

/// Follows players. Copies share everything.
#[derive(Clone, Debug)]
pub struct Movement {
    pub bypass: Bypass,
    pub texts: Arc<Texts>,
    pub walks: Walks,
    pub events: Events,
    pub passing: Passing,
    pub entering: Entering,
    pub hiding: Hiding,
}

/// A place as the core names it; `None` in a world nobody knows.
pub fn at<'a>(view: &'a View, place: &Place) -> Option<At<'a>> {
    let world = view.world(key(place.world))?;
    let block = place.block;
    Some(At { world, block })
}

/// Whether other plugins are to hear of this step: they want to, and the regions are not the same.
#[inline]
fn is_told(view: &View, from: Option<&At<'_>>, to: &At<'_>) -> bool {
    view.has_listeners
        && from.is_none_or(|from| {
            from.world.key != to.world.key || !to.world.regions.is_alike(from.block, to.block)
        })
}

impl Movement {
    /// For messages and whatever else takes longer than a question.
    fn view(&self) -> Arc<View> {
        self.bypass.worlds.view()
    }

    fn say(&self, ctx: &Ctx<'_>, player: u128, world: &World, said: &Said<'_>) {
        let uuid = Uuid::from_u128(player);
        let to = Player::new(uuid);
        let texted = Texted {
            texts: &self.texts,
            known: &self.bypass.known,
            ctx,
            player,
            world: &world.name,
        };
        let text = |text: &str| {
            let message = Message::markup(texted.fill(text, None));
            self.texts.text(&message, Some(uuid))
        };
        let title = |both: &str| {
            let both = texted.fill(both, None);
            let (title, subtitle) = both.split_once('\n').unwrap_or((&both, ""));
            let part = |part: &str| self.texts.text(&Message::markup(part), Some(uuid));
            let (title, subtitle) = (part(title), part(subtitle));
            if world.settings.regions.titles_always_use_default_times {
                let (fade_in, stay, fade_out) = TITLE;
                return to.title(&title, &subtitle, fade_in, stay, fade_out);
            }
            packets::subtitle(&subtitle)?.send(uuid)?;
            packets::title(&title)?.send(uuid)
        };
        let all = || -> Result<()> {
            said.farewell.map_or(Ok(()), |line| to.send(text(line)))?;
            said.farewell_title.map_or(Ok(()), title)?;
            said.greeting.map_or(Ok(()), |line| to.send(text(line)))?;
            said.greeting_title.map_or(Ok(()), title)
        };
        // Whoever leaves in this moment reads nothing.
        let _ = all();
    }

    /// Tells the staff who comes or goes.
    fn notify(&self, player: u128, what: &'static str, here: &At<'_>, other: Option<&At<'_>>) {
        let names = here.names_without(other);
        let names = names.iter().map(|id| id.as_str()).collect::<Vec<_>>();
        let players = &self.bypass.known.kept().players;
        let Some(online) = players.get(player) else {
            return;
        };
        let message = messages::notice(Message::new(what).arg(online.name()).arg(names.join(", ")));
        for staff in players.all() {
            let uuid = Uuid::from_u128(staff);
            let to = Player::new(uuid);
            if self.bypass.may(staff, NOTIFY) {
                let _ = to.send(self.texts.text(&message, Some(uuid)));
            }
        }
    }

    /// Says what the regions say on the way, to the player and to the staff.
    fn greet(
        &self,
        ctx: &Ctx<'_>,
        player: u128,
        (from, to): (Option<&At<'_>>, &At<'_>),
        said: &Said<'_>,
    ) {
        self.say(ctx, player, to.world, said);
        if let Some(from) = from
            && said.notifies_leave
        {
            self.notify(player, "movement.left", from, Some(to));
        }
        if said.notifies_enter {
            self.notify(player, "movement.entered", to, from);
        }
    }
}

impl Movement {
    /// The flag `godmode`: takes god mode for good from whoever comes here, unless a setting or a
    /// permission lets them keep it.
    fn take_god(&self, player: u128, place: &Place) {
        let players = &self.bypass.known.kept().players;
        let Some(online) = players.get(player).filter(|online| online.own.is_god()) else {
            return;
        };
        let is_taken = self.bypass.worlds.look(|view| {
            let acting = Acting::player(player, &self.bypass.known);
            !view.settings.extra_flags.godmode_returns
                && at(view, place).is_some_and(|at| at.refuses(flag::GODMODE, &acting))
        });
        if is_taken && !deeds::keeps_god(player) {
            online.own.set_god(false);
            deeds::count_gods(&self.bypass, None);
        }
    }
}

impl Movement {
    /// The flag `glide`: notes down what holds where the player is, and lets them glide or land.
    fn keep_gliding(&self, ctx: &Ctx<'_>, player: u128, place: Option<&Place>) {
        let known = &self.bypass.known;
        let Some(online) = known.kept().players.get(player) else {
            return;
        };
        let how = place.and_then(|place| {
            self.bypass.worlds.look(|view| {
                let at = at(view, place)?;
                let is_held_up = || self.bypass.is_held_up(player, at.world);
                movement::glide(&at, &Acting::player(player, known), is_held_up)
            })
        });
        online.own.set_glides(how);
        if let Some(how) = how {
            gliding::glide(known.kept(), ctx, Uuid::from_u128(player), how);
        }
    }
}

impl Follows for Movement {
    type Plugin = SoulGuard;

    fn kept(&self) -> &Kept<SoulGuard> {
        self.bypass.known.kept()
    }

    fn walks(&self) -> &Walks {
        &self.walks
    }

    #[inline]
    fn is_same(&self, world: WorldHandle, from: BlockPos, to: BlockPos) -> bool {
        let is_alike = self
            .bypass
            .worlds
            .with(key(world), |world| world.regions.is_alike(from, to));
        is_alike.unwrap_or(true)
    }

    #[inline]
    fn enter(&self, ctx: &Ctx<'_>, player: u128, step: &Step) -> std::result::Result<(), Why> {
        let (is_told, has_more) = self.bypass.worlds.look(|view| {
            let Some(to) = at(view, &step.to) else {
                return Ok((false, false));
            };
            let from = step.from.and_then(|from| at(view, &from));
            let how = match step.way {
                Way::Walk | Way::Ride => How::Step,
                Way::Teleport(Cause::Pearl) => How::Pearl,
                Way::Teleport(Cause::Fruit) => How::Fruit,
                Way::Teleport(_) => How::Teleport,
                Way::Respawn => return Ok((false, false)),
            };
            let acting = Acting::player(player, &self.bypass.known);
            movement::enter(from.as_ref(), &to, how, &acting).or_else(|refused| {
                let world = if refused.is_there {
                    to.world
                } else {
                    from.map_or(to.world, |from| from.world)
                };
                if self.bypass.is_held_up(player, world) {
                    Err(refused.why)
                } else {
                    Ok(())
                }
            })?;
            Ok((
                is_told(view, from.as_ref(), &to),
                to.uses_any(&entering::ALL),
            ))
        })?;
        if has_more {
            self.admits(ctx, player, step)?;
        }
        if is_told && self.events.is_kept_back(ctx, &self.view(), player, step) {
            return Err(Why::Plugin);
        }
        Ok(())
    }

    fn tells(&self, step: &Step, last: Option<Told<Why>>) -> bool {
        let after = |settings: &Settings| {
            let after = settings.refusals.repeat_entry_after_ms;
            last.is_none_or(|last| last.ago >= Duration::from_millis(after.into()))
        };
        self.bypass
            .worlds
            .with(key(step.to.world), |world| after(&world.settings))
            .unwrap_or(false)
    }

    fn tell(&self, ctx: &Ctx<'_>, player: u128, step: &Step, why: Why) {
        let Why::Flag { flag, region } = why else {
            return;
        };
        let view = self.view();
        // Which place has said no also says why.
        let (own, place, ours) = match flag {
            flag::ENTRY => (
                flag::ENTRY_DENY_MESSAGE,
                Some(step.to),
                Some("refused.entry"),
            ),
            flag::EXIT => (flag::EXIT_DENY_MESSAGE, step.from, Some("refused.exit")),
            flag::ENDERPEARL => (flag::DENY_MESSAGE, Some(step.to), Some("refused.pearl")),
            _ if entering::ALL.has(flag) => (flag::ENTRY_DENY_MESSAGE, Some(step.to), None),
            _ => (flag::DENY_MESSAGE, Some(step.to), Some("refused.fruit")),
        };
        let Some(at) = place.and_then(|place| at(&view, &place)) else {
            return;
        };
        let texted = Texted {
            texts: &self.texts,
            known: &self.bypass.known,
            ctx,
            player,
            world: &at.world.name,
        };
        let wanted = || self.wanted(ctx, player, &at, (flag, region));
        let ours = ours.map_or_else(wanted, Message::new);
        texted.refuse(&at, own, ours, None);
    }

    fn wants(&self, player: u128, place: Place) -> Wants {
        self.bypass.worlds.look(|view| {
            let acting = Acting::player(player, &self.bypass.known);
            at(view, &place).map_or_else(Wants::default, |at| {
                let is_held_up = || self.bypass.is_held_up(player, at.world);
                movement::wants(&at, &acting, is_held_up)
            })
        })
    }

    fn stays(&self, ctx: &Ctx<'_>, player: u128, at: Option<Place>) {
        self.is_there(player, at.as_ref());
        if let Some(at) = at {
            self.take_god(player, &at);
        }
        self.keep_gliding(ctx, player, at.as_ref());
        self.keep_hidden(ctx, player, at.as_ref());
        self.go_on(ctx, player, at.as_ref());
    }

    fn has_seconds(&self, player: u128) -> bool {
        let players = &self.bypass.known.kept().players;
        let online = players.get(player);
        online.is_some_and(|online| online.own.passed.repeats())
    }

    fn second(&self, ctx: &Ctx<'_>, player: u128, _: Place) {
        self.run_due(ctx, player);
    }

    fn crossed(&self, ctx: &Ctx<'_>, player: u128, step: &Step) {
        if step.way == Way::Respawn || step.from.is_none_or(|from| !from.is_beside(&step.to)) {
            self.begin_afresh(player);
        }
        let view = self.view();
        let Some(to) = at(&view, &step.to) else {
            return;
        };
        let from = step.from.and_then(|from| at(&view, &from));
        if is_told(&view, from.as_ref(), &to) {
            self.events.crossed(ctx, &view, player, step);
        }
        let acting = Acting::player(player, &self.bypass.known);
        let said = movement::said(from.as_ref(), &to, &acting);
        if said != Said::default() {
            self.greet(ctx, player, (from.as_ref(), &to), &said);
        }
        self.stop_use(ctx, player, &to);
        if let Some(from) = &from
            && passing::takes_pearls(from, &to, &acting)
        {
            self.take_pearls(ctx, player, &to);
        }
        self.pass(&view, player, (from.as_ref(), &to), step.way);
    }
}
