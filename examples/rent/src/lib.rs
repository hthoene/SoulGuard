//! The example of SoulGuard: a plugin that lets the rooms of a hotel, each a region inside that of
//! the house, through the crate `soulguard-api`. It runs without SoulGuard as well, and says so when
//! it is asked for something.
//!
//! `/rent <deed> [text] [field=value]…` does one thing at a time, from the console too, and tells
//! what came of it. `scripts/interface.py` tries SoulGuard that way.
//!
//! | Deed | What it does |
//! |---|---|
//! | `build <rooms>` | makes the hotel and its rooms, all in one call |
//! | `let <room> to=<player>` | the player becomes a member of the room and may open its chests |
//! | `end <room>` | nobody is a member any more |
//! | `change <region>` | any single change; the fields are those of [`Change`]: `do=make priority=3 flag.pvp=deny`. With `seen.flags.pvp=<version>` only if the value is still that one |
//! | `show <region>` | tells what a region has, with `versions=true` also the versions |
//! | `saved <region>` | tells whether values with these versions are on the disk: `seen.flags.pvp=<version>` |
//! | `list` | tells which regions there are: `owner=Kim after=hotel count=5` |
//! | `at <x,y,z>` | tells which regions are there and what `flag=pvp` comes to, also `player=Kim` |
//! | `may <x,y,z>` | tells whether somebody may do there what asks `flag=chest-access`, or build without it: `player=Kim`, `standing=member`, `from=<x,y,z>` |
//! | `shut <room>`, `open <room>` | nobody comes into the room while it is cleaned, whatever its region says |
//! | `price <x,y,z>` | tells what a night costs there and whether the room may be let, which admins say with the flags of this plugin: `/rg flag room-001 rent-price 25` |
//! | `many <places>` | asks for that many places at once |
//! | `pass <player>` | tells whether regions hold somebody up |
//! | `cost <calls>` | how long a call takes |
//! | `pages` | changes values on all pages for a panel and puts them back; the log says what is wrong. Only natively |
//!
//! `java/` is a plugin in Java that uses SoulGuard, too.

#![deny(unsafe_code)]

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Instant;

use soulguard_api::{
    ARE_SAVED, Act as Do, At, BYPASS, CHANGE, CROSS, CROSSED, Change, Changes, Children, FLAGS_AT,
    FLAGS_TEST, Fault, Flag, Flags, GET, IfExists, LIST, List, Otherwise, PVP, Part, Passing,
    Person, REGION, REGIONS_AT, SAVED, SOULGUARD, Seen, Shape, Standing, State, Stored, Test,
    Unsure, Versions, Which, Wrong, add_flags, change, flag_at, region, regions, regions_at,
};
use soulkit::arguments;
use soulkit::command::kind::{Choice, Word, Words};
use soulkit::command::{App, Command, Commands, Optional, Required};
use soulkit::message::Message;
use soulkit_api::panel::testing::Trial;
use soulkit_server::sdk::{self, BlockPos, Ctx, info, prelude::*};
use soulkit_server::{Act, Kit, act};

/// Where the hotel is, unless `world=` says something else.
const WORLD: &str = "minecraft:overworld";
/// A room is so many blocks wide.
const WIDTH: i32 = 8;

const PRICE: Flag<i32> = Flag::new("rent-price", "What a night in this room costs.").default("10");
const ALLOWED: Flag<State> =
    Flag::new("rent-allowed", "Whether this room may be let.").default("allow");

/// The rooms that are being cleaned.
static SHUT: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

fn shut() -> MutexGuard<'static, BTreeSet<String>> {
    SHUT.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the library has to know about the plugin.
#[derive(Debug)]
struct Rent;

