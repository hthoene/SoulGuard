//! What stands before and behind the lines players write in the chat.
//!
//! They are added around the line, whoever writes it. The colour of the prefix goes on over the
//! server's own line, for which it has to be replaced. That comes before all others, so that the line
//! of a plugin for the chat wins.

use serde_json::{Map, Value as Json, json};
use soulguard_core::flag::{CHAT_PREFIX, CHAT_SUFFIX, Flag, Value};
use soulguard_core::store;
use soulkit::message::Message;
use soulkit_server::sdk::event::{PlayerChat, PlayerTextEvent};
use soulkit_server::sdk::scoreboard::Team;
use soulkit_server::sdk::{Ctx, Player, Result, Text, Uuid, warn};
use soulkit_server::trouble;

use super::{Handlers, Topic};
use crate::messages::Told;
use crate::plugin::SoulGuard;
use crate::worlds::key;

/// Stands for name and message until the codes of the prefix are read, whose colour goes on over
/// them. A sign nobody types.
const LINE: char = '\u{f8ff}';

/// The fields of a component that say how it looks and what it does; what is inside has them, too.
const STYLE: [&str; 11] = [
    "color",
    "shadow_color",
    "bold",
    "italic",
    "underlined",
    "strikethrough",
    "obfuscated",
    "font",
    "insertion",
    "click_event",
    "hover_event",
];

pub(super) fn register(handlers: &mut Handlers<'_>) -> Result<()> {
    handlers.add_at::<PlayerChat>(i32::MIN, Topic::ChatLine, frame)
}

fn frame(plugin: &SoulGuard, ctx: &Ctx<'_>, event: &mut PlayerTextEvent<'_>) {
    let view = plugin.worlds.view();
    if !view.settings.extra_flags.chat_texts_around_lines {
        return;
    }
    let uuid = event.player();
    let player = uuid.to_u128();
    let Ok(at) = ctx.entity(uuid).location() else {
        return;
    };
    let texts = plugin.at_player(&at, player, |at, acting| {
        let here = at.here();
        let text = |flag: Flag| match here.value(flag, acting) {
            Some(Value::Text(text)) => text.to_string(),
            _ => String::new(),
        };
        (text(CHAT_PREFIX), text(CHAT_SUFFIX))
    });
    let Some((prefix, suffix)) = texts else {
        return;
    };
    if prefix.is_empty() && suffix.is_empty() {
        return;
    }
    let Some(world) = view.world(key(at.world)) else {
        return;
    };
    let told = Told {
        texts: plugin.kit.texts(),
        known: &plugin.known,
        ctx,
        player,
        world: &world.name,
    };
    let around = told.fill(&format!("{prefix}{LINE}{suffix}"), None);
    let around = told.texts.text(&Message::markup(around), Some(uuid));
    let Ok(around) = serde_json::from_str(around.as_str()) else {
        return;
    };
    let Some((before, style, after)) = split(&around) else {
        return;
    };
    if !is_plain(&style) {
        let message = json!({ "text": event.text() });
        let mut line = style;
        line.insert("translate".to_owned(), "chat.type.text".into());
        line.insert(
            "with".to_owned(),
            json!([shown_name(uuid, event.name()), message]),
        );
        event.set_line(&Text::json(Json::from(line).to_string()));
    }
    let before = joined(&before).map_or(Ok(()), |before| event.add_before(ctx, &before));
    let after = joined(&after).map_or(Ok(()), |after| event.add_after(ctx, &after));
    if let Err(error) = before.and(after) {
        trouble::note("adding to a chat line", &error);
        warn!("a chat line comes without chat-prefix or chat-suffix: {error}");
    }
}

type Fields = Map<String, Json>;

/// What stands before the sign for the line, how the line looks there, and what stands behind it.
fn split(around: &Json) -> Option<(Vec<Json>, Fields, Vec<Json>)> {
    let mut parts = Vec::new();
    flatten(around, &Map::new(), &mut parts);
    let halves = |part: &Fields| {
        let (before, after) = part.get("text")?.as_str()?.split_once(LINE)?;
        Some((before.to_owned(), after.to_owned()))
    };
    let (at, (before, after)) = parts
        .iter()
        .enumerate()
        .find_map(|(at, part)| Some((at, halves(part)?)))?;
    let mut behind = parts.split_off(at + 1);
    let mut style = parts.pop()?;
    let part = |text: String, style: &Fields| {
        let mut part = style.clone();
        part.insert("text".to_owned(), text.into());
        part
    };
    parts.push(part(before, &style));
    behind.insert(0, part(after, &style));
    style.remove("text");
    let filled = |parts: Vec<Fields>| {
        let parts = parts.into_iter();
        let parts = parts.filter(|part| part.get("text").is_none_or(|text| text != ""));
        parts.map(Json::from).collect()
    };
    Some((filled(parts), style, filled(behind)))
}

