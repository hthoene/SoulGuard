//! `/rg flag`: sets a flag of a region, for whom it holds, or takes it away.

use std::sync::Arc;

use soulguard_core::flag::{
    self, Entries, Flag, Group, Kind, List, Note, OF_TYPES, Place, State, Value,
};
use soulguard_core::kept::{self, Kept};
use soulguard_core::region::{Region, RegionId};
use soulguard_core::set::RegionSet;
use soulguard_core::types::Types;
use soulguard_core::view::World as Around;
use soulkit::arguments;
use soulkit::command::{Failure, Optional, Required, Setting, Switch};
use soulkit::message::Message;
use soulkit::pos::BlockPos;

use super::REGION;
use super::kind::{CLEAR, FlagValue, Known, OneFlag, Whom, World};
use crate::access::{self, On};
use crate::seen::{find_or_global, refused};
use crate::{Call, Command, SoulGuard, look, value};

/// All flags of a region.
pub const NODE: &str = "soulguard.region.flag";
/// The region, if [`FLAGS`] permits the flag.
pub const REGIONS: &str = "soulguard.region.flag.regions";
/// One flag, if [`REGIONS`] permits the region; the names of flag and value stand behind it.
const FLAGS: &str = "soulguard.region.flag.flags";
/// Places outside of the region.
const OUTSIDE: &str = "soulguard.region.locationoverride";

/// Characters of a value in a permission.
const NODE_VALUE: usize = 100;
/// Regions that are named whose chunks are not kept.
const NAMED: usize = 10;

arguments! {
    struct Input for SoulGuard {
        id: RegionId = Required(Known(&[NODE, REGIONS])),
        flag: Flag = Required(OneFlag),
        value: Option<String> = Optional(FlagValue),
        world: Option<Arc<str>> = Setting('w', World),
        group: Option<Group> = Setting('g', Whom),
        empty: bool = Switch('e'),
    }
}

pub const COMMAND: Command = Command::new(&["flag", "f"], NODE, |given, call| {
    let input = Input::read(given)?;
    let world = access::world(call, input.world.as_ref())?;
    let flag = input.flag;
    let is_cleared = |text: &String| flag.is_extra() && text.trim().eq_ignore_ascii_case(CLEAR);
    let (typed, group) = if input.value.as_ref().is_some_and(is_cleared) {
        (None, None)
    } else {
        (input.value.as_deref(), input.group)
    };
    let all = access::region_for(call, world, &input.id, NODE);
    let on = match all {
        Err(_) => access::region_for(call, world, &input.id, REGIONS)?,
        Ok(on) => on,
    };
    let value = wanted(call, &on, flag, typed, input.empty)?;
    let id = on.id();
    if flag == flag::CHUNK_UNLOAD && id.is_global() && value.is_some() {
        return Err(Message::new("region.flag.kept-global").into());
    }
    let present = on.region.flags.get(flag);
    let after = match (&value, group) {
        (Some(value), _) => Some(value),
        (None, Some(_)) => present.as_ref(),
        (None, None) => None,
    };
    if !may_set(call, &on, flag, after) {
        return Err(Message::new("region.flag.no-permission")
            .arg(look::said(flag.name()))
            .arg(look::said(id.as_str()))
            .into());
    }

    if group.is_some() && !on.region.flags.clone().set_group(flag, group) {
        return Err(Message::new("region.flag.no-group")
            .arg(look::said(flag.name()))
            .into());
    }
    let change = |region: &mut Region| match &value {
        None if group.is_none() => region.flags.remove(flag),
        value => {
            // The kind of the value and the group were checked before.
            let _ = value
                .as_ref()
                .is_none_or(|value| region.flags.set(flag, value.clone()));
            let _ = group.is_none() || region.flags.set_group(flag, group);
        }
    };
    let (now, regions) = call.own().change(world.key, |regions| {
        let number = find_or_global(regions, id)?;
        regions
            .change(number, change)
            .map_err(|why| refused(why, id.as_str()))?;
        let now = regions.get(number).map(|region| region.flags.clone());
        Ok((now, regions.clone()))
    })?;
    let now = now.unwrap_or_default();
    let (name, region) = (look::said(flag.name()), look::said(id.as_str()));
    let whom = now.own_group(flag).map(|group| look::said(group.name()));
    let mut lines = vec![match (now.get(flag), whom) {
        (Some(value), None) => Message::new("region.flag.set")
            .arg(name)
            .arg(region)
            .arg(look::said(value::shown(&value, &world.name))),
        (Some(value), Some(whom)) => Message::new("region.flag.set-for")
            .arg(name)
            .arg(region)
            .arg(look::said(value::shown(&value, &world.name)))
            .arg(whom),
        (None, Some(whom)) => Message::new("region.flag.only-group")
            .arg(name)
            .arg(region)
            .arg(whom),
        (None, None) => Message::new("region.flag.removed").arg(name).arg(region),
    }];
    if let Some(value) = now.get(flag) {
        lines.extend(advice(world, id, flag, &value, now.group(flag)));
        if flag == flag::CHUNK_UNLOAD && value == Value::State(State::Deny) {
            lines.extend(keeps(world, &regions, id));
        }
    }
    Ok(lines.into())
})
.within(&REGION)
.asks_itself()
.text("region.flag")
.takes(Input::PARAMS);

