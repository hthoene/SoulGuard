//! The other plugin on the server: it uses what `docs/for-developers.md` offers, and nothing else.
//! It writes every event of SoulGuard to the console, as `heard <name>: <lines joined by |>`, and
//! has a command for operators, whose answers begin with `neighbour: `:
//!
//! It adds flags as a plugin does that has no library for it; one of them is right, one is shared with
//! examples/rent, and the others are wrong.
//!
//! - `/neighbour may <player|nobody> <place|break|interact|enter|damage:player> <x> <y> <z>`
//!   answers `true`
//! - `/neighbour providers` answers the ids of those who are asked about protection
//! - `/neighbour read <player|nobody> <text>` answers the text with its placeholders replaced
//! - `/neighbour break <player> <x> <y> <z>`, `destroy <x> <y> <z>`: breaks a block as the player,
//!   or by itself without asking anybody
//! - `/neighbour explode <x> <y> <z>`
//! - `/neighbour cancel <event>` cancels these events from now on; without an event, none
//! - `/neighbour forge <event> <key=value|key=value…>` fires an event of another plugin
//! - `/neighbour speak <how>`: from now on it changes what players say in the chat, as plugins for
//!   that do: `line` replaces the whole line, `renderer` makes one for each reader, `words` replaces
//!   what was said, `around` adds to both sides of the line; without a word nothing any more
//! - `/neighbour hold <player> <game mode>`, `release <player>`: sets a game mode for a while as
//!   regions do, and hands over the earlier one as they do
//! - `/neighbour create <world>`, `unload <world>`: a flat world beside the others
//! - `/neighbour hide <viewer> <player>`, `show …`: hides players itself, as vanish plugins do;
//!   `default <player> <true|false>`: whether those nobody has told otherwise see the player;
//!   `sees <viewer> <player>` answers `true`
//! - `/neighbour push <player> <true|false>`: its own say whether others push the player; `pushes <player>` writes
//!   `pushes: server true, client true` to the console
//! - `/neighbour grant <player> <permission>`, `deny …`; it ends when the player leaves

use std::sync::{Arc, Mutex};

use soulshale_plugin::Action as EntityAction;
use soulshale_plugin::abi::{
    item_stack,
    worlds::{environment, explode_flag},
};
use soulshale_plugin::event::{ChatRender, PlayerChat, PlayerTextEvent};
use soulshale_plugin::prelude::*;
use soulshale_plugin::services::{self, Action, Contract, ServicePriority, Subject};
use soulshale_plugin::{
    BlockPos, BlockState, Concurrent, Ctx, Key, Owner, Vec3, World, WorldHandle, data, info, raw,
    scheduler,
};

const EVENTS: [&str; 4] = [
    "soulguard:region",
    "soulguard:cross",
    "soulguard:crossed",
    "soulguard:pvp",
];

/// In which plugins that change a game mode for a while talk to each other.
const EFFECT: &str = "soulkit:effect";
const MODES: [&str; 4] = ["survival", "creative", "adventure", "spectator"];

struct Neighbour {
    /// The name of the event that is cancelled.
    cancelled: Mutex<String>,
    /// How it changes what players say.
    speaks: Mutex<String>,
    effect: u32,
    held: Arc<Mutex<Option<Held>>>,
}

/// The game mode set for one player.
#[derive(Clone, Copy)]
struct Held {
    player: Uuid,
    mode: i64,
    /// `None` if it lies with the other plugin.
    earlier: Option<i64>,
}

fn rendered(_: &Ctx<'_>, _: &ChatRender<'_>) -> Option<Text> {
    Some(Text::plain("rendered"))
}

fn speak(neighbour: &Neighbour, ctx: &Ctx<'_>, event: &mut PlayerTextEvent<'_>) {
    match neighbour.speaks.lock().unwrap().as_str() {
        "words" => event.set_text(&Text::plain("***")),
        "renderer" => event.set_renderer(ctx, rendered),
        "line" => event.set_line(&Text::plain("a line of its own")),
        "around" => {
            event.add_before(ctx, &Text::plain("[Clan] ")).unwrap();
            event.add_after(ctx, &Text::plain(" *")).unwrap();
        }
        _ => {}
    }
}

