//! What AI agents ask about regions, as functions by the agreement of `SoulKit` (`docs/tools.md`
//! there): whose a place is and which flag counts, whether somebody may do something, and what flags
//! mean. Reading and changing regions comes to them by the page of regions.

mod records;
#[cfg(test)]
mod tests;

use soulguard_commands::seen::NoPlayer;
use soulguard_commands::{reason, value};
use soulguard_core::decide::{Acting, Here, Identity, Protection, Step, Why};
use soulguard_core::flag::{self, Flag, Kind, Standing, State, Value};
use soulguard_core::region::{People, Person};
use soulguard_core::set::RegionNo;
use soulguard_core::view::World;
use soulkit::message::Message;
use soulkit::pos::BlockPos;
use soulkit::uuid;
use soulkit_api::tools::{Bound, Caller, Instead, Tool, Tools};
use soulkit_api::{Fault, Reason, Refused, Wrong};
use soulkit_protect::{Action, Case, Subject, What};
use soulkit_protect_server::Refusal;
use soulkit_server::api::Gate;
use soulkit_server::sdk::prelude::*;
use soulkit_server::sdk::{self, Concurrent, Uuid};
use soulkit_server::worlds;

use super::Seen;
use super::ask::find;
use crate::names;
use crate::plugin::SoulGuard;
use records::{Asked, Deed, Holds, May, Meaning, Meanings, Place, Region, Sought, Where};

const GUIDE: &str = include_str!("guide.md");
/// The permission to see what a region is like.
const INFO: &str = "soulguard.region.info";
/// They only read, so nothing outside of an area changes.
const HEEDS: [Bound; 3] = [Bound::Player, Bound::Area, Bound::Blocks];

/// Says a message in the words of the console.
type Say<'a> = &'a dyn Fn(&Message) -> String;

/// Offers the functions.
pub fn register(load: &mut Load<SoulGuard, Concurrent>, gate: &Gate) -> Result<()> {
    Tools::new(load, "soulguard")
        .guide(GUIDE.trim_end())
        .watched(gate.clone())
        // Names of players may have to be looked up.
        .in_background()
        .add_by(
            Tool::read(
                "place",
                "Whose is this place? Names all regions at a block with their owners, members and \
                 priority, and the flags that hold there: which region's value counts in the end, and why.",
            )
            .title("Regions at a place")
            .heeds(HEEDS)
            .foreign(),
            |plugin, _, caller, input| place(plugin, caller, &input),
        )
        .add_by(
            Tool::read(
                "may",
                "May this player do this here? Answers yes or no as the server would decide, and names \
                 the region and flag that decide it. Use it to find out why something does not work for \
                 somebody.",
            )
            .title("Whether a player may do something")
            .heeds(HEEDS)
            .foreign(),
            |plugin, _, caller, input| may(plugin, caller, &input),
        )
        .add_by(
            Tool::read(
                "flags",
                "Explains the flags of regions: what each is about, which values it takes and what holds \
                 without it. Look here before you set a flag.",
            )
            .title("Flags of regions")
            .heeds(HEEDS)
            .foreign(),
            |plugin, _, _, input: Sought| {
                let say = |message: &Message| plugin.kit.texts().plain(message);
                Ok(meanings(input.search.as_deref(), &say))
            },
        )
        .register()?;
    Ok(())
}

/// Regions name people, which a plugin in the sandbox is told only if the operator lets it. It cannot
/// name an agent: `SoulKit` leaves that away.
fn is_for_agent(caller: &Caller<'_>) -> Result<(), Refused> {
    caller.agent.as_ref().map(drop).ok_or_else(|| {
        let text = "only for agents, whose name stands in `_by.agent`; plugins call `region.get`";
        Refused::new(Reason::NotAllowed, text)
    })
}

/// The world with this name or id.
fn seen(plugin: &SoulGuard, named: &str) -> Result<Seen, Refused> {
    let id = worlds::find(named).and_then(worlds::name);
    Seen::of(
        &plugin.worlds,
        &id.map_or_else(|| named.to_owned(), |name| name.id),
    )
}

/// A player by name or UUID. Waits, if the server has never seen the name.
fn player(named: &str) -> Result<u128, Refused> {
    if let Some(id) = uuid::read(named) {
        return Ok(id);
    }
    names::find(named).map_err(|why| match why {
        NoPlayer::Unknown => Refused::not_found(&format!("player {named}")),
        NoPlayer::NoAnswer => {
            let text = "nobody knows this name here, and the service of Mojang does not answer";
            Refused::new(Reason::Busy, text)
        }
    })
}