/// The value the sender wants; `None` if they gave none.
fn wanted(
    call: &Call<'_>,
    on: &On<'_>,
    flag: Flag,
    typed: Option<&str>,
    empty: bool,
) -> Result<Option<Value>, Failure> {
    let Some(text) = typed.filter(|text| !text.is_empty()) else {
        return match flag.kind() {
            _ if !empty => Ok(None),
            // An empty list of an extra flag counts as none.
            Kind::List(_) if flag.is_extra() => Err(no_empty(flag)),
            Kind::Text => Ok(Some(Value::Text("".into()))),
            Kind::List(_) => Ok(Some(Value::List(List::default()))),
            _ => Err(no_empty(flag)),
        };
    };
    if empty {
        return Err(Message::new("region.flag.empty-or-value").into());
    }
    let value = if flag.kind() == Kind::Place && text.trim().eq_ignore_ascii_case("here") {
        here(call, on.world, flag.is_extra())?
    } else {
        let (world, place) = match elsewhere(flag, text) {
            Some((name, place)) => {
                let world = call.own().view.find(name);
                let unknown = || access::at(call, name, Message::new("common.unknown-world"));
                (world.ok_or_else(unknown)?, place)
            }
            None => (on.world, text),
        };
        let value = value::read(flag, place, &world.name);
        let value = value.and_then(|value| known(call, flag, value));
        value.map_err(|what| access::at(call, text, what))?
    };
    // The extra flags usually lead somewhere else.
    if let Value::Place(place) = &value
        && !flag.is_extra()
        && on.world.settings.regions.location_flags_only_inside_regions
        && !on.region.shape.contains(block(place))
        && !on.may(call.caller(), OUTSIDE)
    {
        return Err(Message::new("region.flag.outside")
            .arg(look::said(on.id().as_str()))
            .into());
    }
    Ok(Some(value))
}

/// The value, unless it is a list with types this server does not have.
fn known(call: &Call<'_>, flag: Flag, value: Value) -> Result<Value, Message> {
    if let (Kind::List(of), Value::List(list)) = (flag.kind(), &value)
        && OF_TYPES.has(flag)
    {
        let types = list.types(|names| call.own().server.find_types(of, names));
        let unknown = types.map_or(&[][..], Types::unknown);
        if !unknown.is_empty() {
            return Err(Message::new("region.flag.unknown-types").arg(unknown.join(", ")));
        }
    }
    Ok(value)
}

/// Said if somebody wants an empty value where there is none.
fn no_empty(flag: Flag) -> Failure {
    let what = Message::new("region.flag.not-empty");
    what.arg(look::said(flag.name())).into()
}

