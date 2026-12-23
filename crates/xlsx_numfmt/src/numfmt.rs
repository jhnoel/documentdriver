use gostd::strings;
use gostd::unicode::utf8;
use std::sync::LazyLock;

/// Kind classifies a number format by the data it renders.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i64)]
pub enum Kind {
    #[default]
    General = 0,
    Number = 1,
    Text = 2,
    Date = 3,
    DateTime = 4,
    Time = 5,
    Duration = 6,
}

pub(crate) static KIND_NAMES: [&str; 7] = [
    "General", "Number", "Text", "Date", "DateTime", "Time", "Duration",
];

impl Kind {
    /// String returns the name of the format kind.
    pub fn string(self) -> String {
        KIND_NAMES[self as usize].to_string()
    }
}

/// builtins are the built-in number formats of ECMA-376 Part 1 §18.8.30
/// (numFmt) for the ids 0-22, 37-40 and 45-49. The spec's table gives 14 as
/// "mm-dd-yy", 22 as "m/d/yy h:mm" and 47 as "mmss.0"; Excel renders them
/// by locale (en-US m/d/yyyy), and only their Kind matters here. Ids 5-8
/// are locale currency formats the spec leaves to the application; the
/// en-US forms are given.
pub(crate) static BUILTINS: LazyLock<std::collections::BTreeMap<i64, &'static str>> =
    LazyLock::new(|| {
        std::collections::BTreeMap::from([
            (0, "General"),
            (1, "0"),
            (2, "0.00"),
            (3, "#,##0"),
            (4, "#,##0.00"),
            (5, "$#,##0_);($#,##0)"),
            (6, "$#,##0_);[Red]($#,##0)"),
            (7, "$#,##0.00_);($#,##0.00)"),
            (8, "$#,##0.00_);[Red]($#,##0.00)"),
            (9, "0%"),
            (10, "0.00%"),
            (11, "0.00E+00"),
            (12, "# ?/?"),
            (13, "# ??/??"),
            (14, "mm-dd-yy"),
            (15, "d-mmm-yy"),
            (16, "d-mmm"),
            (17, "mmm-yy"),
            (18, "h:mm AM/PM"),
            (19, "h:mm:ss AM/PM"),
            (20, "h:mm"),
            (21, "h:mm:ss"),
            (22, "m/d/yy h:mm"),
            (37, "#,##0_);(#,##0)"),
            (38, "#,##0_);[Red](#,##0)"),
            (39, "#,##0.00_);(#,##0.00)"),
            (40, "#,##0.00_);[Red](#,##0.00)"),
            (45, "mm:ss"),
            (46, "[h]:mm:ss"),
            (47, "mm:ss.0"),
            (48, "##0.0E+0"),
            (49, "@"),
        ])
    });

/// BuiltIn returns the built-in number format with the given id, in its
/// en-US form as ECMA-376 Part 1 §18.8.30 (numFmt) lists it. It reports
/// false for an id the spec assigns no format to.
pub fn built_in(id: i64) -> Option<String> {
    BUILTINS.get(&id).map(|s| s.to_string())
}

/// Classify reports the kind of data a number format renders. It follows
/// the behaviour of Apache POI's DateUtil.isADateFormat
/// (https://poi.apache.org/apidocs/dev/org/apache/poi/ss/usermodel/DateUtil.html),
/// written independently, and reports a finer-grained kind than POI's
/// boolean. Only the first section counts: sections after a ';' hold the
/// negative, zero and text forms, which never change the kind.
pub fn classify(format: &str) -> Kind {
    let (toks, has_at, elapsed) = scan_section(first_section(format));
    if elapsed {
        return Kind::Duration;
    }
    if strings::trim_space(&utf8::lossy(&toks)) == "general" {
        return Kind::General;
    }
    match detect(&toks) {
        (true, true) => Kind::DateTime,
        (true, false) => Kind::Date,
        (false, true) => Kind::Time,
        _ if has_at => Kind::Text,
        _ => Kind::Number,
    }
}

