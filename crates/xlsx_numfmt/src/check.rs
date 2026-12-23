use crate::*;

/// MaxSections is the most sections a format code has: positive,
/// negative, zero and text (ECMA-376 Part 1 §18.8.31, numFmts: "up to
/// four sections of format codes, separated by semicolons").
pub const MAX_SECTIONS: i64 = 4;

/// Check reports why format is not a format code a spreadsheet can lex,
/// or nil when it is. It checks the lexical structure the other
/// functions of this package walk (firstSection, scanSection): every
/// quoted literal is closed, every backslash escape and _ (skip width)
/// and * (repeat) mark is followed by the character it applies to, every
/// bracket group ([Red], [$-409], [h]) is closed within its section, and
/// there are at most MaxSections sections. It does not judge whether the
/// characters of a section make sense together (Excel accepts many
/// codes whose letters it shows as literals).
pub fn check(format: &str) -> std::result::Result<(), gostd::Error> {
    if format.is_empty() {
        return Err(gostd::errors::new("a format code is not empty"));
    }
    let b = format.as_bytes();
    let mut sections = 1;
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        let rest = &b[i + 1..];
        match c {
            b'"' => match rest.iter().position(|&x| x == b'"') {
                None => return Err(gostd::errors::new("a quoted literal is not closed with \"")),
                Some(j) => i += j + 1,
            },
            b'\\' | b'_' | b'*' => {
                let w = rune_len(rest);
                if w == 0 {
                    return Err(gostd::errorf!(
                        "{} is the last character: it needs a character after it",
                        c as char
                    ));
                }
                i += w;
            }
            b'[' => match rest.iter().position(|&x| x == b']' || x == b';') {
                Some(j) if rest[j] == b']' => i += j + 1,
                _ => {
                    return Err(gostd::errors::new(
                        "a [ group is not closed with ] in its section",
                    ));
                }
            },
            b';' => {
                sections += 1;
                if sections > MAX_SECTIONS {
                    return Err(gostd::errors::new(
                        "a format code has at most four sections",
                    ));
                }
            }
            _ => {}
        }
        i += 1;
    }
    Ok(())
}

/// IsGeneral reports whether format is the General format code, which
/// spreadsheets match without regard to case (Classify's General): the
/// built-in format 0 (BuiltIn).
pub fn is_general(format: &str) -> bool {
    gostd::strings::equal_fold(format, "General")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_codes() {
        for bad in [
            "",
            "[Red",
            "[",
            "0\"",
            "\"",
            "0\\",
            "0_",
            "0*",
            "[$-409",
            "0;0;0;@;@",
            "[Red;0]0",
        ] {
            assert!(check(bad).is_err(), "check({bad:?}) passes, want an error");
        }
        for good in [
            "General",
            "general",
            "0",
            "0.00",
            "#,##0",
            "yyyy-mm-dd",
            "@",
            "0.0\" kg\"",
            "\\€0",
            "_-* #,##0_-;-* #,##0_-;_-* \"-\"_-;_-@_-",
            "[Red]0;[Blue]-0",
            "[$-409]mmmm d, yyyy",
            "[h]:mm:ss",
            "\"a;b\"0",
            "0\\;",
            "[$€-2] #,##0.00",
            "0;0;0;@",
            "**0",
            "__0",
            "\"[\"0",
        ] {
            assert!(check(good).is_ok(), "check({good:?}) = {:?}", check(good));
        }
        assert!(is_general("gENERAL") && !is_general("General "));
        assert_eq!(
            check("0\\").unwrap_err().to_string(),
            "\\ is the last character: it needs a character after it"
        );
    }

    #[test]
    fn check_built_ins() {
        for id in 0..164 {
            if let Some(s) = built_in(id) {
                assert!(check(&s).is_ok(), "built_in({id}) {s:?}");
            }
        }
    }
}