/// The world in front of a place, and the place: only an extra flag can lead to another world.
fn elsewhere(flag: Flag, text: &str) -> Option<(&str, &str)> {
    if flag.kind() != Kind::Place || !flag.is_extra() {
        return None;
    }
    let (world, place) = text.split_once(',')?;
    let world = world.trim();
    // One that is called like a number is only known by the rest being a whole place.
    let is_world = world.parse::<f64>().is_err() || place.split(',').count() == 5;
    is_world.then_some((world, place))
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "a cast to a smaller number stops at its limits"
)]
fn block(place: &Place) -> BlockPos {
    let [x, y, z] = place.at.map(|n| n.floor() as i32);
    BlockPos::new(x, y, z)
}

/// Where the player stands and looks, in this world or, with `anywhere`, in any.
fn here<'a>(call: &Call<'a>, mut world: &'a Around, anywhere: bool) -> Result<Value, Failure> {
    let location = call.own().server.location(call.player()?);
    let location = location.ok_or_else(|| Message::new("common.no-position"))?;
    if anywhere && let Some(own) = call.own().view.world(location.world) {
        world = own;
    }
    if location.world != world.key {
        return Err(Message::new("region.flag.elsewhere")
            .arg(look::said(&*world.name))
            .into());
    }
    let short = |n: f64| (n * 100.0).round() / 100.0;
    #[allow(clippy::cast_possible_truncation, reason = "it was an f32 before")]
    let angle = |n: f32| short(f64::from(n)) as f32;
    Ok(Value::Place(Arc::new(Place {
        world: Arc::clone(&world.name),
        at: location.at.map(short),
        yaw: angle(location.yaw),
        pitch: angle(location.pitch),
    })))
}

/// Whether the sender may give the flag this value there; `None` takes it away. A flag that runs
/// commands needs its own permission besides, or whoever may set flags could do anything with it.
fn may_set(call: &Call<'_>, on: &On<'_>, flag: Flag, value: Option<&Value>) -> bool {
    let caller = call.caller();
    let runs = flag.runs_commands() && value.is_some();
    let may_all = on.may(caller, NODE);
    if may_all && !runs {
        return true;
    }
    if !may_all && !on.may(caller, REGIONS) {
        return false;
    }
    // Nobody writes whole commands into a permission.
    if runs && on.may(caller, &format!("{FLAGS}.{flag}")) {
        return true;
    }
    let value = value.map_or_else(|| "unset".to_owned(), ToString::to_string);
    let value = value.to_lowercase();
    let word = value
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '.' | ','))
        .take(NODE_VALUE)
        .collect::<String>();
    on.may(caller, &format!("{FLAGS}.{flag}.{word}"))
}

/// What is often meant otherwise.
fn advice(world: &Around, id: &RegionId, flag: Flag, value: &Value, group: Group) -> Vec<Message> {
    let mut lines = Vec::new();
    if flag == flag::BUILD {
        lines.push(match value {
            Value::State(State::Allow) if id.is_global() => "region.flag.build-global-allow",
            _ if id.is_global() => "region.flag.build-global-deny",
            _ => "region.flag.build",
        });
    }
    if id.is_global() && group != Group::All {
        lines.push("region.flag.global-group");
    }
    if flag.is_nature() && matches!(group, Group::Members | Group::Owners) {
        lines.push("region.flag.nature-group");
    }
    if world.settings.extra_flags.switched_off.flags().has(flag) {
        lines.push("region.flag.switched-off");
    }
    match flag.note() {
        Some(Note::HighFrequency) if !world.settings.regions.high_frequency_flags => {
            lines.push("region.flag.high-frequency");
        }
        Some(Note::Waits) => lines.push("region.flag.waits"),
        _ => {}
    }
    let mut lines: Vec<Message> = lines.into_iter().map(Message::new).collect();
    if let (Kind::List(Entries::Commands), Value::List(entries)) = (flag.kind(), value) {
        if entries.is_empty() {
            lines.push(Message::new("region.flag.no-commands"));
        }
        // Commands are compared without the namespace, so such an entry never matches.
        let with_namespace = entries.iter().filter_map(|entry| {
            let word = entry.split(' ').next()?;
            Some((entry, entry[word.find(':')? + 1..].to_owned()))
        });
        lines.extend(with_namespace.map(|(entry, without)| {
            Message::new("region.flag.namespace")
                .arg(&**entry)
                .arg(format!("/{without}"))
        }));
    }
    lines.into_iter().map(look::warning).collect()
}