/// firstSection returns the part of a format before its first ';' that is
/// outside a quoted literal or a bracket group and not backslash-escaped.
pub(crate) fn first_section(format: &str) -> &str {
    let b = format.as_bytes();
    let mut in_quotes = false;
    let mut depth = 0;
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            c if in_quotes => {
                if c == b'"' {
                    in_quotes = false;
                }
            }
            b'\\' => i += rune_len(&b[i + 1..]),
            b'"' => in_quotes = true,
            b'[' => depth += 1,
            b']' => {
                if depth > 0 {
                    depth -= 1;
                }
            }
            b';' if depth == 0 => return &format[..i],
            _ => {}
        }
        i += 1;
    }
    format
}

/// scanSection reduces a format section to its significant characters:
/// quoted literals, backslash escapes, _x and *x padding and bracket
/// groups are dropped. An elapsed-time bracket ([h], [hh], [m], [mm],
/// [s], [ss], in any case) instead reports elapsed. Letters are lowercased;
/// every other significant byte is kept, so '@' survives for the text check.
pub(crate) fn scan_section(sec: &str) -> (Vec<u8>, bool, bool) {
    let b = sec.as_bytes();
    let mut toks = Vec::with_capacity(b.len());
    let (mut has_at, mut elapsed) = (false, false);
    let mut in_quotes = false;
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            c if in_quotes => {
                if c == b'"' {
                    in_quotes = false;
                }
            }
            b'"' => in_quotes = true,
            b'\\' | b'_' | b'*' => i += rune_len(&b[i + 1..]),
            b'[' => {
                let Some(j) = b[i + 1..].iter().position(|&x| x == b']') else {
                    break;
                };
                if elapsed_group(&sec[i + 1..i + 1 + j]) {
                    elapsed = true;
                }
                i += j + 1;
            }
            c => {
                if c == b'@' {
                    has_at = true;
                }
                toks.push(c.to_ascii_lowercase());
            }
        }
        i += 1;
    }
    (toks, has_at, elapsed)
}

/// runeLen returns the width in bytes of the first rune of s, and 0 for an
/// empty string: how far an escape or padding mark skips.
pub(crate) fn rune_len(s: &[u8]) -> usize {
    if s.is_empty() {
        return 0;
    }
    utf8::decode_rune(s).1
}

/// elapsedGroup reports whether a bracket group names an elapsed-time unit:
/// [h], [hh], [m], [mm], [s] or [ss], in any case.
pub(crate) fn elapsed_group(g: &str) -> bool {
    matches!(
        strings::to_lower(strings::trim_space(g)).as_str(),
        "h" | "hh" | "m" | "mm" | "s" | "ss"
    )
}

/// detect scans the significant characters for date and time tokens. y and
/// d are dates; h and s are times; AM/PM and A/P are times; a run of one or
/// two m is minutes when it sits directly after an h or directly before an
/// s (ignoring separators), else it is a month (three or more are always
/// month names).
pub(crate) fn detect(toks: &[u8]) -> (bool, bool) {
    let (mut date, mut time) = (false, false);
    let mut s = toks.to_vec();
    for mark in [&b"am/pm"[..], b"a/p"] {
        let mut i = 0;
        while i + mark.len() <= s.len() {
            if s[i..].starts_with(mark) {
                time = true;
                s[i..i + mark.len()].fill(b' ');
                i += mark.len();
            } else {
                i += 1;
            }
        }
    }
    let mut i = 0;
    while i < s.len() {
        match s[i] {
            b'y' | b'd' => date = true,
            b'h' | b's' => time = true,
            b'm' => {
                let run = s[i..].iter().take_while(|&&c| c == b'm').count();
                if run >= 3 || !minutes(&s, i, i + run) {
                    date = true;
                } else {
                    time = true;
                }
                i += run - 1;
            }
            _ => {}
        }
        i += 1;
    }
    (date, time)
}

