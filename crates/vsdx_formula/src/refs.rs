use crate::*;

/// Named is one reference of a formula to a shape or to a page by name.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Named {
    /// Page is the page named, "" for a reference without one: the name
    /// in Pages[Name]!, the argument of GOTOPAGE("Name"), or, when Link
    /// is set, the subaddress of HYPERLINK("","Name/Shape"), whole.
    pub page: String,
    /// Link is set for a HYPERLINK subaddress.
    pub link: bool,
    /// Sheet is the prefix before the "!" of the cell ("Sheet.5", or a
    /// shape's name), "" when there is none.
    pub sheet: String,
    /// start and end are where Page is written: between the brackets, or
    /// the whole string literal.
    start: usize,
    end: usize,
}

impl Named {
    /// The subaddress of a hyperlink, as a reference.
    pub fn link(page: &str) -> Named {
        Named {
            page: page.to_string(),
            link: true,
            ..Named::default()
        }
    }
}

/// References returns the references of f in order: the Sheet.N! and
/// Name! prefixes, Pages[Name]! with the prefix after it, and the pages
/// GOTOPAGE and HYPERLINK (with an empty address) name in a string
/// literal. Text the lexer classifies as a string is otherwise never a
/// reference. A page name in brackets may be in single quotes, a quote in
/// it doubled. It never panics and is linear in f.
pub fn references(f: &str) -> Vec<Named> {
    let mut out = Vec::new();
    if !f.contains(['!', '"']) {
        return out;
    }
    let mut i = 0;
    while i < f.len() {
        let (kind, mut end) = next(f, i);
        let text = &f[i..end];
        if kind == Kind::Ref
            && let Some(at) = pages_head(f, i)
            && let Some((page, past)) = bracketed(f, at)
        {
            let (sheet, rest) = sheet_prefix(f, past);
            out.push(Named {
                page,
                sheet,
                link: false,
                start: at,
                end: past - "]!".len(),
            });
            i = rest;
            continue;
        }
        if kind == Kind::Ref || f.as_bytes()[i] == b'\'' {
            let (sheet, rest) = sheet_prefix(f, i);
            if !sheet.is_empty() {
                out.push(Named {
                    sheet,
                    ..Named::default()
                });
                end = rest;
            }
        } else if kind == Kind::Func && ascii::equal_fold(text, "GOTOPAGE") {
            if let Some((page, past)) = literal_arg(f, end + 1) {
                out.push(Named {
                    page,
                    start: skip_space(f, end + 1),
                    end: past,
                    ..Named::default()
                });
            }
        } else if kind == Kind::Func
            && ascii::equal_fold(text, "HYPERLINK")
            && let Some((address, past)) = literal_arg(f, end + 1)
            && address.is_empty()
        {
            let past = skip_space(f, past);
            if f.as_bytes().get(past) == Some(&b',')
                && let Some((page, sub_end)) = literal_arg(f, past + 1)
            {
                out.push(Named {
                    page,
                    link: true,
                    sheet: String::new(),
                    start: skip_space(f, past + 1),
                    end: sub_end,
                });
            }
        }
        i = end;
    }
    out
}

/// MapPages returns f with the page of each reference to one renamed by
/// to, which gets the reference's Page and Link and returns the new text
/// if there is one, and None when nothing changed. Every other byte is
/// kept.
pub fn map_pages(f: &str, to: &dyn Fn(&str, bool) -> Option<String>) -> Option<String> {
    let mut out = String::new();
    let mut at = 0;
    for r in references(f).iter().filter(|r| !r.page.is_empty()) {
        let Some(name) = to(&r.page, r.link) else {
            continue;
        };
        out.push_str(&f[at..r.start]);
        out.push_str(&if f.as_bytes()[r.start - 1] != b'[' {
            // A function's string argument.
            format!("\"{}\"", name.replace('"', "\"\""))
        } else if f.as_bytes()[r.start] == b'\'' || name.contains(['[', ']', '\'', '!', '"']) {
            format!("'{}'", name.replace('\'', "''"))
        } else {
            name
        });
        at = r.end;
    }
    (at > 0).then(|| out + &f[at..])
}

/// SheetID returns N of a sheet name Sheet.N.
pub fn sheet_id(sheet: &str) -> Option<u32> {
    sheet_prefix_id(sheet)
}

/// pages_head returns the index past "Pages[" when f[i:] starts with it: a
/// reference to a cell of another page.
fn pages_head(f: &str, i: usize) -> Option<usize> {
    const HEAD: &str = "Pages[";
    let past = i + HEAD.len();
    (past < f.len() && f.as_bytes()[i..past].eq_ignore_ascii_case(HEAD.as_bytes())).then_some(past)
}

/// bracketed reads the page name at f[i:] up to its "]!" and returns it,
/// unquoted, and the index past the "!".
fn bracketed(f: &str, i: usize) -> Option<(String, usize)> {
    let (name, j) = match quoted_name(f, i) {
        Some(quoted) => quoted,
        None => {
            let n = f[i..].find(['[', ']'])?;
            (f[i..i + n].to_string(), i + n)
        }
    };
    (!name.is_empty() && f[j..].starts_with("]!")).then_some((name, j + "]!".len()))
}