/// Whom a call is about: whoever is named, or the player the agent asks for, who may ask only about
/// themself.
fn whom(caller: &Caller<'_>, named: Option<&str>) -> Result<Option<u128>, Refused> {
    let named = named.map(player).transpose()?;
    let Some(own) = caller.player.map(Uuid::to_u128) else {
        return Ok(named);
    };
    if named.is_some_and(|named| named != own) {
        let text = "for a player only what is about them can be asked";
        return Err(Refused::new(Reason::NotAllowed, text));
    }
    Ok(Some(own))
}

const fn block(at: sdk::BlockPos) -> BlockPos {
    BlockPos::new(at.x, at.y, at.z)
}

fn is_online(plugin: &SoulGuard, player: u128) -> bool {
    plugin.known.kept().players.get(player).is_some()
}

/// Whether somebody with these permissions sees what a region is like, as with `/rg info`.
fn sees(
    world: &World,
    number: RegionNo,
    (player, identity): (u128, &dyn Identity),
    may: &dyn Fn(&str) -> bool,
) -> bool {
    let Some(region) = world.regions.get(number) else {
        return false;
    };
    let id = region.id.as_str().to_ascii_lowercase();
    let standing = Acting::player(player, identity).standing(&world.regions, number);
    may(INFO)
        || may(&format!("{INFO}.{id}"))
        || standing == Standing::Owner && may(&format!("{INFO}.own.{id}"))
        || standing >= Standing::Member && may(&format!("{INFO}.member.{id}"))
}

fn place(plugin: &SoulGuard, caller: &Caller<'_>, input: &Where) -> Result<Place, Instead> {
    is_for_agent(caller)?;
    let seen = seen(plugin, &input.world.0)?;
    let world = seen.world()?;
    let whom = whom(caller, input.player.as_deref())?;
    let may = |node: &str| {
        caller
            .player
            .is_none_or(|player| plugin.bypass.may(player.to_u128(), node))
    };
    let is_shown = |number| sees(world, number, (whom.unwrap_or(0), &plugin.known), &may);
    let around = Around {
        world,
        identity: &plugin.known,
        name: &|player| names::known(player),
        is_shown: &is_shown,
    };
    Ok(around.place(block(input.at), whom, &input.flags)?)
}

/// What an answer about a place needs.
struct Around<'a> {
    world: &'a World,
    identity: &'a dyn Identity,
    name: &'a dyn Fn(u128) -> Option<String>,
    /// Whether whoever asks may see a region.
    is_shown: &'a dyn Fn(RegionNo) -> bool,
}

impl Around<'_> {
    fn id(&self, number: RegionNo) -> String {
        let region = self.world.regions.get(number);
        region.map_or_else(String::new, |region| region.id.as_str().to_owned())
    }

    fn people(&self, people: &People) -> Vec<String> {
        let one = |person: Person| match person {
            Person::Player(id) => (self.name)(id).unwrap_or_else(|| uuid::write(id)),
            Person::Name(name) => name.to_string(),
            Person::Group(group) => format!("g:{group}"),
        };
        people.iter().map(one).collect()
    }

    fn place(&self, at: BlockPos, whom: Option<u128>, flags: &[String]) -> Result<Place, Fault> {
        let set = &self.world.regions;
        let acting = whom.map_or_else(Acting::nature, |id| Acting::player(id, self.identity));
        let here = Here::new(self.world, at);
        let (shown, hidden): (Vec<_>, Vec<_>) = here.regions().partition(|at| (self.is_shown)(*at));
        let regions = shown.iter().filter_map(|&number| {
            let region = set.get(number)?;
            let parent = set.parent(number).filter(|parent| (self.is_shown)(*parent));
            Some(Region {
                name: region.id.as_str().to_owned(),
                priority: region.priority,
                parent: parent.map(|parent| self.id(parent)),
                owners: self.people(&region.owners),
                members: self.people(&region.members),
            })
        });
        let regions = regions.collect();
        let flags = if flags.is_empty() {
            let all = Flag::all().filter_map(|flag| self.holds((&here, &shown), flag, &acting));
            all.collect()
        } else {
            let one = |name: &String| {
                let flag = find(name)?;
                let holds = self.holds((&here, &shown), flag, &acting);
                Ok(holds.unwrap_or_else(|| unset(flag)))
            };
            flags.iter().map(one).collect::<Result<_, Refused>>()?
        };
        let text = (!hidden.is_empty()).then(|| {
            let count = hidden.len();
            format!("{count} more regions are here that the player may not look at.")
        });
        Ok(Place {
            world: self.world.name.to_string(),
            regions,
            flags,
            text,
        })
    }

    /// What a flag comes to that somebody has set.
    fn holds(
        &self,
        (here, shown): (&Here<'_>, &[RegionNo]),
        flag: Flag,
        acting: &Acting<'_>,
    ) -> Option<Holds> {
        let set = &self.world.regions;
        let state = here.state_source(flag, acting);
        let (value, [asked, from]) = if let Some((state, at)) = state {
            (Value::State(state), at)
        } else {
            let (from, value) = here.source(flag, acting)?;
            let mut lines = here.regions();
            let asked = lines.find(|&number| set.line(number).any(|(one, _)| one == from));
            (value.clone(), [asked.unwrap_or(from), from])
        };
        if ![asked, from].into_iter().all(|at| (self.is_shown)(at)) {
            let mut holds = unset(flag);
            holds.value = Some(value::text(&value, &self.world.name));
            "a region has it that the player may not look at".clone_into(&mut holds.why);
            return Some(holds);
        }
        let priority = set.get(asked).map_or(0, |region| region.priority);
        let is_global = Some(from) == set.global();
        let why = if is_global {
            "set for the whole world, and no region here says anything else".to_owned()
        } else if asked == from {
            format!("the highest priority here that has it is {priority}")
        } else {
            format!(
                "{} has it from its parent; the highest priority here that has it is {priority}",
                self.id(asked)
            )
        };
        let global = set.global().filter(|_| !is_global);
        let others = shown.iter().copied().chain(global);
        let others = others.filter(|&other| other != from && other != asked);
        let has = |other: &RegionNo| set.get(*other).is_some_and(|region| region.flags.has(flag));
        Some(Holds {
            flag: flag.name().to_owned(),
            value: Some(value::text(&value, &self.world.name)),
            region: Some(self.id(from)),
            why,
            not_counting: others.filter(has).map(|other| self.id(other)).collect(),
        })
    }
}

