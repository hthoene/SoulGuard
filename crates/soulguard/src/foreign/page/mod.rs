//! The regions as a page of a panel. Whoever changes them there needs the permissions of the
//! commands, and has to be in the game or at the console.

mod blocks;
mod object;
mod server;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash as _, Hasher as _};
use std::sync::Arc;

use soulguard_commands::rights::{Part, Rights};
use soulguard_commands::value;
use soulguard_core::decide::Identity;
use soulguard_core::flag::{Flag, Group, Value};
use soulguard_core::region::{People, Region, RegionId, Shape};
use soulguard_core::set::{Act, Children, Failed, RegionChange, RegionNo, Wanted, WantedPeople};
use soulguard_core::view::{View, World};
use soulkit::message::Message;
use soulkit_api::panel::{Asks, Choice, MOST_PATH, Mark, Noun, Options};
use soulkit_api::{Reason, Refused, Unknown, Value as _, Wrong};
use soulkit_server::Soon;
use soulkit_server::panel::{Ask, Asker, Found, No, Objects, Pages, Panel, Ready, Step, Table};
use soulkit_server::sdk::Uuid;
use soulkit_server::sdk::calls::{Data, PluginKind};

use super::change::{refused, shape};
use crate::worlds::Exchange;
use object::{Object, Spot, persons, read, text};
pub use server::Server;

/// What the page is called, for ever.
pub const REGIONS_PAGE: &str = "regions";

/// What somebody needs to see regions, as with `/rg list` and `/rg info`.
const TO_SEE: [&str; 2] = ["soulguard.region.list", "soulguard.region.info"];

/// So often it is tried again if somebody else changes regions at the same moment.
const TRIES: usize = 5;

/// So many proposals an answer has.
const PROPOSED: usize = 50;

/// Where the regions are, and who the people. A test has no server.
pub trait Ground: Send + Sync + 'static {
    /// All worlds as they are.
    fn view(&self) -> Arc<View>;
    /// The id of the world with this name.
    fn id(&self, world: &str) -> Option<String>;
    /// Knows players and types.
    fn identity(&self) -> &dyn Identity;
    /// A message as English text.
    fn say(&self, message: &Message) -> String;
    /// Whether a player is in the game.
    fn is_online(&self, player: u128) -> bool;
    /// Whether a player in the game has a permission.
    fn holds(&self, player: u128, node: &str) -> bool;
    /// The name of a player the server knows.
    fn name(&self, player: u128) -> Option<String>;
    /// The player with this name, if the server knows one.
    fn player(&self, name: &str) -> Option<u128>;
    /// The players in the game.
    fn players(&self) -> Vec<u128>;
    /// Exchanges regions, all or none; `false` if they are not the old ones any more.
    fn exchange(&self, who: &Asker, all: &[Exchange]) -> bool;
    /// What writes them.
    fn saving(&self) -> &Soon;
    /// Why the regions of the world with this name are not in their file.
    fn problem(&self, world: &Arc<str>) -> Option<String>;
}

/// The page, for a panel.
pub fn pages(ground: impl Ground) -> Pages {
    let regions = Arc::new(Regions {
        ground,
        whole: Region::new(RegionId::global(), Shape::Nowhere),
    });
    let mut table = Table::new(REGIONS_PAGE, "Regions", Arc::clone(&regions))
        .info(|info| {
            let help = "Protected places. New ones are made in the game: select two corners and \
                        type /rg define.";
            info.help = Some(help.to_owned());
            info.mark = Mark::Careful;
        })
        .object(|| Flag::all().len() as u64, blocks::all)
        .noun(Noun::new("region", "regions"), "No regions yet.")
        .columns(["world", "owners", "size", "flag-count", "priority"])
        .filters(["world", "owners", "members"])
        .can_remove("The place is not protected any more, at once. Blocks stay as they are.");
    for path in ["owners", "members"] {
        let asked = Arc::clone(&regions);
        table = table.options(path, move |options| asked.people(options));
    }
    let table = table.options("parent", move |options| regions.parents(options));
    Panel::new("soulguard").table(table).pages()
}

/// What a region of the world with this id is called on the page.
pub fn name(world: &str, region: &RegionId) -> String {
    let name = format!("{world} {region}");
    if name.chars().count() <= MOST_PATH {
        return name;
    }
    // A region can have a longer name than an object.
    let mut hasher = DefaultHasher::new();
    region.hash(&mut hasher);
    format!("{world} #{:x}", hasher.finish())
}