/// How many chunks stay loaded now, and which regions are too much.
fn keeps(world: &Around, regions: &RegionSet, id: &RegionId) -> Vec<Message> {
    let extra = &world.settings.extra_flags;
    if extra.switched_off.flags().has(flag::CHUNK_UNLOAD) {
        return Vec::new();
    }
    let kept = Kept::of(regions, extra.max_kept_chunks);
    let mut lines = Vec::new();
    if !kept.refused.iter().any(|refused| refused.id == *id) {
        let region = regions.find(id).and_then(|number| regions.get(number));
        let own = region.map_or(0, |region| kept::count(&region.shape));
        lines.push(
            Message::new("region.flag.kept")
                .arg(look::said(own))
                .arg(look::said(kept.chunks.len()))
                .arg(look::said(kept::limit(extra.max_kept_chunks))),
        );
    }
    lines.extend(not_kept(&kept, extra.max_kept_chunks).map(look::warning));
    lines
}

/// Names the regions whose chunks are not kept, for the setting `max-kept-chunks`; `None` if all
/// are.
pub fn not_kept(kept: &Kept, most: u32) -> Option<Message> {
    if kept.refused.is_empty() {
        return None;
    }
    let named = kept.refused.iter().take(NAMED);
    let mut names: Vec<_> = named
        .map(|refused| format!("{} ({})", refused.id, refused.chunks))
        .collect();
    if kept.refused.len() > NAMED {
        names.push("…".to_owned());
    }
    let line = Message::new("region.flag.not-kept").arg(kept::limit(most));
    Some(line.arg(names.join(", ")))
}

#[cfg(test)]
mod tests {
    use soulguard_core::flag::{Flag, New};
    use soulguard_core::settings::SwitchedOff;
    use soulkit::testing::complete_line;

    use crate::COMMANDS;
    use crate::testing::{Town, lines};

    fn town() -> Town {
        let town = Town::new();
        town.region("inn", 0, 9);
        town
    }

    #[test]
    fn a_flag_gets_a_value_a_group_and_loses_both() {
        let town = town();
        let set = |line: &str| {
            let answer = lines(&format!("/rg flag inn {line}"), &town.anna());
            (answer.join(" | "), town.show("inn"))
        };
        let shape = "inn 0,0,0 9,9,9";
        assert_eq!(
            set("pvp Deny"),
            ("pvp of inn is now: deny".into(), format!("{shape} pvp=deny"))
        );
        assert_eq!(
            set("pvp -g nonmembers"),
            ("pvp of inn is now: deny, for nonmembers".into(), format!("{shape} pvp=deny/nonmembers"))
        );
        assert_eq!(
            set("pvp"),
            ("pvp of inn is no longer set.".into(), shape.into())
        );
        assert_eq!(
            set("use -g owners"),
            (
                "use of inn will hold for owners as soon as it has a value.".into(),
                format!("{shape} use/owners")
            )
        );
        assert_eq!(set("use allow").1, format!("{shape} use=allow/owners"));
        assert_eq!(set("use -g all").1, format!("{shape} use=allow"));
    }

    #[test]
    fn a_text_is_the_rest_of_the_line_and_can_be_empty() {
        let town = town();
        lines("/rg flag inn greeting -g members Hi -g you,  %name%! -w world", &town.anna());
        assert_eq!(
            town.show("inn"),
            "inn 0,0,0 9,9,9 greeting=Hi -g you,  %name%!/members"
        );
        let answer = lines("/rg flag inn greeting -e", &town.anna());
        assert_eq!(answer, ["greeting of inn is now: empty, for members"]);
        let answer = lines("/rg flag inn pvp -e", &town.anna());
        assert_eq!(answer, ["pvp has no empty value. Without a value the flag is taken away."]);
        let answer = lines("/rg flag inn greeting Hi -e", &town.anna());
        assert_eq!(answer, ["-e sets an empty value, so give no other one."]);
    }