fn mode(name: &str) -> Option<i64> {
    let at = MODES.iter().position(|mode| *mode == name)?;
    i64::try_from(at).ok()
}

/// Another plugin says something about a game mode. Answers whether it is taken.
fn hear(neighbour: &Neighbour, ctx: &Ctx<'_>, data: &[u8]) -> Result<bool> {
    let text = String::from_utf8_lossy(data);
    let mut held = neighbour.held.lock().unwrap();
    let Some(ours) = held.as_mut().filter(|held| {
        let player = format!("{:032x} game-mode ", held.player.to_u128());
        text.starts_with(&player)
    }) else {
        return Ok(false);
    };
    if let Some((_, given)) = text.split_once(" ends") {
        ours.earlier = ours.earlier.or(mode(given.trim()));
        let (player, mode) = (ours.player, ours.mode);
        drop(held);
        ctx.player(player).set_game_mode(mode)?;
    }
    Ok(true)
}

fn hold(neighbour: &Neighbour, player: Uuid, mode: i64) -> Result<()> {
    let (effect, held) = (neighbour.effect, neighbour.held.clone());
    scheduler::run_on(Owner::of_entity(player), 0, move |ctx| {
        let present = ctx.player(player).game_mode()?;
        let word = format!("{:032x} game-mode begins", player.to_u128());
        let is_taken = ctx.fire(effect, word.as_bytes())?;
        info!("heard hold: taken={is_taken}");
        let earlier = (!is_taken).then_some(present);
        *held.lock().unwrap() = Some(Held {
            player,
            mode,
            earlier,
        });
        ctx.player(player).set_game_mode(mode)
    })?;
    Ok(())
}

fn release(neighbour: &Neighbour) -> Result<()> {
    let Some(held) = neighbour.held.lock().unwrap().take() else {
        return Ok(());
    };
    let effect = neighbour.effect;
    scheduler::run_on(Owner::of_entity(held.player), 0, move |ctx| {
        let earlier = held.earlier.and_then(|mode| MODES.get(mode as usize));
        let earlier = earlier.map_or_else(String::new, |mode| format!(" {mode}"));
        let word = format!("{:032x} game-mode ends{earlier}", held.player.to_u128());
        let is_taken = ctx.fire(effect, word.as_bytes())?;
        info!("heard release: taken={is_taken}");
        match held.earlier {
            Some(mode) if !is_taken => ctx.player(held.player).set_game_mode(mode),
            _ => Ok(()),
        }
    })?;
    Ok(())
}

fn player(name: &str) -> Result<Option<Uuid>> {
    if name == "nobody" {
        return Ok(None);
    }
    Ok(Some(Player::find(name)?.uuid()))
}

fn overworld() -> Result<WorldHandle> {
    raw::worlds::find("minecraft:overworld")
}

fn block(place: &str) -> BlockPos {
    let mut numbers = place
        .split(' ')
        .map(|word| word.parse().unwrap_or_default());
    let mut next = || numbers.next().unwrap_or_default();
    BlockPos {
        x: next(),
        y: next(),
        z: next(),
    }
}

/// On the world's own thread, since the command can come from elsewhere.
fn explode(at: BlockPos) -> Result<()> {
    let world = overworld()?;
    scheduler::run_on(Owner::World(world), 0, move |ctx| {
        let [x, y, z] = [at.x, at.y, at.z].map(|c| f64::from(c) + 0.5);
        let (blocks, nobody) = (explode_flag::BREAK_BLOCKS, Uuid::from_u128(0));
        ctx.world(world)
            .explode(Vec3 { x, y, z }, 3.0, blocks, nobody)
    })?;
    Ok(())
}