/// sheetPrefix reads the sheet prefix at f[i:] (Sheet.5!, Name!, 'My
/// box'!) and returns its name, unquoted, and the index past the "!"; it
/// returns "" and i when there is none.
fn sheet_prefix(f: &str, i: usize) -> (String, usize) {
    let b = f.as_bytes();
    if let Some((name, j)) = quoted_name(f, i)
        && b.get(j) == Some(&b'!')
    {
        return (name, j + 1);
    }
    if b.get(i).is_some_and(|&c| is_name_start(c))
        && let Some(past) = ref_prefix(b, name_end(b, i))
    {
        return (f[i..past - 1].to_string(), past);
    }
    (String::new(), i)
}

/// quotedName reads the name in single quotes at f[i:], a doubled quote
/// standing for one, and returns it and the index past the closing quote.
fn quoted_name(f: &str, i: usize) -> Option<(String, usize)> {
    let b = f.as_bytes();
    if b.get(i) != Some(&b'\'') {
        return None;
    }
    let mut j = i + 1;
    while j < b.len() {
        if b[j] == b'\'' {
            if b.get(j + 1) != Some(&b'\'') {
                return Some((f[i + 1..j].replace("''", "'"), j + 1));
            }
            j += 1;
        }
        j += 1;
    }
    None
}

/// literalArg reads a function argument at f[i:] that is one string
/// literal and nothing else, and returns its text and the index past it.
fn literal_arg(f: &str, i: usize) -> Option<(String, usize)> {
    let b = f.as_bytes();
    let i = skip_space(f, i);
    if b.get(i) != Some(&b'"') {
        return None;
    }
    let (kind, end) = lex_string(b, i);
    if kind != Kind::String || !matches!(b.get(skip_space(f, end)), Some(b',' | b')')) {
        return None;
    }
    Some((f[i + 1..end - 1].replace("\"\"", "\""), end))
}

/// skipSpace returns the index of the first byte of f from i on that is
/// not white space.
fn skip_space(f: &str, mut i: usize) -> usize {
    while f.as_bytes().get(i).is_some_and(|&c| is_space(c)) {
        i += 1;
    }
    i
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only the page's name changes in each form of reference, quoted when
    /// it has to be.
    #[test]
    fn maps_pages() {
        for (f, name, want) in [
            (
                "2 * Pages[Old]!Sheet.4!Width+Old!X",
                "New 1",
                Some("2 * Pages[New 1]!Sheet.4!Width+Old!X"),
            ),
            (
                "Pages[old]!X+Pages[Other]!X",
                "a]b",
                Some("Pages['a]b']!X+Pages[Other]!X"),
            ),
            ("Pages['Old']!X", "It's", Some("Pages['It''s']!X")),
            (
                "IF(1,GOTOPAGE( \"Old\" ),\"Old\")",
                "a\"b",
                Some("IF(1,GOTOPAGE( \"a\"\"b\" ),\"Old\")"),
            ),
            (
                "HYPERLINK(\"\", \"Old/Sheet.4\")",
                "N",
                Some("HYPERLINK(\"\", \"N/Sheet.4\")"),
            ),
            ("Pages[\"]!X", "\"", Some("Pages['\"']!X")),
            ("Sheet.4!Width", "N", None),
        ] {
            let got = map_pages(f, &|page, link| {
                if link {
                    return page.strip_prefix("Old").map(|rest| name.to_string() + rest);
                }
                (page.eq_ignore_ascii_case("Old") || page == "\"").then(|| name.to_string())
            });
            assert_eq!(got.as_deref(), want, "{f}");
        }
    }

    /// Each form gives its page, link flag and sheet; text in strings gives
    /// none.
    #[test]
    fn finds_references() {
        for (f, want) in [
            ("Width*0.5", vec![]),
            (
                "Sheet.3!Width+Box!Width",
                vec![("", false, "Sheet.3"), ("", false, "Box")],
            ),
            ("Rectangle.12!Width", vec![("", false, "Rectangle.12")]),
            ("'My box'!Width", vec![("", false, "My box")]),
            (
                "Pages[Page-2]!Sheet.4!Width*2",
                vec![("Page-2", false, "Sheet.4")],
            ),
            ("pages[2]!PageWidth", vec![("2", false, "")]),
            ("Pages['It''s ]!']!X", vec![("It's ]!", false, "")]),
            ("Pages[Page 3]!Box.7!X", vec![("Page 3", false, "Box.7")]),
            ("GOTOPAGE( \"A \"\"b\"\"\" )", vec![("A \"b\"", false, "")]),
            (
                "HYPERLINK(\"\", \"P/Sheet.4\")",
                vec![("P/Sheet.4", true, "")],
            ),
            ("HYPERLINK(\"a.vsdx\",\"P\")", vec![]),
            ("GOTOPAGE(\"A\"&\"B\")", vec![]),
            ("\"Pages[Page-2]!Sheet.4!Width\"", vec![]),
            ("Pages[", vec![]),
            ("Pages['a", vec![]),
            ("GOTOPAGE(\"", vec![]),
        ] {
            let got = references(f);
            let got: Vec<_> = got
                .iter()
                .map(|r| (r.page.as_str(), r.link, r.sheet.as_str()))
                .collect();
            assert_eq!(got, want, "{f}");
        }
    }
}