    #[test]
    fn mistakes_are_marked_and_explained() {
        let town = town();
        let answer = lines("/rg flag inn pvq deny", &town.anna());
        assert_eq!(
            answer[..2],
            [
                "There is no flag pvq. Perhaps you mean: pvp",
                "/region flag inn pvq ← here deny"
            ]
        );
        let answer = lines("/rg flag inn pvp maybe", &town.anna());
        assert_eq!(answer[0], "This is no value for pvp, which needs one of: allow, deny.");
        let answer = lines("/rg flag inn spawn 1,2", &town.anna());
        assert_eq!(answer[1], "/region flag inn spawn 1,2 ← here");
        let answer = lines("/rg flag inn nonplayer-protection-domains a -g all", &town.anna());
        assert_eq!(answer, ["nonplayer-protection-domains always holds for everybody, so -g does not go with it."]);
        assert_eq!(town.show("inn"), "inn 0,0,0 9,9,9");
    }

    #[test]
    fn a_place_is_where_the_player_stands() {
        let town = town();
        lines("/rg flag inn spawn here", &town.anna());
        assert_eq!(town.show("inn"), "inn 0,0,0 9,9,9 spawn=10.5,64,-4.5,90,0");
        let nether = lines("/rg flag __global__ spawn here -w world_nether", &town.anna());
        assert_eq!(nether, ["You are not in world_nether."]);
        town.settings(|settings| settings.regions.location_flags_only_inside_regions = true);
        let anna = town.anna().without("soulguard.region.locationoverride");
        let anna = anna.without("soulguard.region.locationoverride.inn");
        let answer = lines("/rg flag inn spawn here", &anna);
        assert_eq!(answer, ["This place is outside of inn."]);
        lines("/rg flag inn spawn 9.9,1,0", &anna);
        assert_eq!(town.show("inn"), "inn 0,0,0 9,9,9 spawn=9.9,1,0,0,0");
    }

    #[test]
    fn single_flags_can_be_permitted() {
        let town = town();
        lines("/rg addowner inn Anna", &town.anna());
        let anna = || {
            town.anna_with(&[
                "soulguard.region.flag.regions.own.inn",
                "soulguard.region.flag.flags.use.deny.inn",
                "soulguard.region.flag.flags.greeting.hiyou",
                "soulguard.region.flag.flags.use.unset",
            ])
        };
        for (line, is_right) in [
            ("use deny", true),
            ("use allow", false),
            ("use -g members", true),
            ("use", true),
            ("greeting Hi, you", true),
            ("greeting", false),
        ] {
            let answer = lines(&format!("/rg flag inn {line}"), &anna());
            let refused = answer[0].starts_with("You may not give");
            assert_eq!(refused, !is_right, "{line}: {answer:?}");
        }
        town.region("mill", 20, 29);
        let answer = lines("/rg flag mill use deny", &anna());
        assert_eq!(answer, ["You may not do this with the region mill."]);
    }

    #[test]
    fn what_is_often_wrong_is_told() {
        let town = town();
        let advice = |line: &str| lines(&format!("/rg flag {line}"), &town.anna()).len() - 1;
        assert_eq!(advice("inn build deny"), 1);
        assert_eq!(advice("__global__ build deny"), 1);
        assert_eq!(advice("__global__ pvp deny -g nonmembers"), 1);
        assert_eq!(advice("inn leaf-decay deny -g members"), 1);
        assert_eq!(advice("inn lava-flow deny"), 1);
        assert_eq!(advice("inn enderdragon-block-damage deny"), 1);
        assert_eq!(advice("inn chest-access deny"), 0);
        assert_eq!(advice("inn blocked-cmds tp,minecraft:msg,home a:b"), 1);
        town.settings(|settings| settings.regions.high_frequency_flags = true);
        assert_eq!(advice("inn lava-flow deny"), 0);
        assert_eq!(advice("inn godmode deny"), 0);
        let off = || SwitchedOff::new(["godmode"]);
        town.settings(|settings| settings.extra_flags.switched_off = off());
        assert_eq!(advice("inn godmode deny"), 1);
    }