impl App for Rent {
    type Own = ();
    type Effect = Act;
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Deed {
    Build,
    Let,
    End,
    Change,
    Show,
    Saved,
    List,
    At,
    May,
    Shut,
    Open,
    Price,
    Many,
    Pass,
    Cost,
    Pages,
}

const DEEDS: Choice<Deed> = Choice(&[
    (&["build"], Deed::Build),
    (&["let"], Deed::Let),
    (&["end"], Deed::End),
    (&["change"], Deed::Change),
    (&["show"], Deed::Show),
    (&["saved"], Deed::Saved),
    (&["list"], Deed::List),
    (&["at"], Deed::At),
    (&["may"], Deed::May),
    (&["shut"], Deed::Shut),
    (&["open"], Deed::Open),
    (&["price"], Deed::Price),
    (&["many"], Deed::Many),
    (&["pass"], Deed::Pass),
    (&["cost"], Deed::Cost),
    (&["pages"], Deed::Pages),
]);

arguments! {
    struct Input for Rent {
        deed: Deed = Required(DEEDS),
        text: Option<String> = Optional(Word),
        fields: Option<String> = Optional(Words),
    }
}

const COMMANDS: Commands<Rent> = &[&[&Command::new(&["rent"], "rent.use", |given, _| {
    let Input { deed, text, fields } = Input::read(given)?;
    let (text, fields) = (text.unwrap_or_default(), fields.unwrap_or_default());
    Ok(act(move |here| {
        let Some(ctx) = here.ctx() else {
            return Ok(Vec::new());
        };
        let said = match run(ctx, deed, &text, &Fields::read(&fields)) {
            Ok(said) => said,
            Err(Fault::Missing(why)) => format!("no SoulGuard: {why}"),
            Err(Fault::Refused(no)) => {
                let index = no.get::<u32>("index");
                let index = index.map_or(String::new(), |index| format!(" (change {index})"));
                let conflicts = no.conflicts().into_iter().map(|conflict| {
                    let by = conflict.by.map_or("nobody knows".to_owned(), |by| {
                        format!("{} {}", by.kind.word(), by.id.unwrap_or_default())
                    });
                    let (field, version) = (conflict.field, conflict.version);
                    let value = conflict.value;
                    format!("; {field} is {value:?}, version {version}, by {by}")
                });
                let conflicts: String = conflicts.collect();
                format!(
                    "SoulGuard refuses, {}{index}: {}{conflicts}",
                    no.reason.word(),
                    no.text
                )
            }
            Err(fault) => format!("failed: {fault}"),
        };
        Ok(vec![Message::text(format!("rent {deed:?}: {said}"))])
    }))
})
.text("")
.takes(Input::PARAMS)]];

/// What is typed as `field=value`.
struct Fields<'a> {
    text: &'a str,
    all: Vec<(&'a str, &'a str)>,
}

impl<'a> Fields<'a> {
    fn read(text: &'a str) -> Self {
        let fields = text.split_whitespace();
        let fields = fields.map(|one| one.split_once('=').unwrap_or((one, "")));
        let all = fields.collect();
        Self { text, all }
    }

    fn get(&self, name: &str) -> Option<&'a str> {
        let mut fields = self.all.iter();
        fields
            .find(|(field, _)| *field == name)
            .map(|(_, value)| *value)
    }

    fn world(&self) -> &'a str {
        self.get("world").unwrap_or(WORLD)
    }

    /// The versions somebody has seen, `seen.flags.pvp=<version>`.
    fn seen(&self) -> Result<Versions, Fault> {
        let seen = self.all.iter().filter_map(|(field, version)| {
            let field = field.strip_prefix("seen.")?;
            Some(version.parse().map(|version| (field.to_owned(), version)))
        });
        Ok(seen.collect::<Result<_, Wrong>>()?)
    }

    fn player(&self, name: &str) -> Result<Option<Uuid>, Fault> {
        self.get(name).map(player).transpose()
    }

    fn number(&self, name: &str) -> Result<Option<u32>, Fault> {
        self.get(name).map(number).transpose()
    }
}

