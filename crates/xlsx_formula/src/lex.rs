use crate::*;
use gostd::strings;

/// Lex splits a stored formula into tokens. It never fails: text it cannot
/// classify becomes an Invalid token, and the token texts always
/// concatenate back to s. It is a single forward pass with no recursion.
pub fn lex(s: &str) -> Vec<Token<'_>> {
    let mut toks = Vec::with_capacity(1 + s.len() / 4);
    let mut seen = Seen::default();
    let mut i = 0;
    while i < s.len() {
        let (kind, end) = next(s, i as i64, &mut seen);
        let end = end as usize;
        toks.push(Token {
            kind,
            text: &s[i..end],
            pos: i as i64,
        });
        i = end;
    }
    toks
}

/// Seen keeps the ends of the sheet names last looked at, so that the
/// tokens of one long run of name characters do not each walk it to its
/// end: lexing reads every character a bounded number of times.
#[derive(Default)]
pub(crate) struct Seen {
    /// runs are the spans [from, to) of the last two runs of name
    /// characters: a prefix has at most two names.
    runs: [(i64, i64); 2],
    /// older is the entry of runs to replace next.
    older: usize,
    /// quoted is the start and the end of the last quoted name.
    quoted: Option<(i64, i64)>,
}

impl Seen {
    /// run_end is sheet_run_end, remembered.
    fn run_end(&mut self, s: &str, i: i64) -> i64 {
        if let Some(&(_, to)) = self.runs.iter().find(|&&(from, to)| from <= i && i < to) {
            return to;
        }
        let to = sheet_run_end(s, i);
        if to > i {
            self.runs[self.older] = (i, to);
            self.older = 1 - self.older;
        }
        to
    }

    /// quoted_end is quoted_end, remembered.
    fn quoted_end(&mut self, s: &str, i: i64) -> i64 {
        match self.quoted {
            Some((from, to)) if from == i => to,
            _ => {
                let to = quoted_end(s, i);
                self.quoted = Some((i, to));
                to
            }
        }
    }
}

/// next classifies the token at s[i:] and returns its kind and end, which
/// is always past i.
pub(crate) fn next(s: &str, i: i64, seen: &mut Seen) -> (Kind, i64) {
    let b = s.as_bytes();
    let at = |j: i64| b.get(j as usize).copied();
    let c = b[i as usize];
    match c {
        b' ' | b'\t' | b'\r' | b'\n' => {
            let mut j = i + 1;
            while at(j).is_some_and(is_space) {
                j += 1;
            }
            return (Kind::Space, j);
        }
        b'"' => return lex_string(s, i),
        b'#' => {
            let n = error_literal_len(&s[i as usize..]);
            if n > 0 {
                return (Kind::Error, i + n);
            }
            return (Kind::Hash, i + 1);
        }
        b'@' => return (Kind::At, i + 1),
        b'(' => return (Kind::LParen, i + 1),
        b')' => return (Kind::RParen, i + 1),
        b'{' => return (Kind::LBrace, i + 1),
        b'}' => return (Kind::RBrace, i + 1),
        b',' => return (Kind::Comma, i + 1),
        b';' => return (Kind::Semicolon, i + 1),
        b'+' | b'-' | b'*' | b'/' | b'^' | b'&' | b'=' | b'%' | b':' => return (Kind::Op, i + 1),
        b'<' => {
            return (
                Kind::Op,
                if matches!(at(i + 1), Some(b'=' | b'>')) {
                    i + 2
                } else {
                    i + 1
                },
            );
        }
        b'>' => {
            return (
                Kind::Op,
                if at(i + 1) == Some(b'=') {
                    i + 2
                } else {
                    i + 1
                },
            );
        }
        b'\'' => {
            let p = prefix_at_seen(s, i, seen);
            if p > 0 {
                return after_bang(s, p);
            }
            let j = quoted_end(s, i);
            return (Kind::Invalid, if j > 0 { j } else { b.len() as i64 });
        }
        b'[' => {
            let p = prefix_at_seen(s, i, seen);
            if p > 0 {
                return after_bang(s, p);
            }
            let e = bracket_end(s, i);
            if e > 0 {
                return (Kind::StructRef, e);
            }
            return (Kind::Invalid, b.len() as i64);
        }
        b'!' => return after_bang(s, i + 1),
        _ => {}
    }
    let p = prefix_at_seen(s, i, seen);
    if p > 0 {
        return after_bang(s, p);
    }
    let end = ref_end(s, i);
    if end > 0 {
        return (Kind::Ref, end);
    }
    if is_digit(c) || c == b'.' && at(i + 1).is_some_and(is_digit) {
        return (Kind::Number, number_end(s, i));
    }
    match rune_at(s, i) {
        Some(r) if is_name_start(r) => identifier(s, i),
        r => (Kind::Invalid, i + r.map_or(1, |r| r.len_utf8() as i64)),
    }
}

