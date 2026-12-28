//! What the page of a region shows.

use std::sync::Arc;

use soulguard_commands::value::offered;
use soulguard_core::flag::{self, Default, Entries, Flag, FlagSet, Group, Kind, MAX_ENTRIES, Note};
use soulguard_core::region::MAX_PEOPLE;
use soulkit_api::panel::{Block, Choice, LEGACY, Mark, Noun, Shape};
use soulkit_server::sdk::calls::Data;

/// Every panel takes so many blocks of a page.
const MOST_BLOCKS: usize = 400;
/// So many of them are none of flags, at most.
const OTHERS: usize = 21;

/// Those that change more for a player than a place where something is allowed or not.
const CAREFUL: FlagSet = FlagSet::of(&[
    flag::GAME_MODE,
    flag::CHUNK_UNLOAD,
    flag::BLOCKED_CMDS,
    flag::ALLOWED_CMDS,
]);

/// Those that hold for everybody.
const WITHOUT_GROUP: FlagSet =
    FlagSet::of(&[flag::NONPLAYER_PROTECTION_DOMAINS, flag::CHUNK_UNLOAD]);

/// The whole page.
/// `worlds` are those with regions, their ids and names.
pub fn all(worlds: &[(String, Arc<str>)]) -> Vec<Block> {
    let flags: Vec<_> = Flag::all().map(value).collect();
    let room = MOST_BLOCKS.saturating_sub(OTHERS + flags.len());
    let groups = Flag::all().filter(|flag| !flag.is_nature() && !WITHOUT_GROUP.has(*flag));
    let groups: Vec<_> = groups.take(room).map(group).collect();
    let worlds = worlds.iter();
    let worlds = worlds.map(|(id, name)| Choice::new(&**id).title(&**name));
    // At the start panels ask before a world is open, and one of no words is no shape.
    let worlds = match worlds.len() {
        0 => Shape::text(1, None),
        _ => Shape::word(worlds),
    };
    let names = Shape::word(Flag::all().map(|flag| Choice::new(flag.name())));
    let names = Shape::list(names, Flag::all().len());
    vec![
        Block::flags("flags", "Flags", Noun::new("flag", "flags"), flags),
        Block::section(
            "people",
            "People",
            [
                people(
                    "owners",
                    "Owners",
                    "May change the region with commands and do what members may.",
                )
                .mark(Mark::Careful),
                people("members", "Members", "May build here.").mark(Mark::Normal),
            ],
        ),
        Block::section(
            "overlap",
            "If regions overlap",
            [
                Block::field(
                    "priority",
                    "Priority",
                    Shape::whole(i32::MIN.into(), i32::MAX.into()),
                )
                .help("The region with the higher number decides.")
                .default(0)
                .mark(Mark::Normal),
                Block::field("parent", "Parent", Shape::checked())
                    .help("What is not set here comes from it.")
                    .optional()
                    .options()
                    .mark(Mark::Normal),
            ],
        ),
        Block::flags(
            "groups",
            "For whom flags hold",
            Noun::new("flag", "flags"),
            groups,
        )
        .help("Only for some people instead of those a flag usually holds for."),
        Block::section(
            "place",
            "Place",
            [
                Block::field("world", "World", worlds).mark(Mark::Locked),
                Block::field("area", "Area", Shape::area())
                    .help("What is protected, in the world of the region. Without it, nothing is.")
                    .optional()
                    .mark(Mark::Careful),
                Block::field("size", "Blocks", Shape::whole(0, i64::MAX))
                    .help("Of a region with many corners: of the box around it.")
                    .optional()
                    .mark(Mark::Locked),
                Block::field("flag-count", "Flags", Shape::whole(0, i64::MAX)).mark(Mark::Locked),
                Block::field("set-flags", "Flags that are set", names).mark(Mark::Locked),
            ],
        ),
    ]
}

