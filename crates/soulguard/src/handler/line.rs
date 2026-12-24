//! What stands before and behind the lines players write in the chat.
//!
//! Soulshale lets a handler replace the whole line, and the last one counts. This one comes before
//! all others, so that the line of a plugin for the chat wins.

use serde_json::{Value as Json, json};
use soulguard_core::flag::{CHAT_PREFIX, CHAT_SUFFIX, Flag, Value};
use soulguard_core::store;
use soulkit::message::Message;
use soulkit_server::sdk::abi::Str;
use soulkit_server::sdk::abi::events::chat_format;
use soulkit_server::sdk::event::{PlayerChat, PlayerTextEvent};
use soulkit_server::sdk::scoreboard::Team;
use soulkit_server::sdk::{Ctx, Player, Result, Text, Uuid};

use super::{Handlers, Topic};
use crate::messages::Told;
use crate::plugin::SoulGuard;
use crate::worlds::key;

/// Stands for name and message until the codes of the prefix are read, whose colour goes on over
/// them. A sign nobody types.
const LINE: char = '\u{f8ff}';

pub(super) fn register(handlers: &mut Handlers<'_>) -> Result<()> {
    handlers.add_at::<PlayerChat>(i32::MIN, Topic::ChatLine, frame)
}

fn frame(plugin: &SoulGuard, ctx: &Ctx<'_>, event: &mut PlayerTextEvent<'_>) {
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
    let view = plugin.worlds.view();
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
    let Ok(mut whole) = serde_json::from_str(around.as_str()) else {
        return;
    };
    let message = json!({ "text": event.text() });
    let name = shown_name(uuid, event.name());
    let line = json!({ "translate": "chat.type.text", "with": [name, message] });
    if put_in(&mut whole, line).is_none() {
        set_line(event, &whole.to_string());
    }
}

/// Puts the line where its sign is; gives it back if the sign is not there.
fn put_in(around: &mut Json, line: Json) -> Option<Json> {
    match around {
        Json::Array(parts) => parts
            .iter_mut()
            .try_fold(line, |line, part| put_in(part, line)),
        Json::Object(fields) => {
            let text = fields.get("text").and_then(Json::as_str);
            let halves = text.and_then(|text| text.split_once(LINE));
            let Some((before, after)) = halves.map(|(a, b)| (a.to_owned(), b.to_owned())) else {
                return match fields.get_mut("extra") {
                    Some(extra) => put_in(extra, line),
                    None => Some(line),
                };
            };
            let mut parts = vec![line, json!({ "text": after })];
            if let Some(Json::Array(others)) = fields.get_mut("extra") {
                parts.append(others);
            }
            fields.insert("text".to_owned(), before.into());
            fields.insert("extra".to_owned(), parts.into());
            None
        }
        _ => Some(line),
    }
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

/// Replaces the whole line. The SDK has a safe call only for the message in it.
#[expect(unsafe_code, reason = "the only way to the format CHAT_LINE")]
fn set_line(event: &mut PlayerTextEvent<'_>, line: &str) {
    // SAFETY: the record is lent to this handler, so `text_out` is null or the server's own record,
    // whose function takes its own state and reads the text only during the call.
    unsafe {
        if let Some(out) = event.raw().text_out.as_ref() {
            (out.set)(out.state, Str::new(line), chat_format::CHAT_LINE);
        }
    }
}

#[test]
fn the_line_stands_where_the_prefix_ends_and_goes_on_in_its_colour() {
    let mut around = json!({
        "text": "",
        "extra": [
            { "text": "[Shop] ", "color": "red" },
            { "text": "\u{f8ff} (", "color": "gold", "extra": [{ "text": "open", "bold": true }] },
            { "text": ")" },
        ],
    });
    assert_eq!(put_in(&mut around, json!("Hi")), None);
    let expected = json!({
        "text": "",
        "extra": [
            { "text": "[Shop] ", "color": "red" },
            {
                "text": "",
                "color": "gold",
                "extra": ["Hi", { "text": " (" }, { "text": "open", "bold": true }],
            },
            { "text": ")" },
        ],
    });
    assert_eq!(around, expected);
    assert_eq!(
        put_in(&mut json!({ "text": "a" }), json!(1)),
        Some(json!(1))
    );
}