fn run(ctx: &Ctx<'_>, deed: Deed, text: &str, fields: &Fields<'_>) -> Result<String, Fault> {
    let world = fields.world();
    match deed {
        Deed::Build => build(ctx, number(text)?),
        Deed::Let => {
            let guest = fields
                .player("to")?
                .ok_or_else(|| wrong("who gets it? to=<player>"))?;
            // Nothing else about the room changes, and nobody else can change it meanwhile.
            let room = Change::set(text)
                .add_member(guest)
                .flag("chest-access", "allow");
            let room = room.group("chest-access", "members");
            Ok(format!("{} changed", change(ctx, world, vec![room])?))
        }
        Deed::End => {
            let mut room = Change::set(text).no_flag("chest-access");
            room.members = Some(Vec::new());
            Ok(format!("{} changed", change(ctx, world, vec![room])?))
        }
        Deed::Change => {
            let one = one_change(text, fields)?;
            if one.expects.is_empty() {
                return Ok(format!("{} changed", change(ctx, world, vec![one])?));
            }
            let wanted = Changes::of(world, vec![one]).with_versions();
            let changed = SOULGUARD.call(ctx, &CHANGE, wanted)?;
            let now = changed.regions.unwrap_or_default().pop();
            let now = now.map_or(String::new(), |now| versions(&now.versions));
            Ok(format!("{} changed, now {now}", changed.changed))
        }
        Deed::Saved => {
            let seen = Seen {
                name: text.to_owned(),
                versions: fields.seen()?,
            };
            let world = world.to_owned();
            let regions = vec![seen];
            let kept = SOULGUARD.call(ctx, &ARE_SAVED, Unsure { world, regions })?;
            let states: Vec<_> = kept.regions.iter().map(Stored::word).collect();
            let why = kept.text.unwrap_or_default();
            Ok(format!(
                "{}, everything: {}. {why}",
                states.join(", "),
                kept.all
            ))
        }
        Deed::Show if fields.get("versions").is_some() => {
            let which = Which::of(world, text).with_versions();
            Ok(versions(&SOULGUARD.call(ctx, &GET, which)?.versions))
        }
        Deed::Show => {
            let region = region(ctx, world, text)?;
            let area = region
                .area
                .map_or("nowhere".to_owned(), |area| area.to_string());
            let parent = region.parent.unwrap_or_else(|| "nobody".to_owned());
            Ok(format!(
                "{} is {area}, priority {}, child of {parent}, owners {:?}, members {:?}, flags {:?}, \
                 for {:?}",
                region.name,
                region.priority,
                names(&region.owners),
                names(&region.members),
                region.flags,
                region.groups
            ))
        }
        Deed::List => {
            // Here the first word is a field as well.
            let all = format!("{text} {}", fields.text);
            list(ctx, &Fields::read(&all))
        }
        Deed::At => {
            let at = block(text)?;
            let flag = fields.get("flag").unwrap_or("pvp");
            let value = flag_at(ctx, flag, world, at, fields.player("player")?)?;
            let names = regions_at(ctx, world, at)?.join(", ");
            let value = value.unwrap_or_else(|| "nothing".to_owned());
            Ok(format!("[{names}], {flag} is {value}"))
        }
        Deed::May => {
            let flags = fields.get("flag").map(str::to_owned);
            let test = Test {
                flags: flags.into_iter().collect(),
                world: world.to_owned(),
                at: Some(block(text)?),
                places: None,
                player: fields.player("player")?,
                standing: fields.get("standing").map(Standing::from),
                from: fields.get("from").map(block).transpose()?,
                otherwise: fields.get("otherwise").map(Otherwise::from),
            };
            let tested = SOULGUARD.call(ctx, &FLAGS_TEST, test)?;
            Ok(format!("{}", tested.allowed.unwrap_or_default()))
        }
        Deed::Shut => {
            let is_new = shut().insert(text.to_owned());
            Ok(format!("nobody comes into {text}, new: {is_new}"))
        }
        Deed::Open => Ok(format!("{text} was shut: {}", shut().remove(text))),
        Deed::Price => {
            let (at, player) = (block(text)?, fields.player("player")?);
            let price = PRICE.at(ctx, world, at, player)?.unwrap_or_default();
            let is_let = ALLOWED.at(ctx, world, at, player)? != Some(State::Deny);
            Ok(format!("{price} a night, may be let: {is_let}"))
        }
        Deed::Many => many(ctx, number(text)?),
        Deed::Pass => {
            let player = player(text)?;
            let world = world.to_owned();
            let passes = SOULGUARD.call(ctx, &BYPASS, Passing { player, world })?;
            Ok(format!("bypass {}", passes.bypass))
        }
        Deed::Cost => cost(ctx, number(text)?),
        Deed::Pages => pages(),
    }
}

/// The room with this number: one beside the other.
fn room(number: u32) -> Shape {
    let x = i32::try_from(number).unwrap_or(0).saturating_mul(WIDTH);
    let corners = [(x, 70, 0), (x + WIDTH - 1, 74, WIDTH - 1)];
    Shape::Cuboid {
        world: WORLD.to_owned(),
        corners: corners.map(|(x, y, z)| BlockPos { x, y, z }),
    }
}

/// All rooms or none are there afterwards. Whoever lives in one stays, since it is kept as it is.
fn build(ctx: &Ctx<'_>, rooms: u32) -> Result<String, Fault> {
    // Has no place of its own, only what all rooms have in common.
    let hotel = Change::make("hotel").flag("pvp", "deny").priority(1);
    let rooms = (0..rooms).map(|number| {
        let name = format!("room-{number:03}");
        Change::make(name)
            .area(room(number))
            .parent("hotel")
            .priority(2)
    });
    let all = std::iter::once(hotel).chain(rooms);
    let all = all.map(|one| one.if_exists(IfExists::Keep)).collect();
    Ok(format!("{} changed", change(ctx, WORLD, all)?))
}