fn people(path: &str, title: &str, help: &str) -> Block {
    let person = Shape::player().or_groups().or_names();
    let list = Block::field(path, title, Shape::list(person, MAX_PEOPLE));
    list.help(help).options()
}

/// A flag, which is missing as long as nobody has set it.
fn value(flag: Flag) -> Block {
    let mut block = Block::field(format!("flags.{flag}"), flag.name(), shape(flag.kind()));
    if flag.kind() == Kind::Text {
        block = block.with("kind", "long-text".to_owned());
    }
    let mut help = flag.help().to_owned();
    if let Some(note) = flag.note() {
        help.push_str(match note {
            Note::HighFrequency => " Only with the setting regions.high-frequency-flags.",
        });
    }
    help.push_str(match flag.kind() {
        Kind::Time => " A time from 0 to 24000, or +n and -n.",
        Kind::Place => " Written x,y,z or x,y,z,yaw,pitch.",
        Kind::Level => " Written 5 XP or 30 %placeholder%.",
        _ => "",
    });
    help.push_str(match flag {
        flag::BLOCKED_CMDS | flag::ALLOWED_CMDS => {
            " In the WASM build only with /wasm grant soulguard commands.watch."
        }
        flag::COMMAND_ON_ENTRY | flag::COMMAND_ON_EXIT => {
            " In the WASM build only with /wasm grant soulguard commands.run."
        }
        _ if flag.runs_commands() => {
            " In the WASM build only with /wasm grant soulguard commands.console."
        }
        _ => "",
    });
    let default: Option<Data> = match flag.default() {
        Default::State(state) => Some(state.name().into()),
        Default::Switch(on) => Some(on.into()),
        Default::Whole(number) => Some(number.into()),
        Default::Decimal(number) => Some(number.into()),
        Default::Text(text) => Some(text.into()),
        Default::Build => {
            help.push_str(" Not set, it follows who may build.");
            None
        }
        Default::OurText | Default::Nothing => None,
    };
    if let Some(default) = default {
        block = block.default(default);
    }
    if !help.is_empty() {
        block = block.help(help.trim());
    }
    let mark = if flag.runs_commands() || flag.plugin().is_some() {
        Mark::Power
    } else if CAREFUL.has(flag) {
        Mark::Careful
    } else {
        Mark::Normal
    };
    block.optional().mark(mark)
}

/// For whom a flag holds, if that is not as usual.
fn group(flag: Flag) -> Block {
    let usual = flag.group();
    let words = Group::ALL.into_iter().filter(|group| *group != usual);
    let words = Shape::word(words.map(|group| Choice::new(group.name())));
    Block::field(format!("groups.{flag}"), flag.name(), words)
        .help(format!("Usually for {}.", usual.name()))
        .optional()
        .mark(Mark::Normal)
}

fn shape(kind: Kind) -> Shape {
    let words = || Shape::word(offered(kind).iter().map(|word| Choice::new(*word)));
    match kind {
        Kind::State | Kind::GameMode | Kind::Weather | Kind::Glide => words(),
        Kind::Switch => Shape::yes_no(),
        Kind::Whole => Shape::whole(i32::MIN.into(), i32::MAX.into()),
        Kind::Count => Shape::whole(0, i32::MAX.into()),
        Kind::Decimal => Shape::new("decimal"),
        Kind::Text => Shape::text(0, None).markup(LEGACY),
        Kind::Time | Kind::Level | Kind::Permission | Kind::Place => Shape::checked(),
        Kind::List(entries) => {
            let of = match entries {
                Entries::Disabled | Entries::Thrown | Entries::Benches => words(),
                Entries::Beings => Shape::id(Some("entity_type")),
                Entries::EffectNames => Shape::id(Some("mob_effect")),
                Entries::Names => Shape::text(1, None),
                // Each is written in one way, whatever way it was typed.
                _ => Shape::checked(),
            };
            Shape::list(of, MAX_ENTRIES)
        }
    }
}
