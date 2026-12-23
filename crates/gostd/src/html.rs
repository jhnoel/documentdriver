//! Port of the parts of Go's `html` the program uses: the HTML5 named
//! character references and `UnescapeString`.
use std::borrow::Cow;

#[rustfmt::skip] // a table, one entry a line
mod entities;
use entities::ENTITIES;

/// The longest name of a reference that may lack its semicolon.
const LONGEST_WITHOUT_SEMICOLON: usize = 6;

/// The text the reference `name` (without `&` and `;`) stands for, and
/// whether it is also recognised without its semicolon (`&amp`), or `None`
/// when Go's table has no `&name;`.
pub fn entity(name: &str) -> Option<(&'static str, bool)> {
    let i = ENTITIES.binary_search_by(|e| e.0.cmp(name)).ok()?;
    let (_, text, legacy) = ENTITIES[i];
    Some((text, legacy))
}

/// Go's `html.UnescapeString`: `s` with its character references decoded.
pub fn unescape_string(s: &str) -> Cow<'_, str> {
    if !s.contains('&') {
        return Cow::Borrowed(s);
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = unescape_entity(&rest[i..], &mut out);
    }
    out.push_str(rest);
    Cow::Owned(out)
}

/// Decodes the reference `s` starts with (at its `&`) into `out`, copying
/// what is none, and returns what follows it.
fn unescape_entity<'a>(s: &'a str, out: &mut String) -> &'a str {
    if s.as_bytes().get(1) == Some(&b'#') {
        return unescape_number(s, out);
    }
    let b = s.as_bytes();
    let end = 1 + b[1..]
        .iter()
        .take_while(|c| c.is_ascii_alphanumeric())
        .count();
    let name = &s[1..end];
    let semicolon = b.get(end) == Some(&b';');
    match entity(name) {
        Some((text, _)) if semicolon => {
            out.push_str(text);
            return &s[end + 1..];
        }
        Some((text, true)) if !name.is_empty() => {
            out.push_str(text);
            return &s[end..];
        }
        _ => {}
    }
    // The longest reference without a semicolon the name starts with.
    let longest = (name.len() + usize::from(semicolon))
        .saturating_sub(1)
        .min(LONGEST_WITHOUT_SEMICOLON);
    for j in (2..=longest).rev() {
        if let Some((text, true)) = entity(&name[..j]) {
            out.push_str(text);
            return &s[1 + j..];
        }
    }
    let end = end + usize::from(semicolon);
    out.push_str(&s[..end]);
    &s[end..]
}

/// `unescape_entity` of a numeric reference (`s` starts with `&#`).
fn unescape_number<'a>(s: &'a str, out: &mut String) -> &'a str {
    let b = s.as_bytes();
    if b.len() <= 3 {
        out.push('&');
        return &s[1..];
    }
    let (base, mut i) = if matches!(b[2], b'x' | b'X') {
        (16, 3)
    } else {
        (10, 2)
    };
    let mut x = 0i32; // wraps, as Go's rune does
    while let Some(d) = b.get(i).and_then(|&c| (c as char).to_digit(base)) {
        x = x.wrapping_mul(base as i32).wrapping_add(d as i32);
        i += 1;
    }
    if b.get(i) == Some(&b';') {
        i += 1;
    }
    if i <= 3 {
        out.push('&');
        return &s[1..];
    }
    out.push(match x {
        0 => '\u{fffd}',
        0x80..=0x9f => WINDOWS_1252[(x - 0x80) as usize],
        _ => u32::try_from(x)
            .ok()
            .and_then(char::from_u32)
            .unwrap_or('\u{fffd}'),
    });
    &s[i..]
}

/// What the numeric references 0x80 to 0x9F stand for.
const WINDOWS_1252: [char; 32] = [
    '\u{20ac}', '\u{81}', '\u{201a}', '\u{192}', '\u{201e}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{2c6}', '\u{2030}', '\u{160}', '\u{2039}', '\u{152}', '\u{8d}', '\u{17d}', '\u{8f}',
    '\u{90}', '\u{2018}', '\u{2019}', '\u{201c}', '\u{201d}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{2dc}', '\u{2122}', '\u{161}', '\u{203a}', '\u{153}', '\u{9d}', '\u{17e}', '\u{178}',
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::cmp::Ordering;

    #[test]
    fn table_is_sorted() {
        assert_eq!(ENTITIES.len(), 2123);
        assert_eq!(ENTITIES.iter().filter(|e| e.2).count(), 106);
        assert!(
            ENTITIES
                .windows(2)
                .all(|w| w[0].0.cmp(w[1].0) == Ordering::Less)
        );
        assert!(
            ENTITIES
                .iter()
                .all(|e| !e.2 || e.0.len() <= LONGEST_WITHOUT_SEMICOLON)
        );
    }

    #[test]
    fn unescapes_as_go() {
        // Recorded from Go.
        for (s, want) in [
            ("", ""),
            ("a", "a"),
            ("&", "&"),
            ("a&&b", "a&&b"),
            ("&;", "&;"),
            ("&amp;", "&"),
            ("&ampx", "&x"),
            ("&amp;lt;", "&lt;"),
            ("&ltx;", "<x;"),
            ("&notin;", "\u{2209}"),
            ("&notinx;", "\u{00ac}inx;"),
            ("&notit;", "\u{00ac}it;"),
            ("&noti", "\u{00ac}i"),
            ("&nLt;", "&nLt;"),
            ("&bne;x", "=\u{20e5}x"),
            ("&semi;", ";"),
            ("&copysr&reg", "\u{00a9}sr\u{00ae}"),
            ("&gt3", ">3"),
            ("&#", "&#"),
            ("&#5", "&#5"),
            ("&#5;", "\x05"),
            ("&#65", "A"),
            ("&#65;", "A"),
            ("&#65x", "Ax"),
            ("&#x;y", "\u{fffd}y"),
            ("&#x41;", "A"),
            ("&#X4a", "J"),
            ("&#x80;", "\u{20ac}"),
            ("&#159;", "\u{0178}"),
            ("&#0;;", "\u{fffd};"),
            ("&#xD800;", "\u{fffd}"),
            ("&#x110000;", "\u{fffd}"),
            ("&#4294967361;", "A"),
            ("&#2147483649;", "\u{fffd}"),
            ("&\u{00e9};", "&\u{00e9};"),
            ("&CounterClockwiseContourIntegral;", "\u{2233}"),
            ("&lt\u{00e9}", "<\u{00e9}"),
            ("&a&amp;", "&a&"),
        ] {
            assert_eq!(unescape_string(s), want, "{s:?}");
        }
    }
}