/// A flag nobody has set.
fn unset(flag: Flag) -> Holds {
    let default = match flag.default() {
        flag::Default::State(state) => Some(state.name().to_owned()),
        flag::Default::Switch(on) => Some(on.to_string()),
        flag::Default::Whole(number) => Some(number.to_string()),
        flag::Default::Decimal(number) => Some(number.to_string()),
        flag::Default::Text(text) => Some((*text).to_owned()),
        flag::Default::Build | flag::Default::OurText | flag::Default::Nothing => None,
    };
    let why = match flag.default() {
        flag::Default::Build => "no region sets it, so whoever may build here may do it",
        _ if default.is_some() => "no region sets it, this is its default",
        _ => "no region sets it",
    };
    Holds {
        flag: flag.name().to_owned(),
        value: default,
        region: None,
        why: why.to_owned(),
        not_counting: Vec::new(),
    }
}

fn may(plugin: &SoulGuard, caller: &Caller<'_>, input: &Asked) -> Result<May, Instead> {
    is_for_agent(caller)?;
    let named = seen(plugin, &input.world.0)?;
    let world = named.world()?;
    let whom = whom(caller, input.player.as_deref())?;
    let player = whom.ok_or_else(|| Wrong::new("it is missing").within("player"))?;
    let (at, handle) = (block(input.at), world_handle(&named)?);
    let is_online = is_online(plugin, player);
    let judged = judge(world, &plugin.known, (player, &input.deed), at)?;
    let passes = is_online
        && judged.answer.is_err_and(|why| match &judged.case {
            None => !plugin.bypass.is_held_up(player, world),
            Some(case) => {
                let refusal = Refusal {
                    world: handle,
                    case,
                    places: &[at],
                    why,
                };
                plugin.bypass.overrules(player, &refusal)
            }
        });
    let needs = judged.case.as_ref().filter(|_| is_online);
    let needs = needs.and_then(|case| plugin.permits.lacks(handle, case));
    let say = |message: &Message| plugin.kit.texts().plain(message);
    let mut may = judged.tell(world, (passes, needs), &say);
    let may_look = |number| {
        let has = |node: &str| plugin.bypass.may(player, node);
        caller.player.is_none() || sees(world, number, (player, &plugin.known), &has)
    };
    if !judged.regions().all(may_look) {
        may.region = None;
        may.before = Vec::new();
        "a region decides it that the player may not look at".clone_into(&mut may.why);
    }
    if !is_online {
        may.text = Some(
            "The player is not in the game, so permissions to pass regions are not counted."
                .to_owned(),
        );
    }
    Ok(may)
}

fn world_handle(seen: &Seen) -> Result<sdk::WorldHandle, Refused> {
    let world = worlds::find(&seen.id).ok_or_else(|| super::not_loaded(&seen.id))?;
    Ok(world.0)
}