/// All parts of a component one after the other, each with the whole of its style.
fn flatten(component: &Json, around: &Fields, parts: &mut Vec<Fields>) {
    match component {
        // What comes after the first one is inside of it.
        Json::Array(all) => {
            let Some((first, others)) = all.split_first() else {
                return;
            };
            flatten(first, around, parts);
            let style = style_of(first, around);
            for other in others {
                flatten(other, &style, parts);
            }
        }
        Json::Object(fields) => {
            let style = style_of(component, around);
            let mut part = fields.clone();
            let inside = part.remove("extra");
            part.extend(style.clone());
            parts.push(part);
            for one in inside.iter().filter_map(Json::as_array).flatten() {
                flatten(one, &style, parts);
            }
        }
        text => {
            let mut part = around.clone();
            part.insert("text".to_owned(), text.clone());
            parts.push(part);
        }
    }
}

fn style_of(component: &Json, around: &Fields) -> Fields {
    let mut style = around.clone();
    let own = |name: &&str| Some(((*name).to_owned(), component.get(name)?.clone()));
    style.extend(STYLE.iter().filter_map(own));
    style
}

/// Whether a line looks the same without it: chat is white.
fn is_plain(style: &Fields) -> bool {
    let mut fields = style.iter();
    fields.all(|(name, value)| {
        *value == false || name == "color" && (value == "white" || value == "reset")
    })
}

fn joined(parts: &[Json]) -> Option<Text> {
    let joined = || Text::json(json!({ "text": "", "extra": parts }).to_string());
    (!parts.is_empty()).then(joined)
}

/// The name as the server's own line shows it: the one another plugin has given the player, or
/// theirs in the format of their team.
fn shown_name(player: Uuid, name: &str) -> Json {
    let given = Player::new(player).display_name().ok();
    let given = given.as_ref().map(component);
    let is_own = |given: &Json| given == name || *given == json!({ "text": name });
    if let Some(given) = given.filter(|given| !is_own(given)) {
        return given;
    }
    let mut shown = json!({
        "text": name,
        "insertion": name,
        "click_event": { "action": "suggest_command", "command": format!("/tell {name} ") },
        "hover_event": {
            "action": "show_entity",
            "id": "minecraft:player",
            "uuid": store::uuid(player.to_u128()),
            "name": name,
        },
    });
    let team = Team::of_holder(name).ok().flatten();
    if let Some(team) = team.and_then(|team| team.options().ok()) {
        let part = |text: &Option<Text>| text.as_ref().map_or_else(|| json!(""), component);
        shown["text"] = "".into();
        shown["extra"] = json!([part(&team.prefix), name, part(&team.suffix)]);
        if let Some(color) = team.color {
            shown["color"] = color.name().into();
        }
    }
    shown
}

fn component(text: &Text) -> Json {
    let read = text.is_json().then(|| serde_json::from_str(text.as_str()));
    read.and_then(Result::ok)
        .unwrap_or_else(|| text.as_str().into())
}

#[test]
fn the_prefix_ends_at_the_line_and_its_colour_goes_on() {
    let around = json!({
        "text": "",
        "extra": [
            { "text": "[Shop] ", "color": "red" },
            { "text": "\u{f8ff} (", "color": "gold", "extra": [{ "text": "open", "bold": true }, "!"] },
            { "text": ")" },
        ],
    });
    let (before, style, after) = split(&around).unwrap_or_default();
    assert_eq!(before, [json!({ "text": "[Shop] ", "color": "red" })]);
    assert_eq!(Json::from(style.clone()), json!({ "color": "gold" }));
    let behind = [
        json!({ "text": " (", "color": "gold" }),
        json!({ "text": "open", "color": "gold", "bold": true }),
        json!({ "text": "!", "color": "gold" }),
        json!({ "text": ")" }),
    ];
    assert_eq!(after, behind);
    let (before, plain, after) =
        split(&json!([{ "text": "a", "color": "white" }, "\u{f8ff}"])).unwrap_or_default();
    assert_eq!((before.len(), after.len()), (1, 0));
    assert!(is_plain(&plain) && !is_plain(&style));
    assert_eq!(split(&json!({ "text": "a" })), None);
}