/// rune_at returns the character at byte i, if s has one there.
fn rune_at(s: &str, i: i64) -> Option<char> {
    s.get(i as usize..)?.chars().next()
}

/// afterBang lexes what follows a reference prefix ending at j (just past
/// "!"). A prefix with nothing it can qualify is Invalid.
pub(crate) fn after_bang(s: &str, j: i64) -> (Kind, i64) {
    let u = j as usize;
    if s.get(u..u + 5)
        .is_some_and(|t| strings::equal_fold(t, "#REF!"))
    {
        return (Kind::Ref, j + 5);
    }
    let end = ref_end(s, j);
    if end > 0 {
        return (Kind::Ref, end);
    }
    if rune_at(s, j).is_some_and(is_name_start) {
        return identifier(s, j);
    }
    (Kind::Invalid, j)
}

/// identifier lexes a name starting at s[i:] and classifies it by what
/// follows: "(" makes a function, "[" a table reference.
pub(crate) fn identifier(s: &str, i: i64) -> (Kind, i64) {
    let e = name_end(s, i);
    match s.as_bytes().get(e as usize) {
        Some(b'(') => return (Kind::Func, e),
        Some(b'[') => {
            let b = bracket_end(s, e);
            if b < 0 {
                return (Kind::Invalid, s.len() as i64);
            }
            return (Kind::StructRef, b);
        }
        _ => {}
    }
    let w = &s[i as usize..e as usize];
    if strings::equal_fold(w, "TRUE") || strings::equal_fold(w, "FALSE") {
        return (Kind::Bool, e);
    }
    (Kind::Name, e)
}

/// refEnd returns the end of a reference at s[i:] (an area, cell, whole
/// columns or whole rows) when the text there is one and is not the start
/// of a longer name or a function call; 0 otherwise.
pub(crate) fn ref_end(s: &str, i: i64) -> i64 {
    let Some((r, end)) = scan_range(s, i) else {
        return 0;
    };
    if ref_boundary(s, end) {
        return end;
    }
    if r.kind == RangeKind::Cells && !r.single {
        // "A1:B2x": the area is not a reference, but A1 may still be.
        if let Some((_, e)) = scan_cell(s, i)
            && ref_boundary(s, e)
        {
            return e;
        }
    }
    0
}

/// refBoundary reports whether a reference may end at s[e]: at the end, or
/// before a character that cannot continue a name or open a call.
pub(crate) fn ref_boundary(s: &str, e: i64) -> bool {
    match rune_at(s, e) {
        None => true,
        Some('(' | '[' | '!' | '$') => false,
        Some(r) => !is_name_char(r),
    }
}

/// prefixAt returns the end (past "!") of a reference prefix at s[i:], or
/// 0 when there is none. A prefix is an optional workbook in brackets
/// ("[1]", taken literally up to the first "]"), then "!" alone or one or
/// two sheet names joined by ":" (a 3-D span), each bare or quoted, then
/// "!". A quoted name may hold the workbook itself ("'[1]Sheet 1'!").
/// Excel writes a 3-D span quoted as a whole ("'Jan:Mar'!"); two names
/// quoted apart ("'a':'b'!") are accepted as Excel-authored corpus files
/// hold them.
pub(crate) fn prefix_at(s: &str, i: i64) -> i64 {
    prefix_at_seen(s, i, &mut Seen::default())
}

