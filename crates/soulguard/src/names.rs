//! Names and UUIDs of players who need not be online.
//!
//! Who is online is known without this. For the others the server keeps those it has seen;
//! everybody else is known only to Mojang, whose service has to be waited for.

use soulguard_commands::seen::NoPlayer;
use soulkit_server::sdk::{ErrorCode, OfflinePlayer, Player, Uuid};

/// Of a profile: only what the server knows already.
const CACHED: u32 = 2;

/// The UUID behind a name the server has seen. Does not wait.
pub fn seen(name: &str) -> Option<u128> {
    let (player, _) = OfflinePlayer::find(name).ok()?;
    Some(player.uuid.to_u128())
}

/// The UUID behind a name. Waits, if the server has never seen the player.
pub fn find(name: &str) -> Result<u128, NoPlayer> {
    if let Some(player) = seen(name) {
        return Ok(player);
    }
    match OfflinePlayer::lookup(name, 0) {
        Ok(profile) => id_of(&profile).ok_or(NoPlayer::Unknown),
        Err(error) => Err(match error.code() {
            ErrorCode::NotFound | ErrorCode::InvalidArgument => NoPlayer::Unknown,
            _ => NoPlayer::NoAnswer,
        }),
    }
}

/// The name of a player the server knows. Does not wait.
pub fn known(player: u128) -> Option<String> {
    let uuid = Uuid::from_u128(player);
    let online = Player::new(uuid).name().ok();
    online.or_else(|| name_of(&OfflinePlayer::of(uuid).profile(CACHED).ok()?))
}

/// The name of any player. Waits, if the server has never seen them.
pub fn look_up(player: u128) -> Option<String> {
    let uuid = Uuid::from_u128(player);
    known(player).or_else(|| name_of(&OfflinePlayer::of(uuid).profile(0).ok()?))
}

/// The name in a profile, which is a JSON object.
fn name_of(profile: &str) -> Option<String> {
    let profile: serde_json::Value = serde_json::from_str(profile).ok()?;
    let name = profile.get("name")?.as_str()?;
    (!name.is_empty()).then(|| name.to_owned())
}

/// The UUID in a profile.
fn id_of(profile: &str) -> Option<u128> {
    let profile: serde_json::Value = serde_json::from_str(profile).ok()?;
    let id = profile.get("id")?.as_str()?.replace('-', "");
    u128::from_str_radix(&id, 16).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_profile_names_player_and_id() {
        let profile =
            r#"{"id":"00000000-0000-0000-0000-00000000000a","name":"Kim","properties":[]}"#;
        assert_eq!(
            (name_of(profile), id_of(profile)),
            (Some("Kim".into()), Some(10))
        );
        assert_eq!(
            name_of(r#"{"id":"00000000-0000-0000-0000-00000000000a","name":""}"#),
            None
        );
        assert_eq!((name_of("{"), id_of("{}")), (None, None));
    }
}