    #[test]
    fn clear_takes_an_extra_flag_away() {
        let town = town();
        let set = |line: &str| {
            lines(&format!("/rg flag inn {line}"), &town.anna());
            town.show("inn")
        };
        let shape = "inn 0,0,0 9,9,9";
        assert_eq!(set("godmode deny -g members"), format!("{shape} godmode=deny/members"));
        assert_eq!(set("godmode Clear"), shape);
        // Everywhere else it is a text like others.
        assert_eq!(set("greeting clear"), format!("{shape} greeting=clear"));
    }

    #[test]
    fn extra_flags_can_lead_to_other_worlds() {
        let town = town();
        town.settings(|settings| settings.regions.location_flags_only_inside_regions = true);
        let anna = town.anna().without("soulguard.region.locationoverride");
        let anna = anna.without("soulguard.region.locationoverride.inn");
        let set = |line: &str| lines(&format!("/rg flag inn {line}"), &anna).swap_remove(0);
        assert_eq!(
            set("join-location World_Nether,1,2,3"),
            "join-location of inn is now: world_nether,1,2,3,0,0"
        );
        assert_eq!(set("join-location 100,2,3"), "join-location of inn is now: 100,2,3,0,0");
        assert_eq!(set("join-location moon,1,2,3"), "No loaded world has this name.");
        let wrong = "This is no value for join-location, which needs ";
        assert!(set("join-location world,1,2").starts_with(wrong));
        assert!(set("spawn world,1,2,3").starts_with("This is no value for spawn"));
    }

    #[test]
    fn commands_need_a_permission_of_their_own() {
        let town = town();
        lines("/rg addowner inn Anna", &town.anna());
        let sets = |nodes: &[&str], line: &str| {
            let answer = lines(&format!("/rg flag inn {line}"), &town.anna_with(nodes));
            !answer[0].starts_with("You may not give")
        };
        let all = "soulguard.region.flag.own.inn";
        let one = "soulguard.region.flag.flags.console-command-on-entry";
        let exact = "soulguard.region.flag.flags.command-on-exit./sayhi";
        let on_entry = "console-command-on-entry say Hi";
        assert!(sets(&[all], "pvp deny") && !sets(&[all], on_entry));
        assert!(!sets(&[all], "command-on-exit say Hi") && sets(&[all, exact], "command-on-exit say Hi"));
        assert!(sets(&[all, one], on_entry));
        // Nor may they widen what somebody else has set, but they may take it away.
        assert!(!sets(&[all], "console-command-on-entry -g all"));
        assert!(sets(&[all], "console-command-on-entry"));
        let regions = "soulguard.region.flag.regions.own.inn";
        assert!(sets(&[regions, one], on_entry) && !sets(&[regions], on_entry));
    }