/// prefix_at_seen is prefix_at with the name ends already known.
fn prefix_at_seen(s: &str, i: i64, seen: &mut Seen) -> i64 {
    let b = s.as_bytes();
    let at = |j: i64| b.get(j as usize).copied();
    let mut j = i;
    if at(j) == Some(b'[') {
        let Some(k) = b[j as usize..].iter().position(|&c| c == b']') else {
            return 0;
        };
        j += k as i64 + 1;
        if at(j) == Some(b'!') {
            return j + 1;
        }
    }
    let e = sheet_part(s, j, seen);
    if e == 0 {
        return 0;
    }
    match at(e) {
        Some(b'!') => return e + 1,
        Some(b':') => {
            let f = sheet_part(s, e + 1, seen);
            if f > 0 && at(f) == Some(b'!') {
                return f + 1;
            }
        }
        _ => {}
    }
    0
}

/// sheetPart returns the end of a quoted or bare sheet name at s[i:], or 0.
pub(crate) fn sheet_part(s: &str, i: i64, seen: &mut Seen) -> i64 {
    match s.as_bytes().get(i as usize) {
        None => 0,
        Some(b'\'') => seen.quoted_end(s, i).max(0),
        Some(_) => {
            let e = seen.run_end(s, i);
            if e > i { e } else { 0 }
        }
    }
}

/// sheetRunEnd skips the characters an unquoted sheet name may hold.
pub(crate) fn sheet_run_end(s: &str, i: i64) -> i64 {
    let rest = s.get(i as usize..).unwrap_or("");
    i + rest.find(|r| !is_name_char(r)).unwrap_or(rest.len()) as i64
}

/// nameEnd returns the end of the name starting at s[i:].
pub(crate) fn name_end(s: &str, i: i64) -> i64 {
    sheet_run_end(s, i)
}

/// quotedEnd returns the end of the quoted name starting at s[i] == '\”,
/// just past the closing quote, with "”" as an escaped quote; -1 if it is
/// not closed.
pub(crate) fn quoted_end(s: &str, i: i64) -> i64 {
    closing_quote(s, i, b'\'')
}

/// closing_quote returns the end past the quote that closes the one at
/// s[i], a doubled quote being an escaped one; -1 if it is not closed.
fn closing_quote(s: &str, i: i64, quote: u8) -> i64 {
    let b = s.as_bytes();
    let mut j = i as usize + 1;
    while j < b.len() {
        if b[j] == quote {
            if b.get(j + 1) != Some(&quote) {
                return j as i64 + 1;
            }
            j += 1;
        }
        j += 1;
    }
    -1
}

/// bracketEnd returns the end of the balanced bracket group starting at
/// s[i] == '[', where "'" escapes the next character; -1 if it is not
/// closed.
pub(crate) fn bracket_end(s: &str, i: i64) -> i64 {
    let b = s.as_bytes();
    let mut depth = 0;
    let mut j = i as usize;
    while j < b.len() {
        match b[j] {
            b'\'' => j += 1,
            b'[' => depth += 1,
            b']' => {
                depth -= 1;
                if depth == 0 {
                    return j as i64 + 1;
                }
            }
            _ => {}
        }
        j += 1;
    }
    -1
}

/// lexString returns String and the end past the string literal at s[i:], or Invalid when unterminated.
pub(crate) fn lex_string(s: &str, i: i64) -> (Kind, i64) {
    match closing_quote(s, i, b'"') {
        -1 => (Kind::Invalid, s.len() as i64),
        end => (Kind::String, end),
    }
}

