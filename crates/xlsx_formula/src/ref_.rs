use crate::*;
use gostd::{strings, unicode};

/// Prefix is the qualifier in front of a Ref, Name or Func token, split
/// into its parts.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Prefix {
    /// Text is the prefix as written, "!" included; "" when there is none.
    pub text: String,
    /// Book is the workbook between brackets ("1" for "[1]"), with any
    /// path written before the bracket in a quoted prefix; HasBook says a
    /// bracket was present.
    pub book: String,
    pub has_book: bool,
    /// First and Last are the sheet names, unquoted and unescaped. Last is
    /// set only for a 3-D span ("Jan:Mar").
    pub first: String,
    pub last: String,
    /// Quoted says the sheet part was written in quotes.
    pub quoted: bool,
}

impl Prefix {
    /// HasSheet reports whether the prefix names a sheet.
    pub fn has_sheet(&self) -> bool {
        !self.first.is_empty()
    }

    /// ThreeD reports whether the prefix names a span of sheets.
    pub fn three_d(&self) -> bool {
        !self.last.is_empty()
    }
}

/// SplitQualified splits the text of a Ref, Name or Func token into its
/// prefix and the rest (the cell, range, #REF!, name or function). ok is
/// false when a quoted prefix is malformed.
pub fn split_qualified(text: &str) -> Option<(Prefix, &str)> {
    let end = prefix_end(text) as usize;
    if end == 0 {
        return Some((Prefix::default(), text));
    }
    let (p, ok) = parse_prefix(&text[..end]);
    ok.then(|| (p, &text[end..]))
}

/// prefixEnd returns the length of the prefix (through "!") at the start
/// of a token's text, or 0.
pub(crate) fn prefix_end(t: &str) -> i64 {
    if t.starts_with('!') {
        return 1;
    }
    prefix_at(t, 0)
}

/// parsePrefix parses a prefix text that prefixEnd found.
pub(crate) fn parse_prefix(t: &str) -> (Prefix, bool) {
    let mut p = Prefix {
        text: t.to_string(),
        ..Default::default()
    };
    let mut body = t.strip_suffix('!').unwrap_or(t);
    if body.is_empty() {
        return (p, true);
    }
    if let Some((book, rest)) = body.strip_prefix('[').and_then(|b| b.split_once(']')) {
        p.has_book = true;
        p.book = book.to_string();
        body = rest;
        if body.is_empty() {
            return (p, true);
        }
    }
    let (mut first, span) = body.split_at(sheet_part(body, 0, &mut Seen::default()) as usize);
    let mut last = span.strip_prefix(':').unwrap_or(span); // after ":"
    let (unquoted_first, unquoted_last);
    if last.starts_with('\'') {
        p.quoted = true;
        unquoted_last = unquote(last);
        last = &unquoted_last;
    }
    if first.starts_with('\'') {
        p.quoted = true;
        unquoted_first = unquote(first);
        first = &unquoted_first;
        if last.is_empty() && !p.has_book {
            // '[1]Sheet'!, 'C:\dir\[Book.xlsx]Sheet'! and 'Jan:Mar'!
            if let Some((dir, rest)) = first.split_once('[') {
                let Some((book, sheet)) = rest.split_once(']') else {
                    return (p, false);
                };
                p.has_book = true;
                p.book = format!("{dir}{book}");
                first = sheet;
            }
            (first, last) = first.split_once(':').unwrap_or((first, ""));
        }
    }
    if first.is_empty() || !span.is_empty() && last.is_empty() {
        return (p, false);
    }
    p.first = first.to_string();
    p.last = last.to_string();
    (p, true)
}

/// unquote strips the quotes of a quoted sheet name and undoes "”".
pub(crate) fn unquote(q: &str) -> String {
    let inner = q.strip_prefix('\'').unwrap_or(q);
    inner.strip_suffix('\'').unwrap_or(inner).replace("''", "'")
}

/// NeedsQuote reports whether a sheet name must be quoted in a reference:
/// ReadsBare is false for it, it holds a character other than letters and
/// digits of any script, "_" and ".", or it is the word TRUE or FALSE. It
/// errs towards quoting, which is always valid.
pub fn needs_quote(sheet: &str) -> bool {
    let plain = |r| matches!(r, '_' | '.') || unicode::is_letter(r) || unicode::is_digit(r);
    !reads_bare(sheet)
        || strings::equal_fold(sheet, "TRUE")
        || strings::equal_fold(sheet, "FALSE")
        || !sheet.chars().all(plain)
}