/// What an action is done to: `interact@chest` names a block, `damage:cow` a kind of being and
/// `damage:Anna` a player.
fn question(what: &str) -> Result<(Action, Subject)> {
    let mut subject = Subject::new();
    let mut victim = Uuid::from_u128(1);
    let action = if let Some((action, state)) = what.split_once('@') {
        subject = subject.state(BlockState::parse(state)?);
        action
    } else if let Some((action, being)) = what.split_once(':') {
        if let Ok(player) = Player::find(being) {
            victim = player.uuid();
        } else {
            subject = subject.entity_type(Key::of(being)?);
        }
        action
    } else {
        what
    };
    let action = match action {
        "place" => Action::Place,
        "break" => Action::Break,
        "interact" => Action::Interact,
        "enter" => Action::Enter,
        _ => Action::Damage(victim),
    };
    Ok((action, subject))
}

fn may(words: &[&str]) -> Result<String> {
    let [who, what, x, y, z] = *words else {
        return Ok("<player> <action> <x> <y> <z>".to_owned());
    };
    let (action, subject) = question(what)?;
    let [x, y, z] = [x, y, z].map(|word| word.parse().unwrap_or_default());
    let at = BlockPos { x, y, z };
    let world = World(overworld()?);
    let may = services::may_subject(player(who)?, action, subject, world, at)?;
    Ok(may.to_string())
}

/// Asks the same about one block after the other, and how often the answer is yes.
fn ask_often(words: &[&str]) -> Result<String> {
    let [who, what, times] = *words else {
        return Ok("<player> <action> <times>".to_owned());
    };
    let (player, world) = (player(who)?, World(overworld()?));
    let (action, subject) = question(what)?;
    let mut yes = 0;
    for number in 0..times.parse().unwrap_or_default() {
        let (x, y, z) = (number % 120, -60, number / 120 % 120);
        let at = BlockPos { x, y, z };
        yes += i32::from(services::may_subject(player, action, subject, world, at)?);
    }
    Ok(format!("{yes} times yes"))
}

fn answer(neighbour: &Neighbour, ctx: &Ctx<'_>, line: &str) -> Result<String> {
    let (what, rest) = line.split_once(' ').unwrap_or((line, ""));
    let (first, second) = rest.split_once(' ').unwrap_or((rest, ""));
    Ok(match what {
        "may" => may(&rest.split(' ').collect::<Vec<_>>())?,
        "ask-often" => ask_often(&rest.split(' ').collect::<Vec<_>>())?,
        "providers" => {
            let all = services::providers(Contract::Protection)?;
            let all: Vec<_> = all.into_iter().map(|one| one.plugin).collect();
            all.join(" ")
        }
        "read" => services::resolve_placeholders(player(first)?, second)?,
        "break" => {
            let (player, at) = (Player::find(first)?.uuid(), block(second));
            scheduler::run_on(Owner::of_entity(player), 0, move |ctx| {
                ctx.entity(player)
                    .act(&EntityAction::break_block().pos(at))?;
                Ok(())
            })?;
            "breaks".to_owned()
        }
        "destroy" => {
            let (world, at) = (overworld()?, block(rest));
            scheduler::run_on(Owner::World(world), 0, move |ctx| {
                let nobody = Uuid::from_u128(0);
                raw::blocks::destroy(ctx, world, at, item_stack::EMPTY, nobody, 0)?;
                Ok(())
            })?;
            "destroys".to_owned()
        }
        "explode" => {
            explode(block(rest))?;
            "explodes".to_owned()
        }
        "cancel" => {
            rest.clone_into(&mut neighbour.cancelled.lock().unwrap());
            rest.to_owned()
        }
        "forge" => {
            let (event, lines) = rest.split_once(' ').unwrap_or((rest, ""));
            let kind = raw::events::kind_of(event)?;
            ctx.fire(kind, lines.replace('|', "\n").as_bytes())?;
            format!("forged {event}")
        }
        "speak" => {
            rest.clone_into(&mut neighbour.speaks.lock().unwrap());
            format!("speaks {rest}")
        }
        "hold" => {
            let Some(mode) = mode(second) else {
                return Ok(format!("no game mode: {second}"));
            };
            hold(neighbour, Player::find(first)?.uuid(), mode)?;
            "holds".to_owned()
        }
        "release" => {
            release(neighbour)?;
            "released".to_owned()
        }
        "create" => {
            World::create(rest, environment::NORMAL, "flat", Some(1))?;
            "created".to_owned()
        }
        "unload" => {
            World(raw::worlds::find(rest)?).unload(true)?;
            "unloaded".to_owned()
        }
        "hide" | "show" => {
            let (viewer, player) = (Player::find(first)?.uuid(), Player::find(second)?.uuid());
            let is_hidden = what == "hide";
            scheduler::run_on(Owner::of_entity(viewer), 0, move |ctx| {
                raw::players::set_entity_hidden(ctx, viewer, player, is_hidden)
            })?;
            rest.to_owned()
        }
        "default" => {
            let (player, is_seen) = (Player::find(first)?.uuid(), second == "true");
            scheduler::run_on(Owner::of_entity(player), 0, move |ctx| {
                ctx.entity(player).set_visible_by_default(is_seen)
            })?;
            rest.to_owned()
        }
        "sees" => {
            let seen = Player::find(second)?.uuid();
            Player::find(first)?.can_see(seen)?.to_string()
        }
        "pushes" => {
            let player = Player::find(first)?.uuid();
            scheduler::run_on(Owner::of_entity(player), 0, move |ctx| {
                let being = ctx.entity(player);
                let (server, client) = (being.pushed_on_server_now()?, being.pushed_on_client_now()?);
                info!("pushes: server {server}, client {client}");
                Ok(())
            })?;
            rest.to_owned()
        }
        "push" => {
            let (player, is_pushed) = (Player::find(first)?.uuid(), second == "true");
            scheduler::run_on(Owner::of_entity(player), 0, move |ctx| {
                ctx.entity(player).set_pushed_on_server(is_pushed)?;
                ctx.entity(player).set_pushed_on_client(is_pushed)
            })?;
            rest.to_owned()
        }
        "grant" | "deny" => {
            let is_granted = what == "grant";
            raw::commands::grant(Player::find(first)?.uuid(), second, is_granted, 0)?;
            second.to_owned()
        }
        _ => format!("unknown: {what}"),
    })
}