/// numberEnd returns the end of the number at s[i:].
pub(crate) fn number_end(s: &str, i: i64) -> i64 {
    let b = s.as_bytes();
    let digits = |mut j: usize| {
        while j < b.len() && is_digit(b[j]) {
            j += 1;
        }
        j
    };
    let mut j = digits(i as usize);
    if b.get(j) == Some(&b'.') {
        j = digits(j + 1);
    }
    if matches!(b.get(j), Some(b'e' | b'E')) {
        let mut k = j + 1;
        if matches!(b.get(k), Some(b'+' | b'-')) {
            k += 1;
        }
        let end = digits(k);
        if end > k {
            j = end;
        }
    }
    j as i64
}

/// errorLiteralLen returns the length of the error literal s starts with,
/// ignoring case, or 0.
pub(crate) fn error_literal_len(s: &str) -> i64 {
    let starts = |e: &&&str| {
        s.get(..e.len())
            .is_some_and(|head| strings::equal_fold(head, e))
    };
    ERROR_LITERALS
        .iter()
        .filter(starts)
        .map(|e| e.len() as i64)
        .max()
        .unwrap_or(0)
}

/// isSpace reports whether c is a space, tab, carriage return, or newline.
pub(crate) fn is_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\r' | b'\n')
}

/// isNameStart and isNameChar follow the defined-name rules of [MS-XLSX]
/// §2.2.2 (name-start-character, name-character) for ASCII: a letter, "_"
/// or "\\" to start, then also digits, "." and "?". Every other valid
/// non-ASCII character counts as a letter: Excel-authored corpus files
/// hold sheet names with punctuation such as U+30FB unquoted and formulas
/// with typographic quotes it read as names.
pub(crate) fn is_name_start(r: char) -> bool {
    if r.is_ascii() {
        return matches!(r, '_' | '\\') || r.is_ascii_alphabetic();
    }
    r != char::REPLACEMENT_CHARACTER
}

/// isNameChar reports whether r can appear in a defined name after its first character.
pub(crate) fn is_name_char(r: char) -> bool {
    if r.is_ascii() {
        return matches!(r, '_' | '\\' | '.' | '?') || r.is_ascii_alphanumeric();
    }
    r != char::REPLACEMENT_CHARACTER
}