/// ReadsBare reports whether a sheet name written without quotes is read
/// as one: it starts with a letter, "_" or "\", holds only characters a
/// name may, and does not read as a cell reference in A1 or R1C1 form
/// (LooksLikeCellRef). It takes more names than are written bare
/// (NeedsQuote).
pub fn reads_bare(sheet: &str) -> bool {
    !looks_like_cell_ref(sheet)
        && sheet.starts_with(is_name_start)
        && sheet.chars().all(is_name_char)
}

/// SheetPrefix writes the prefix for a sheet or a 3-D span (last may be
/// ""), "!" included, quoting when either name needs it.
pub fn sheet_prefix(first: &str, last: &str) -> String {
    let mut b = String::new();
    write_sheet_prefix(&mut b, "", false, first, last);
    b
}

/// quotedApart writes a 3-D span prefix with each end quoted on its own
/// ("'Jan':'My Sheet'!"), the form Excel-authored corpus files hold beside
/// Excel's usual 'Jan:My Sheet'! (prefixAt reads both).
pub(crate) fn quoted_apart(first: &str, last: &str) -> String {
    format!(
        "'{}':'{}'!",
        first.replace('\'', "''"),
        last.replace('\'', "''")
    )
}

/// writeSheetPrefix writes the sheet or 3-D span prefix, with its workbook, to b.
pub(crate) fn write_sheet_prefix(
    b: &mut String,
    book: &str,
    has_book: bool,
    first: &str,
    last: &str,
) {
    if !last.is_empty() && (first.contains(':') || last.contains(':')) {
        // A span whose name holds ":" (no Excel sheet name does) cannot
        // be quoted as one 'First:Last' (it would split elsewhere when
        // read back): each end is quoted on its own, as parsePrefix reads.
        write_sheet_prefix(b, book, has_book, first, "");
        b.pop(); // "!"
        b.push_str(":'");
        b.push_str(&last.replace('\'', "''"));
        b.push_str("'!");
        return;
    }
    let quote = needs_quote(first) || !last.is_empty() && needs_quote(last);
    let name = |b: &mut String, s: &str| {
        if quote {
            b.push_str(&s.replace('\'', "''"));
        } else {
            b.push_str(s);
        }
    };
    if quote {
        b.push('\'');
    }
    if has_book {
        b.push('[');
        b.push_str(book);
        b.push(']');
    }
    name(b, first);
    if !last.is_empty() {
        b.push(':');
        name(b, last);
    }
    if quote {
        b.push('\'');
    }
    b.push('!');
}

/// ParseRefBody parses what follows a Ref token's prefix: a range, or
/// #REF! (isErr).
pub fn parse_ref_body(body: &str) -> Option<(Range, bool)> {
    if strings::equal_fold(body, "#REF!") {
        return Some((Range::default(), true));
    }
    Some((parse_range(body)?, false))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn splits_qualified() {
        for (s, book, first, last, has_book, quoted, rest) in [
            ("A1", "", "", "", false, false, "A1"),
            ("Sheet1!A1", "", "Sheet1", "", false, false, "A1"),
            ("'It''s'!A1", "", "It's", "", false, true, "A1"),
            ("Jan:Mar!A1", "", "Jan", "Mar", false, false, "A1"),
            ("'Jan 1:Mar'!A1", "", "Jan 1", "Mar", false, true, "A1"),
            ("'a':'b'!A1", "", "a", "b", false, true, "A1"),
            ("[1]Sheet1!A1", "1", "Sheet1", "", true, false, "A1"),
            ("'[1]My Sheet'!A1", "1", "My Sheet", "", true, true, "A1"),
            ("[1]!Rate", "1", "", "", true, false, "Rate"),
            ("!A1", "", "", "", false, false, "A1"),
        ] {
            let (p, got) = split_qualified(s).unwrap();
            assert_eq!(
                (&*p.book, &*p.first, &*p.last),
                (book, first, last),
                "{s:?}"
            );
            assert_eq!(
                (p.has_book, p.quoted, got),
                (has_book, quoted, rest),
                "{s:?}"
            );
        }
    }

    #[test]
    fn knows_what_needs_quotes() {
        for s in ["Sheet1", "Data_2024", "Résumé"] {
            assert!(!needs_quote(s), "{s:?}");
        }
        for s in [
            "My Sheet", "2024", "A1", "R1C1", "R", "It's", "a-b", "", ".x",
        ] {
            assert!(needs_quote(s), "{s:?}");
        }
        // Names read without quotes and written with them.
        for s in ["Q1–Q2", "a\\b", "TRUE", "False"] {
            assert!(reads_bare(s) && needs_quote(s), "{s:?}");
        }
        for s in ["年度", "Δ_1.b"] {
            assert!(!needs_quote(s), "{s:?}");
        }
        assert_eq!(sheet_prefix("It's", ""), "'It''s'!");
        assert_eq!(sheet_prefix("Jan", "Mar 2"), "'Jan:Mar 2'!");
    }
}