/// minutes reports whether the m run s[i:j] is a minute token: it is
/// directly after an h or directly before an s, with only separators
/// (non-letters) between.
pub(crate) fn minutes(s: &[u8], i: usize, j: usize) -> bool {
    if let Some(&c) = s[..i].iter().rev().find(|&&c| is_letter(c)) {
        return c == b'h';
    }
    s[j..].iter().find(|&&c| is_letter(c)) == Some(&b's')
}

/// isLetter reports whether byte c is an ASCII letter.
pub(crate) fn is_letter(c: u8) -> bool {
    c.is_ascii_alphabetic()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_ids() {
        assert_eq!(BUILTINS.len(), 32);
        assert_eq!(built_in(14).as_deref(), Some("mm-dd-yy"));
        for id in [-1, 23, 36, 41, 44, 50, 9999] {
            assert_eq!(built_in(id), None, "{id}");
        }
    }

    #[test]
    fn classify_formats() {
        use Kind::*;
        for (format, want) in [
            ("General", General),
            ("general", General),
            ("GENERAL", General),
            ("0", Number),
            ("0.00", Number),
            ("#,##0", Number),
            ("#,##0.00", Number),
            ("0%", Number),
            ("0.00E+00", Number),
            ("# ?/?", Number),
            ("@", Text),
            ("@@", Text),
            ("0.00 @", Text),
            ("", Number),
            ("m/d/yyyy", Date),
            ("d-mmm-yy", Date),
            ("d-mmm", Date),
            ("mmm-yy", Date),
            ("yyyy-mm-dd", Date),
            ("mm/dd/yyyy", Date),
            ("[$-409]mmm d, yyyy", Date),
            ("[$-409]d-mmm-yy", Date),
            ("mm", Date),
            ("m", Date),
            ("h:mm", Time),
            ("h:mm:ss", Time),
            ("hh:mm:ss", Time),
            ("h:mm AM/PM", Time),
            ("h:mm:ss AM/PM", Time),
            ("h:mm A/P", Time),
            ("mm:ss", Time),
            ("mm:ss.0", Time),
            ("m:ss", Time),
            ("h:m", Time),
            ("ss", Time),
            ("m/d/yyyy h:mm", DateTime),
            ("mm/dd/yyyy hh:mm:ss", DateTime),
            ("d-mmm-yy h:mm AM/PM", DateTime),
            ("yyyy-mm-dd hh:mm", DateTime),
            ("[h]:mm", Duration),
            ("[h]:mm:ss", Duration),
            ("[hh]:mm:ss", Duration),
            ("[m]", Duration),
            ("[mm]:ss", Duration),
            ("[s]", Duration),
            ("[ss]", Duration),
            ("[H]:MM", Duration),
            (r#""d" m/d/yyyy"#, Date),
            (r#""d" 0.00"#, Number),
            (r#""m""#, Number),
            (r#""General""#, Number),
            (r#"d\ m\ y"#, Date),
            (r#"\m 0.00"#, Number),
            (r#"0.00_m"#, Number),
            (r#"0.00*m"#, Number),
            ("[Red]0.00", Number),
            ("[Red][<0]-0.00", Number),
            ("[<100]0.00", Number),
            ("[$€-x]0.00", Number),
            ("[$-409]", Number),
            ("0.00;[Red]-0.00", Number),
            ("m/d/yyyy;@", Date),
            ("h:mm;[Red]h:mm", Time),
        ] {
            assert_eq!(classify(format), want, "{format:?}");
        }
    }

    #[test]
    fn classify_never_panics() {
        for format in [
            "\\",
            "_",
            "*",
            "[",
            "\"",
            "\\€",
            "_€m",
            "€[h",
            "a/",
            "am/p",
            "[ H ]",
            "m€s",
            "h\u{00a0}m",
        ] {
            for tail in ["", ";", "]", "\\", "€"] {
                classify(&format!("{format}{tail}"));
            }
        }
    }

    #[test]
    fn kind_names() {
        assert_eq!(Kind::General.string(), "General");
        assert_eq!(Kind::DateTime.string(), "DateTime");
        assert_eq!(Kind::Duration.string(), "Duration");
    }
}