struct Regions<G> {
    ground: G,
    /// Stands for the region of a whole world as long as nobody has set anything there.
    whole: Region,
}

/// What is to be different in a world.
struct Plan<'a> {
    world: &'a World,
    /// The places of the objects the changes come from.
    from: Vec<usize>,
    changes: Vec<RegionChange>,
}

impl<G: Ground> Regions<G> {
    /// The worlds whose regions are known, with their ids.
    fn worlds<'v>(&self, view: &'v View) -> Vec<(String, &'v World)> {
        let worlds = view.worlds();
        let worlds = worlds.filter(|world| world.is_open && world.settings.regions.enable);
        let worlds = worlds.filter_map(|world| Some((self.ground.id(&world.name)?, world)));
        worlds.collect()
    }

    /// All regions of a world, the one for the whole world as well.
    fn spots<'a>(&'a self, id: &'a str, world: &'a World) -> impl Iterator<Item = Spot<'a>> {
        let spot = move |region: &'a Region, number: Option<RegionNo>| Spot {
            id,
            world,
            region,
            number,
        };
        let regions = world.regions.iter();
        let regions = regions.map(move |(number, region)| spot(region, Some(number)));
        let whole = world.regions.global().is_none();
        regions.chain(whole.then(|| spot(&self.whole, None)))
    }

    /// Runs `ask` on the region with this name on the page.
    fn with<R>(&self, view: &View, name: &str, ask: impl FnOnce(&Spot<'_>) -> R) -> Option<R> {
        let (id, region) = name.split_once(' ')?;
        let mut worlds = self.worlds(view).into_iter();
        let (id, world) = worlds.find(|(known, _)| known == id)?;
        let mut spots = self.spots(&id, world);
        if region.starts_with('#') {
            return spots.find(|spot| spot.name() == name).as_ref().map(ask);
        }
        let region = RegionId::parse(region).ok()?;
        let Some(number) = world.regions.find(&region) else {
            let whole = region.is_global().then(|| spots.last())?;
            return whole.as_ref().map(ask);
        };
        let spot = Spot {
            id: &id,
            world,
            region: world.regions.get(number)?,
            number: Some(number),
        };
        Some(ask(&spot))
    }

    /// Players in the game and whoever else has the name that was typed.
    fn people(&self, options: &Options) -> Vec<Choice> {
        let typed = options.text.as_deref().unwrap_or_default().trim();
        let lower = typed.to_lowercase();
        let online = self.ground.players().into_iter();
        let other = self.ground.player(typed).filter(|_| !typed.is_empty());
        let mut players: Vec<_> = online.chain(other).collect();
        players.sort_unstable();
        players.dedup();
        let players = players.into_iter().filter_map(|player| {
            let name = self.ground.name(player)?;
            let is_meant = name.to_lowercase().contains(&lower);
            is_meant.then(|| Choice::new(object::uuid(player)).title(name))
        });
        let mut players: Vec<_> = players.take(PROPOSED - 1).collect();
        if !typed.is_empty() {
            let group = lower.strip_prefix("g:").unwrap_or(&lower);
            players.push(Choice::new(format!("g:{group}")).title(format!("Group {group}")));
        }
        players
    }

    /// The regions of the same world.
    fn parents(&self, options: &Options) -> Vec<Choice> {
        let typed = options.text.as_deref().unwrap_or_default();
        let typed = typed.trim().to_ascii_lowercase();
        let find = |spot: &Spot<'_>| {
            let regions = &spot.world.regions;
            let found = regions.next_by_name(None, PROPOSED, None, |number, region| {
                let id = &region.id;
                !id.is_global()
                    && Some(number) != spot.number
                    && id.as_str().to_ascii_lowercase().contains(&typed)
            });
            let found = found.into_iter().filter_map(|number| regions.get(number));
            found
                .map(|region| Choice::new(region.id.as_str()))
                .collect()
        };
        let object = options.object.as_deref().unwrap_or_default();
        self.with(&self.ground.view(), object, find)
            .unwrap_or_default()
    }

    /// Whether somebody may change regions at all; the player, or `None` for who needs no
    /// permission here: the console, and an agent, whose rights the plugin that lets it in has checked.
    fn changer(&self, who: &Asker) -> Result<Option<u128>, Refused> {
        match (&who.person.kind, who.person.player) {
            (Asks::Console | Asks::Agent, _) => Ok(None),
            (Asks::Player, Some(player)) if self.ground.is_online(player.to_u128()) => {
                Ok(Some(player.to_u128()))
            }
            (Asks::Player, Some(_)) => {
                let text = "your permissions are only known while you are in the game: join, and \
                            try it again";
                Err(Refused::new(Reason::Offline, text))
            }
            _ => {
                let text =
                    "regions are changed by players in the game, by agents and by the console";
                Err(Refused::new(Reason::NotAllowed, text))
            }
        }
    }

    /// The worlds as they shall be, unless something forbids it.
    fn plan(&self, view: &View, step: &Step<Object>) -> Result<Vec<Exchange>, Refused> {
        let mut plans: BTreeMap<&Arc<str>, Plan<'_>> = BTreeMap::new();
        let changer = self.changer(step.who())?;
        let worlds = self.worlds(view);
        for (index, ready) in step.wanted().iter().enumerate() {
            let missing = || Refused::not_found("region");
            let change = self.with(view, &ready.name, |spot| {
                Ok::<_, Refused>((spot.id.to_owned(), self.change(spot, ready, step)?))
            });
            let (id, change) = change.ok_or_else(missing)??;
            let world = worlds.iter().find(|(known, _)| *known == id);
            let (_, world) = world.ok_or_else(missing)?;
            if !step.is_back() {
                let checked = Rights {
                    world,
                    player: changer,
                    holds: &|node| changer.is_some_and(|player| self.ground.holds(player, node)),
                    identity: self.ground.identity(),
                    name: &|player| self.ground.name(player),
                };
                checked.check(&change).map_err(|no| {
                    let path = match no.part {
                        Part::Region => String::new(),
                        Part::Area => "area".to_owned(),
                        Part::Priority => "priority".to_owned(),
                        Part::Parent => "parent".to_owned(),
                        Part::Owners => "owners".to_owned(),
                        Part::Members => "members".to_owned(),
                        Part::Flag(flag) => format!("flags.{flag}"),
                    };
                    step.forbid(ready, &path, self.ground.say(&no.why))
                })?;
            }
            let plan = plans.entry(&world.name).or_insert_with(|| Plan {
                world,
                from: Vec::new(),
                changes: Vec::new(),
            });
            plan.from.push(index);
            plan.changes.push(change);
        }
        let exchange = |plan: Plan<'_>| {
            let old = plan.world.regions.clone();
            let mut new = old.clone();
            new.apply(&plan.changes)
                .map_err(|failed| unfit(step, &plan, failed))?;
            Ok(Exchange {
                world: plan.world.key,
                old,
                new,
            })
        };
        plans.into_values().map(exchange).collect()
    }

    /// The change that makes a region what it shall be.
    fn change(
        &self,
        spot: &Spot<'_>,
        ready: &Ready<Object>,
        step: &Step<Object>,
    ) -> Result<RegionChange, Refused> {
        let id = spot.region.id.clone();
        let (before, after) = match (&ready.before, &ready.after) {
            (Some(before), Some(after)) => (&before.0, &after.0),
            (_, None) => {
                removable(spot, ready, step)?;
                let act = Act::Remove(Children::Refuse);
                return Ok(RegionChange { id, act });
            }
            (None, Some(_)) => {
                let text = "a region that is gone does not come back here: /rg define makes it";
                return Err(Refused::new(Reason::Closed, text));
            }
        };
        let mut wanted = Wanted::default();
        let refuse = |path: &str, what: String| step.refuse(ready, path, what);
        let paths = before
            .keys()
            .chain(after.keys().filter(|path| !before.contains_key(*path)));
        for path in paths {
            let (old, new) = (before.get(path), after.get(path));
            if old == new {
                continue;
            }
            match (path.split_once('.'), &**path) {
                (Some(("flags", name)), _) => {
                    let flag = Flag::find(name).ok_or_else(|| gone(name))?;
                    let value = new.map(|new| self.value(spot, flag, new, step.who()));
                    let value = value.transpose().map_err(|no| match no {
                        Bad::Wrong(what) => refuse(path, what),
                        Bad::Forbidden(what) => step.forbid(ready, path, what),
                    })?;
                    let group = after.get(&format!("groups.{name}")).and_then(group);
                    if let (None, Some(group)) = (&value, group) {
                        // It would go with the value.
                        wanted.groups.push((flag, Some(group)));
                    }
                    wanted.flags.push((flag, value));
                }
                (Some(("groups", name)), _) => {
                    let flag = Flag::find(name).ok_or_else(|| gone(name))?;
                    let has_value =
                        |of: &BTreeMap<String, Data>| of.contains_key(&format!("flags.{name}"));
                    if new.is_some() || has_value(after) || !has_value(before) {
                        wanted.groups.push((flag, new.and_then(group)));
                    }
                }
                (_, "area") => {
                    let area = new.map(|new| area(new, spot.id)).transpose();
                    let area = area.map_err(|wrong| refuse(path, wrong.to_string()))?;
                    wanted.shape = Some(area.unwrap_or(Shape::Nowhere));
                }
                (_, "priority") => {
                    wanted.priority = new.and_then(|new| new.to::<i32>().ok());
                }
                (_, "parent") => {
                    let id = new.map(|new| RegionId::parse(text(new)));
                    let id = id.transpose();
                    let wrong = |_| refuse(path, "this can be no name of a region".to_owned());
                    wanted.parent = Some(id.map_err(wrong)?);
                }
                (_, "owners") => wanted.owners = differing(old, new),
                (_, "members") => wanted.members = differing(old, new),
                _ => {}
            }
        }
        let act = Act::Set(Box::new(wanted));
        Ok(RegionChange { id, act })
    }

    /// The value a flag shall have.
    fn value(&self, spot: &Spot<'_>, flag: Flag, new: &Data, who: &Asker) -> Result<Value, Bad> {
        let view = self.ground.view();
        let is_let = who.kind != PluginKind::Sandboxed || view.settings.api.commands_from_sandbox;
        if flag.runs_commands() && !is_let {
            let what = "plugins in the sandbox may not set flags that run commands: the setting \
                        api.commands-from-sandbox allows it";
            return Err(Bad::Forbidden(what.to_owned()));
        }
        let typed = object::typed(flag, new);
        let seen = (&*view, self.ground.identity());
        let value = value::given(flag, &typed, &spot.world.name, seen);
        value.map_err(|(_, what)| Bad::Wrong(self.ground.say(&what)))
    }
}