/// A change out of typed fields.
fn one_change(name: &str, fields: &Fields<'_>) -> Result<Change, Fault> {
    let mut change = Change::set(name);
    change.expects = fields.seen()?;
    fields
        .all
        .iter()
        .try_fold(change, |mut change, &(field, value)| {
            let person = || match value.split_once(':') {
                Some(("n", name)) => Ok(Person::Name(name.to_owned())),
                Some(("g", group)) => Ok(Person::Group(group.to_owned())),
                _ => player(value).map(Person::Player),
            };
            if let Some(flag) = field.strip_prefix("flag.") {
                // So that values with spaces can be typed.
                let value = value.replace('+', " ");
                return Ok(if value.is_empty() {
                    change.no_flag(flag)
                } else {
                    change.flag(flag, value)
                });
            }
            if let Some(flag) = field.strip_prefix("group.") {
                return Ok(change.group(flag, value));
            }
            Ok(match field {
                "world" => change,
                seen if seen.starts_with("seen.") => change,
                "do" => {
                    change.r#do = Do::from(value);
                    change
                }
                "area" if value.is_empty() => {
                    change.area = Some(None);
                    change
                }
                "area" => change.area(value.replace('+', " ").parse()?),
                "priority" => change.priority(value.parse().map_err(|_| wrong(value))?),
                "parent" if value.is_empty() => change.no_parent(),
                "parent" => change.parent(value),
                "if-exists" => change.if_exists(IfExists::from(value)),
                "children" => change.children(Children::from(value)),
                "add-owner" => change.add_owner(person()?),
                "add-member" => change.add_member(person()?),
                "remove-owner" => change.remove_owner(person()?),
                "remove-member" => change.remove_member(person()?),
                _ => return Err(wrong(&format!("there is no field {field}"))),
            })
        })
}

fn list(ctx: &Ctx<'_>, fields: &Fields<'_>) -> Result<String, Fault> {
    let area = fields
        .get("area")
        .map(|area| area.replace('+', " ").parse());
    let only = fields
        .get("only")
        .map(|only| only.split(',').map(Part::from).collect());
    let wanted = List {
        area: area.transpose()?,
        owner: fields.player("owner")?,
        member: fields.player("member")?,
        after: fields.get("after").map(str::to_owned),
        count: fields.number("count")?.unwrap_or(100),
        only,
        ..List::of(fields.world())
    };
    let first = SOULGUARD.call(ctx, &LIST, wanted.clone())?;
    let all = regions(ctx, &wanted)?;
    let (first, count) = (first.entries.len(), all.len());
    let named = all.iter().take(5).map(|region| region.name.as_str());
    let named: Vec<_> = named.collect();
    let flags: usize = all.iter().map(|region| region.flags.len()).sum();
    Ok(format!(
        "{count} regions with {flags} flags, {first} in the first part: {}",
        named.join(", ")
    ))
}

/// Many questions as one call, which is much cheaper than one after the other.
fn many(ctx: &Ctx<'_>, count: u32) -> Result<String, Fault> {
    let places = 0..i32::try_from(count).unwrap_or(i32::MAX);
    let places: Vec<_> = places.map(|x| BlockPos { x, y: 70, z: 0 }).collect();
    let world = WORLD.to_owned();
    let asked = At {
        world: world.clone(),
        at: None,
        places: Some(places.clone()),
    };
    let names = SOULGUARD.call(ctx, &REGIONS_AT, asked)?.places;
    let asked = Flags {
        flags: vec!["pvp".to_owned(), "tnt".to_owned()],
        world,
        at: None,
        places: Some(places),
        player: None,
    };
    let flags = SOULGUARD.call(ctx, &FLAGS_AT, asked)?.places;
    let (names, flags) = (names.unwrap_or_default(), flags.unwrap_or_default());
    let inside = names.iter().filter(|names| !names.is_empty()).count();
    let peaceful = |flags: &&soulguard_api::Values| {
        let pvp = flags.get("pvp").cloned().flatten();
        pvp.as_deref() == Some("deny")
    };
    let peaceful = flags.iter().filter(peaceful).count();
    Ok(format!(
        "{} places, {inside} in regions, no fights at {peaceful}",
        names.len()
    ))
}

