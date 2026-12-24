//! Texts that admins write into flags, such as greetings and refusals.

/// What a text says once its codes are unified and its placeholders filled in: colours as `&c`, also
/// where the file has `§c`, lines as line breaks. `value` gives what stands for `%name%` by the name between the signs;
/// what it does not know stays as it is, for the placeholders of other plugins.
pub fn fill(text: &str, value: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    let mut rest = text;
    while let Some((at, sign)) = rest.match_indices(['`', '\\', '%', '§']).next() {
        out.push_str(&rest[..at]);
        let after = &rest[at + sign.len()..];
        let next = after.chars().next();
        rest = if sign == "`"
            && let Some(code) = next.and_then(code)
        {
            out.push('&');
            out.push(code);
            &after[1..]
        } else if sign == "§" && next.is_some_and(|code| code.is_ascii_alphanumeric()) {
            out.push('&');
            after
        } else if sign == "\\" && next == Some('n') {
            out.push('\n');
            &after[1..]
        } else if sign == "%"
            && let Some((name, tail)) = after.split_once('%')
            && let Some(value) = value(name)
        {
            out.push_str(&value);
            tail
        } else {
            out.push_str(sign);
            after
        };
    }
    out.push_str(rest);
    out
}

/// The letter after `&` for the one after a backtick: capitals are the darker colour.
const fn code(letter: char) -> Option<char> {
    Some(match letter {
        'r' => 'c',
        'R' => '4',
        'y' => 'e',
        'Y' => '6',
        'g' => 'a',
        'G' => '2',
        'c' => 'b',
        'C' => '3',
        'b' => '9',
        'B' => '1',
        'p' => 'd',
        'P' => '5',
        '0' => '0',
        '1' => '8',
        '2' => '7',
        'w' => 'f',
        'k' | 'l' | 'm' | 'n' | 'o' => letter,
        'x' => 'r',
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_lines_and_placeholders_are_read_and_the_rest_stays() {
        let value = |name: &str| (name == "name").then(|| "Anna".to_owned());
        let said = |text| fill(text, value);
        assert_eq!(said("`rNo, `x%name%!\\n&7Go"), "&cNo, &rAnna!\n&7Go");
        assert_eq!(said("%other_x% %name%"), "%other_x% Anna");
        assert_eq!(said("100% `q \\x é` \\"), "100% `q \\x é` \\");
        assert_eq!(said("50% of %name%"), "50% of Anna");
        assert_eq!(
            said("§x§f§f§0§0§0§0§lVIP§r § 5"),
            "&x&f&f&0&0&0&0&lVIP&r § 5"
        );
    }
}