/// What the regions say to a deed.
struct Judged {
    /// The question the handlers would ask; `None` for a step.
    case: Option<Case>,
    steps: Vec<Step>,
    answer: Result<(), Why>,
}

fn judge(
    world: &World,
    identity: &dyn Identity,
    (player, deed): (u128, &Deed),
    at: BlockPos,
) -> Result<Judged, Wrong> {
    let action = match deed {
        Deed::Break => Action::Break,
        Deed::Place => Action::Place,
        Deed::Use => Action::Operate,
        Deed::Open => Action::OpenContainer,
        Deed::Sleep => Action::Sleep,
        Deed::Light => Action::Light,
        Deed::Ride => Action::Mount,
        Deed::HurtPlayer => Action::HurtPlayer,
        Deed::HurtAnimal => Action::HurtAnimal,
        Deed::Enter => {
            let acting = Acting::player(player, identity);
            let here = Here::new(world, at);
            let step = here.state_source(flag::ENTRY, &acting);
            let step = step.map_or(Step::Unset(flag::ENTRY), |(state, [region, from])| {
                Step::Flag {
                    flag: flag::ENTRY,
                    state,
                    region,
                    from,
                }
            });
            return Ok(Judged {
                case: None,
                steps: vec![step],
                answer: here.permits(flag::ENTRY, &acting),
            });
        }
        Deed::Other(_) => return Err(Wrong::new("nobody knows this deed").within("deed")),
    };
    let mut case = Case::new(action, What::Nothing);
    case.subject = Subject::Player(player);
    let (steps, answer) = Protection::new(world, identity).explain(&case, at);
    Ok(Judged {
        case: Some(case),
        steps,
        answer,
    })
}

impl Judged {
    /// The regions the answer names.
    fn regions(&self) -> impl Iterator<Item = RegionNo> {
        self.steps
            .iter()
            .flat_map(|step| match *step {
                Step::Flag { region, from, .. } => [Some(region), Some(from)],
                Step::Passthrough(at) | Step::Member(at) | Step::NotMember(at) => [Some(at), None],
                Step::Setting | Step::Unset(_) | Step::Unprotected => [None, None],
            })
            .flatten()
    }

    fn tell(&self, world: &World, (passes, needs): (bool, Option<String>), say: Say<'_>) -> May {
        let told = self.steps.iter();
        let told = told.filter_map(|step| Some((step, say(&reason(world, *step)?))));
        let mut told: Vec<_> = told.collect();
        let last = told.pop();
        let id = |number| {
            let region = world.regions.get(number);
            region.map(|region| region.id.as_str().to_owned())
        };
        let (region, flag) = match last.as_ref().map(|(step, _)| **step) {
            Some(Step::Flag {
                flag, state, from, ..
            }) => (id(from), Some((flag, state))),
            Some(Step::Passthrough(at) | Step::Member(at) | Step::NotMember(at)) => (id(at), None),
            _ => (None, None),
        };
        let mut why = match last {
            Some((_, why)) => why,
            None => "No region says anything about it, and by default it is allowed.".to_owned(),
        };
        if passes {
            why.push_str(" The player may all the same: regions do not hold them up here.");
        }
        if let Some(node) = &needs {
            why.push_str(" They lack the permission ");
            why.push_str(node);
            why.push('.');
        }
        let state = |(_, state): (Flag, State)| state.name().to_owned();
        May {
            allowed: (self.answer.is_ok() || passes) && needs.is_none(),
            why,
            region,
            flag: flag.map(|(flag, _)| flag.name().to_owned()),
            value: flag.map(state),
            passes,
            needs,
            before: told.into_iter().map(|(_, why)| why).collect(),
            text: None,
        }
    }
}

/// The flags whose name or meaning has a word.
fn meanings(search: Option<&str>, say: Say<'_>) -> Meanings {
    let search = search.map(str::trim).filter(|search| !search.is_empty());
    let word = search.map(str::to_lowercase).unwrap_or_default();
    let is_meant =
        |flag: &Flag| flag.name().contains(&word) || flag.help().to_lowercase().contains(&word);
    let flags = Flag::all().filter(is_meant).map(|flag| {
        let kind: Kind = flag.kind();
        Meaning {
            name: flag.name().to_owned(),
            about: flag.help().to_owned(),
            values: search.map(|_| say(&value::expected(flag, kind))),
            default: search.map(|_| say(&value::default(flag))),
            plugin: flag.plugin().map(str::to_owned),
        }
    });
    Meanings {
        flags: flags.collect(),
    }
}