impl ConcurrentPlugin for Neighbour {
    fn load(load: &mut Load<Self, Concurrent>) -> Result<Self> {
        for name in EVENTS {
            load.on_custom(name)?.handle(move |this, _, event| {
                let text = String::from_utf8_lossy(event.data())
                    .trim_end()
                    .replace('\n', "|");
                // Whoever else fires it is not to be believed.
                if event.source() == "soulguard" {
                    info!("heard {name}: {text}");
                }
                if *this.cancelled.lock().unwrap() == name {
                    event.cancel();
                }
                Ok(())
            })?;
        }
        let flag = |name, kind| data!({ "name": name, "kind": kind });
        let flags = data!([
            data!({ "name": "neighbour-note", "kind": "text", "default": "none", "help": "A note." }),
            flag("rent-price", "whole"),
            flag("rent-allowed", "text"),
            flag("pvp", "state"),
            flag("1st", "state"),
        ]);
        load.offer("neighbour:soulguard", (1, 0))
            .open("describe", move |_, _, _| {
                Ok(data!({ "flags": flags.clone() }))
            })
            .register()?;
        load.on_custom(EFFECT)?
            .ignore_cancelled()
            .handle(|this, ctx, event| {
                if hear(this, ctx, event.data())? {
                    event.cancel();
                }
                Ok(())
            })?;
        load.on::<PlayerChat>().handle(|this, ctx, event| {
            speak(this, ctx, event);
            Ok(())
        })?;
        let line = Command::argument("line", ArgType::GreedyString).executes(|this, ctx, given| {
            let text = answer(this, ctx, given.string("line").unwrap_or_default())?;
            given.reply(&Text::plain(format!("neighbour: {text}")))?;
            Ok(1)
        });
        let nine = |_, name: &str| (name == "nine").then(|| "9".to_owned());
        services::register_placeholders("neighbour", ServicePriority::Normal, nine)?;
        load.command(Command::literal("neighbour").requires_level(2).then(line))?;
        Ok(Self {
            cancelled: Mutex::default(),
            speaks: Mutex::default(),
            effect: load.event_kind(EFFECT)?,
            held: Arc::default(),
        })
    }
}

soulshale_plugin::export_plugin!(concurrent Neighbour);