/// Refuses to remove what others depend on.
fn removable(spot: &Spot<'_>, ready: &Ready<Object>, step: &Step<Object>) -> Result<(), Refused> {
    let Some(number) = spot.number else {
        let text = "nothing is set for the whole world, so there is nothing to remove";
        return Err(step.refuse(ready, "", text));
    };
    let regions = &spot.world.regions;
    let child = regions.children(number).into_iter().next();
    let Some(child) = child.and_then(|child| regions.get(child)) else {
        return Ok(());
    };
    let text = format!(
        "it is the parent of other regions, such as {}: give them another one first",
        child.id
    );
    Err(step.refuse(ready, "", text))
}

/// Why a flag does not get a value.
enum Bad {
    Wrong(String),
    Forbidden(String),
}

/// A flag whose plugin is gone since the page was asked for.
fn gone(flag: &str) -> Refused {
    Refused::not_found(&format!("flag {flag}"))
}

/// The place of a region in the world with this id.
fn area(text: &Data, id: &str) -> Result<Shape, Wrong> {
    let area = soulguard_api::Shape::read(text, Unknown::Refused)?;
    if area.world().is_some_and(|world| world != id) {
        return Err(Wrong::new(format!(
            "the region is in {id}, and stays there"
        )));
    }
    shape(&area, id)
}

