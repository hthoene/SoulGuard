//! Host keys and commands that make operators, by section 15 of the specification.

use crate::settings::HostKeys;
use crate::store;

/// Whether somebody may not join with this address. `host` is what their client connected to, with
/// or without a port.
pub fn is_wrong_host(keys: &HostKeys, player: u128, name: &str, host: &str) -> bool {
    if keys.is_empty() {
        return false;
    }
    let uuid = store::uuid(player);
    let is_theirs = |key: &str| {
        let is_uuid = || {
            let digits = |text: &str| text.replace('-', "").to_ascii_lowercase();
            digits(key) == digits(&uuid)
        };
        key.eq_ignore_ascii_case(name) || is_uuid()
    };
    let host = plain(host);
    // Somebody with several entries has to keep to each of them.
    let mut theirs = keys.iter().filter(|(key, _)| is_theirs(key));
    theirs.any(|(_, wanted)| !plain(wanted).eq_ignore_ascii_case(host))
}

/// An address without the port and the dot a full name can end with.
fn plain(host: &str) -> &str {
    let host = host.trim();
    let end = match host.rfind([':', ']']) {
        // An IPv6 address without brackets has no port.
        Some(at) if host[at..].starts_with(':') && !host[..at].contains(':') => at,
        Some(at) if host[..at].ends_with(']') => at,
        _ => host.len(),
    };
    let host = &host[..end];
    host.strip_suffix('.').unwrap_or(host)
}

/// Whether this command makes an operator, also through `/execute` and the like. `typed` is
/// everything after the slash.
pub fn makes_operator(typed: &str) -> bool {
    let mut words = typed.split_whitespace();
    let Some(first) = words.next() else {
        return false;
    };
    let name = first.rsplit(':').next().unwrap_or(first);
    let is = |other: &str| name.trim_start_matches('/').eq_ignore_ascii_case(other);
    if is("op") {
        return true;
    }
    // Whatever such a command runs stands behind a `run`. A `run` that is a value of something else
    // makes no difference, since `op` would have to follow.
    (is("execute") || is("return")) && words.any(|word| word == "run") && {
        let rest = typed.split_whitespace().skip_while(|word| *word != "run");
        let rest: Vec<_> = rest.skip(1).collect();
        makes_operator(&rest.join(" "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_player_joins_only_with_their_address() {
        const KIM: u128 = 0x069a_79f4_44e9_4726_a5be_fca9_0e38_aaf5;
        let keys = |key: &str| HostKeys::from([(key.to_owned(), "Secret.example.com".to_owned())]);
        let refuses = |key: &str, host: &str| is_wrong_host(&keys(key), KIM, "Kim", host);
        for key in [
            "kim",
            "069a79f4-44e9-4726-a5be-fca90e38aaf5",
            "069A79F444E94726A5BEFCA90E38AAF5",
        ] {
            assert!(!refuses(key, "secret.example.com:25565"));
            assert!(!refuses(key, "SECRET.example.com."));
            assert!(refuses(key, "play.example.com:25565"));
            assert!(refuses(key, "secret.example.com.evil.org") && refuses(key, ""));
        }
        assert!(!refuses("Ben", "play.example.com"));
        assert!(!is_wrong_host(&HostKeys::new(), KIM, "Kim", ""));
        for (address, host) in [
            ("[::1]:25565", "[::1]"),
            ("::1", "::1"),
            ("10.0.0.1:25565", "10.0.0.1"),
            ("example.com.:25565", "example.com"),
        ] {
            assert_eq!(plain(address), host);
        }
    }

    #[test]
    fn op_is_found_behind_other_commands() {
        for line in [
            "op Kim",
            "OP Kim",
            "minecraft:op Kim",
            "execute as @a run op @s",
            "minecraft:execute run execute at @s run minecraft:op Kim",
            "execute run return run op Kim",
        ] {
            assert!(makes_operator(line), "{line}");
        }
        for line in [
            "deop Kim",
            "msg Kim op",
            "execute run say op",
            "execute as run",
            "",
            "opp",
        ] {
            assert!(!makes_operator(line), "{line}");
        }
    }
}