    #[test]
    fn lists_of_commands_and_sounds_say_what_they_need() {
        let town = town();
        let set = |line: &str| lines(&format!("/rg flag inn {line}"), &town.anna()).swap_remove(0);
        assert_eq!(
            set(r#"command-on-entry "say a, b", Spawn"#),
            r#"command-on-entry of inn is now: "/say a, b",/Spawn"#
        );
        for (line, needs) in [
            ("command-on-entry \"say a", "commands with commas between them"),
            ("console-command-repeat 61 say a", "<seconds> <command>"),
            ("play-sounds BLOCK_BELL_USE 20", "<sound> <ticks>"),
        ] {
            let answer = set(line);
            assert!(answer.contains(needs), "{line}: {answer}");
        }
        let answer = set("play-sounds -e");
        assert_eq!(answer, "play-sounds has no empty value. Without a value the flag is taken away.");
    }

    #[test]
    fn kept_chunks_are_counted_and_limited() {
        let town = town();
        town.region("mill", 0, 47);
        let set = |line: &str| lines(&format!("/rg flag {line}"), &town.anna());
        let kept = |own, all, most| {
            format!(
                "Chunks of this region that stay loaded: {own}. In this world: {all} of at most {most}."
            )
        };
        assert_eq!(set("inn chunk-unload deny")[1..], [kept(1, 1, 1024)]);
        assert_eq!(set("mill chunk-unload deny")[1..], [kept(9, 9, 1024)]);
        assert_eq!(set("mill chunk-unload allow").len(), 1);
        town.settings(|settings| settings.extra_flags.max_kept_chunks = 8);
        let refused = "Not kept loaded, because this world may keep 8 chunks: mill (9). The \
                       setting extra-flags.max-kept-chunks allows more.";
        assert_eq!(set("mill chunk-unload deny")[1..], [refused]);
        // It would be the same for everybody, and for the whole world far too much.
        let answer = set("inn chunk-unload -g members");
        assert_eq!(answer, ["chunk-unload always holds for everybody, so -g does not go with it."]);
        let answer = set("__global__ chunk-unload deny");
        assert!(answer[0].starts_with("chunk-unload does nothing on __global__"), "{answer:?}");
        assert_eq!(set("inn chunk-unload clear"), ["chunk-unload of inn is no longer set."]);
        let off = || SwitchedOff::new(["chunk-unload"]);
        town.settings(|settings| settings.extra_flags.switched_off = off());
        assert_eq!(set("inn chunk-unload deny").len(), 2);
    }

    #[test]
    fn flags_of_other_plugins_are_like_ours() {
        let add = |name, kind, default| {
            let new = New {
                name,
                kind,
                default,
                group: None,
                help: "Whether work is paid.",
                plugin: "my-jobs",
            };
            Flag::add(&new).unwrap()
        };
        let town = town();
        let anna = town.anna();
        let set = |line: &str| lines(&format!("/rg flag {line}"), &town.anna());
        assert!(set("inn job-pay deny")[0].contains("job-pay"));
        assert_eq!(town.show("inn"), "inn 0,0,0 9,9,9");
        add("job-pay", "state", Some("allow"));
        add("job-names", "list", None);
        assert_eq!(set("inn job-pay deny -g members"), [
            "job-pay of inn is now: deny, for members"
        ]);
        set("inn JOB-NAMES miner, smith");
        assert_eq!(
            town.show("inn"),
            "inn 0,0,0 9,9,9 job-pay=deny/members job-names=miner,smith"
        );
        assert!(set("inn job-pay maybe")[0].contains("allow, deny"));
        let info = lines("/rg info inn", &town.anna());
        assert!(info.iter().any(|line| line.contains("job-pay: deny, for members")));
        let offered = |line| complete_line(COMMANDS, line, &anna);
        assert_eq!(offered("/rg flag inn job-p"), ["/rg flag inn job-pay"]);
        assert_eq!(offered("/rg flag inn job-pay d"), ["/rg flag inn job-pay deny"]);
        set("inn job-pay");
        set("inn job-names");
        assert_eq!(town.show("inn"), "inn 0,0,0 9,9,9");
    }

    #[test]
    fn values_that_fit_the_flag_are_offered() {
        let town = town();
        let anna = town.anna();
        let offered = |line| complete_line(COMMANDS, line, &anna);
        assert_eq!(offered("/rg flag i"), ["/rg flag inn"]);
        assert_eq!(offered("/rg flag inn item-p"), ["/rg flag inn item-pickup"]);
        assert_eq!(offered("/rg flag inn pvp d"), ["/rg flag inn pvp deny"]);
        assert_eq!(offered("/rg flag inn godmode c"), ["/rg flag inn godmode clear"]);
        assert_eq!(offered("/rg flag inn game-mode a"), ["/rg flag inn game-mode adventure"]);
        assert_eq!(offered("/rg flag inn pvp -g o"), ["/rg flag inn pvp -g owners"]);
    }
}