fn group(word: &Data) -> Option<Group> {
    Group::find(text(word))
}

/// Who comes and who goes.
fn differing(old: Option<&Data>, new: Option<&Data>) -> WantedPeople {
    let (old, new) = (persons(old), persons(new));
    let without = |some: &People, others: &People| {
        let others: Vec<_> = others.iter().collect();
        some.iter().filter(|one| !others.contains(one)).collect()
    };
    WantedPeople {
        all: None,
        remove: without(&old, &new),
        add: without(&new, &old),
    }
}

/// Why the regions of a world cannot be so.
fn unfit(step: &Step<Object>, plan: &Plan<'_>, failed: Failed) -> Refused {
    let refused = refused(failed, &plan.changes);
    let path = match refused.get::<String>("field").as_deref() {
        Some("add-owners") => "owners".to_owned(),
        Some("add-members") => "members".to_owned(),
        Some(path) if matches!(path, "area" | "parent") || path.contains('.') => path.to_owned(),
        _ => String::new(),
    };
    let ready = plan.from.get(failed.index);
    match ready.and_then(|index| step.wanted().get(*index)) {
        Some(ready) => step.refuse(ready, &path, refused.text),
        None => refused,
    }
}

impl<G: Ground> Objects for Regions<G> {
    type Object = Object;