/// How long a call takes that asks for a flag at a place.
fn cost(ctx: &Ctx<'_>, calls: u32) -> Result<String, Fault> {
    let at = BlockPos { x: 1, y: 71, z: 1 };
    let player = Uuid::from_u128(1);
    let mut best = f64::INFINITY;
    for _ in 0..10 {
        let start = Instant::now();
        for _ in 0..calls.max(1) {
            flag_at(ctx, "pvp", WORLD, at, Some(player))?;
        }
        best = best.min(start.elapsed().as_secs_f64() / f64::from(calls.max(1)));
    }
    Ok(format!("{:.2} µs a call", best * 1e6))
}

fn wrong(what: &str) -> Fault {
    Error::msg(what.to_owned()).into()
}

fn number(text: &str) -> Result<u32, Fault> {
    text.parse().map_err(|_| wrong("that is no number"))
}

/// A player in the game, or `nobody`, whom no region knows.
fn player(text: &str) -> Result<Uuid, Fault> {
    if text == "nobody" {
        return Ok(Uuid::from_u128(1));
    }
    Ok(Player::find(text)?.uuid())
}

fn block(text: &str) -> Result<BlockPos, Fault> {
    let numbers: Result<Vec<i32>, _> = text.split(',').map(str::parse).collect();
    match numbers.as_deref() {
        Ok(&[x, y, z]) => Ok(BlockPos { x, y, z }),
        _ => Err(wrong("that is no block x,y,z")),
    }
}

fn versions(versions: &Versions) -> String {
    let each = versions
        .iter()
        .map(|(field, version)| format!("{field}={version}"));
    each.collect::<Vec<_>>().join(" ")
}

fn names(people: &[Person]) -> Vec<String> {
    people.iter().map(ToString::to_string).collect()
}

/// Plays a panel for the pages, on a thread of its own, since it waits for the disk.
fn pages() -> Result<String, Fault> {
    let trial = || {
        let start = Instant::now();
        let trial = Trial::on_server("soulguard");
        let faults = trial
            .example("regions", "minecraft:overworld suite", BTreeMap::new())
            .example("worlds", "minecraft:the_nether", BTreeMap::new())
            .faults();
        for fault in &faults {
            info!("rent finds on a page: {fault}");
        }
        let (count, seconds) = (faults.len(), start.elapsed().as_secs_f32());
        info!("rent has tried the pages in {seconds:.1} s, {count} faults");
    };
    let thread = thread::Builder::new().name("rent-pages".to_owned());
    thread
        .spawn(trial)
        .map_err(|error| Error::msg(error.to_string()))?;
    Ok("begun".to_owned())
}

struct RentPlugin;

impl Plugin for RentPlugin {
    fn load(load: &mut Load<Self>) -> Result<Self> {
        Kit::<Rent>::new("rent", COMMANDS, |_| ()).load(load)?;
        add_flags(load, "rent", [PRICE.describe(), ALLOWED.describe()])?;
        REGION.listen(load, |_, _, told| {
            let by = told.by.as_deref().unwrap_or("nobody else");
            let region = told.region.as_ref().map_or("all", |region| &region.name);
            info!("rent hears: {} {region}, by {by}", told.change.word());
            Ok(())
        })?;
        SAVED.listen(load, |_, _, told| {
            let why = told.text.as_deref().unwrap_or_default();
            info!("rent hears: {} is saved: {} {why}", told.world, told.saved);
            Ok(())
        })?;
        CROSS.listen(load, |_, _, step| {
            // Regions permit it, and whoever cancels it keeps the player where they are.
            if step.entered.iter().any(|name| shut().contains(name)) {
                step.cancel();
            }
            Ok(())
        })?;
        CROSSED.listen(load, |_, ctx, step| {
            // SoulGuard is in the middle of telling this, and can be asked all the same.
            let there = match regions_at(ctx, &step.world, step.to) {
                Ok(names) => names.join(", "),
                Err(fault) => fault.to_string(),
            };
            info!(
                "rent hears: into {:?}, out of {:?}, now in [{there}]",
                step.entered, step.left
            );
            Ok(())
        })?;
        // The crate reads the lines SoulGuard tells. This hears the same event with fields, as plugins in
        // other languages do; the server lets only SoulGuard publish it.
        if let Some(pvp) = PVP.with_fields() {
            pvp.listen(load, |_, _, fight| {
                let region = fight.region.as_deref().unwrap_or("no region");
                info!("rent hears: a fight at {}, refused by {region}", fight.at.x);
                Ok(())
            })?;
        }
        Ok(Self)
    }
}

sdk::export_plugin!(RentPlugin);