#[cfg(test)]
mod tests {
    use super::*;
    fn kinds(toks: &[Token]) -> String {
        toks.iter()
            .map(|t| format!("{}:{}", t.kind.string(), t.text))
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn lexes() {
        for (s, want) in [
            ("SUM(A1:B2)", "func:SUM lparen:( ref:A1:B2 rparen:)"),
            ("LOG10(1E5)", "func:LOG10 lparen:( number:1E5 rparen:)"),
            ("$A$1+A$2*$B3", "ref:$A$1 op:+ ref:A$2 op:* ref:$B3"),
            ("A:A 1:1", "ref:A:A space:  ref:1:1"),
            ("Sheet1!A1", "ref:Sheet1!A1"),
            ("'My Sheet'!$A$1", "ref:'My Sheet'!$A$1"),
            ("'It''s'!A1", "ref:'It''s'!A1"),
            ("Jan:Mar!B2", "ref:Jan:Mar!B2"),
            ("'Jan 1:Mar'!B2", "ref:'Jan 1:Mar'!B2"),
            ("'a':'b'!B2", "ref:'a':'b'!B2"),
            ("[1]Sheet1!A1", "ref:[1]Sheet1!A1"),
            ("'[1]My Sheet'!A1", "ref:'[1]My Sheet'!A1"),
            ("[1]!Rate", "name:[1]!Rate"),
            ("Sheet2!#REF!", "ref:Sheet2!#REF!"),
            ("#REF!+#N/A", "error:#REF! op:+ error:#N/A"),
            ("Sheet1!Rate", "name:Sheet1!Rate"),
            ("!A1", "ref:!A1"),
            (
                "_xlfn._xlws.SORT(A1:A3)",
                "func:_xlfn._xlws.SORT lparen:( ref:A1:A3 rparen:)",
            ),
            (
                "_xlfn.LET(_xlpm.x,1,_xlpm.x)",
                "func:_xlfn.LET lparen:( name:_xlpm.x comma:, number:1 comma:, name:_xlpm.x rparen:)",
            ),
            (
                "_xlfn.ANCHORARRAY(A1)",
                "func:_xlfn.ANCHORARRAY lparen:( ref:A1 rparen:)",
            ),
            (
                "Sales[[#This Row],[Qty]]",
                "structref:Sales[[#This Row],[Qty]]",
            ),
            ("T[Col'[x']]", "structref:T[Col'[x']]"),
            (
                "{1,2;-3,\"a\"\"b\"}",
                "lbrace:{ number:1 comma:, number:2 semicolon:; op:- number:3 comma:, string:\"a\"\"b\" rbrace:}",
            ),
            (
                "TRUE<>FALSE()",
                "bool:TRUE op:<> func:FALSE lparen:( rparen:)",
            ),
            ("A1>=.5%", "ref:A1 op:>= number:.5 op:%"),
            ("XFE1+A1B", "name:XFE1 op:+ name:A1B"),
            ("A1:B2C", "ref:A1 op:: name:B2C"),
            ("A1#", "ref:A1 hash:#"),
            ("@A1", "at:@ ref:A1"),
            ("\"open", "invalid:\"open"),
            ("'no bang'", "invalid:'no bang'"),
            ("[open", "invalid:[open"),
            ("Sheet・1!A1", "ref:Sheet・1!A1"),
            ("A1<>““", "ref:A1 op:<> name:““"),
            ("\u{fffd}", "invalid:\u{fffd}"),
        ] {
            let toks = lex(s);
            assert_eq!(kinds(&toks), want, "{s:?}");
            assert_eq!(join(&toks), s);
        }
    }

    // Tokens that share one long run of name characters, with what follows
    // it, are found in one pass; a quadratic walk would take minutes here.
    #[test]
    fn long_runs_are_linear() {
        for (unit, tail) in [
            ("1.", ""),
            ("?", ""),
            (".", ""),
            ("1.", ":x"),
            ("?", ":'q'"),
        ] {
            let n = 400_000;
            let s = unit.repeat(n) + tail + &"y".repeat(n);
            let toks = lex(&s);
            assert_eq!(join(&toks), s);
            assert!(toks.len() > n / 2);
        }
        let s = "?".repeat(200_000) + ":'" + &"q".repeat(200_000) + "'";
        assert_eq!(join(&lex(&s)), s);
    }

    // The remembered ends change no token.
    #[test]
    fn remembered_ends_agree_with_a_fresh_lex() {
        let parts = [
            "a", "A1", "1", ".", "?", ":", "!", "'", "'b'", "[", "]", "$", "é", " ", "(", "#REF!",
            "\"", "1.5e3", "\u{fffd}",
        ];
        let mut x = 7u64;
        for _ in 0..100_000 {
            let mut s = String::new();
            for _ in 0..12 {
                x = x
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                s += parts[(x >> 33) as usize % parts.len()];
            }
            for t in lex(&s) {
                let (kind, end) = next(&s, t.pos, &mut Seen::default());
                assert_eq!(
                    (kind, end),
                    (t.kind, t.pos + t.text.len() as i64),
                    "{s:?} at {}",
                    t.pos
                );
            }
        }
    }

    // Every fuzz seed lexes into tokens that join back, and none panics.
    #[test]
    fn survives_fuzz_seeds() {
        let root = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../internal/xlsx/formula/testdata/fuzz"
        );
        let mut seen = 0;
        for target in ["FuzzLex", "FuzzShift", "FuzzDisplay", "FuzzDropSheet"] {
            for f in std::fs::read_dir(format!("{root}/{target}")).unwrap() {
                let text = std::fs::read(f.unwrap().path()).unwrap();
                let s = String::from_utf8_lossy(&text);
                for s in s.lines().chain([&*s]) {
                    let toks = lex(s);
                    assert_eq!(join(&toks), s);
                    assert!(toks.iter().all(|t| !t.text.is_empty()));
                    for t in &toks {
                        split_qualified(t.text);
                    }
                    let there = rename(s, "S", "My Sheet");
                    rename(&there, "My Sheet", "S");
                    seen += 1;
                }
            }
        }
        assert!(seen > 0);
    }
}