    fn list(&self, ask: &Ask) -> Found<Object> {
        // The name on the page has that of the world in it, which nobody searches for.
        let mut ask = ask.clone();
        let search = ask.list.search.take().unwrap_or_default();
        let search = Search {
            player: self.ground.player(search.trim()),
            text: search.trim().to_lowercase(),
        };
        let view = self.ground.view();
        let worlds = self.worlds(&view);
        let all = worlds.iter().flat_map(|(id, world)| self.spots(id, world));
        let all = all.filter(|spot| search.finds(spot.region));
        let found = ask.find_by(all.map(|spot| (spot.name(), spot)), Spot::value);
        let objects = found.objects.into_iter();
        let mut answer = Found::new(objects.map(|(name, spot)| (name, read(&spot))).collect());
        (answer.next, answer.total) = (found.next, found.total);
        answer
    }

    fn get(&self, name: &str) -> Option<Object> {
        self.with(&self.ground.view(), name, read)
    }

    fn apply(&self, step: &mut Step<Object>) -> Result<(), No> {
        for _ in 0..TRIES {
            let view = self.ground.view();
            step.compare(|name| self.with(&view, name, read))?;
            let all = self.plan(&view, step)?;
            if step.take().is_empty() || self.ground.exchange(step.who(), &all) {
                return Ok(());
            }
        }
        let text = "others are changing regions all the time: try it again in a moment";
        Err(Refused::new(Reason::Busy, text).into())
    }

    fn saving(&self) -> &Soon {
        self.ground.saving()
    }

    fn may_see(&self, who: &Asker) -> bool {
        // Of whoever is not in the game nobody knows it here; the panel does.
        let player = who
            .person
            .player
            .filter(|_| who.person.kind == Asks::Player);
        let player = player.map(Uuid::to_u128);
        let player = player.filter(|player| self.ground.is_online(*player));
        player.is_none_or(|player| TO_SEE.iter().all(|node| self.ground.holds(player, node)))
    }

    fn unsaved(&self, name: &str) -> Option<String> {
        let world = |spot: &Spot<'_>| Arc::clone(&spot.world.name);
        let (id, _) = name.split_once(' ')?;
        // The region itself can be gone.
        let whole = self::name(id, &RegionId::global());
        let world = self.with(&self.ground.view(), &whole, world)?;
        self.ground.problem(&world)
    }

    fn title(&self, name: &str, _: &Object) -> Option<String> {
        self.with(&self.ground.view(), name, |spot| {
            if spot.region.id.is_global() {
                format!("Everywhere in {}", spot.world.name)
            } else {
                spot.region.id.as_str().to_owned()
            }
        })
    }

    fn help(&self, name: &str, _: &Object) -> Option<String> {
        self.with(&self.ground.view(), name, |spot| {
            if spot.region.id.is_global() {
                "What holds in the whole world where no region says anything else.".to_owned()
            } else {
                format!("In {}", spot.world.name)
            }
        })
    }
}

/// What somebody looks for among the regions.
struct Search {
    text: String,
    /// The player who is called that.
    player: Option<u128>,
}

impl Search {
    /// By its name, or by the name of somebody who belongs to it.
    fn finds(&self, region: &Region) -> bool {
        let has = |text: &str| text.to_ascii_lowercase().contains(&self.text);
        let is_in = |people: &People| {
            self.player.is_some_and(|player| people.has_player(player))
                || people.names().iter().any(|name| has(name))
                || people.groups().iter().any(|group| has(group))
        };
        self.text.is_empty()
            || has(region.id.as_str())
            || is_in(&region.owners)
            || is_in(&region.members)
    }
}
