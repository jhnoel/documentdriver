/// Kind is the class of a token.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Kind {
    #[default]
    Invalid = 0,
    Space = 1,
    Number = 2,
    String = 3,
    Ref = 4,
    Func = 5,
    Op = 6,
    Comma = 7,
    Semicolon = 8,
    LParen = 9,
    RParen = 10,
}

impl Kind {
    /// String names the kind.
    pub fn string(self) -> String {
        match self {
            Kind::Invalid => "invalid",
            Kind::Space => "space",
            Kind::Number => "num",
            Kind::String => "string",
            Kind::Ref => "ref",
            Kind::Func => "func",
            Kind::Op => "op",
            Kind::Comma => ",",
            Kind::Semicolon => ";",
            Kind::LParen => "(",
            Kind::RParen => ")",
        }
        .to_string()
    }
}

/// Token is one lexed token: its kind, its text (a substring of the
/// input, never a copy) and the byte offset where it starts.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Token<'a> {
    pub kind: Kind,
    pub text: &'a str,
    pub pos: i64,
}

/// Lex splits a stored formula into tokens. It never fails and never
/// panics: text it cannot classify becomes an Invalid token, and the
/// token texts always concatenate back to s. It is a single forward
/// pass with no recursion, allocating the token slice in proportion to
/// the input and copying no token text.
pub fn lex(s: &str) -> Vec<Token<'_>> {
    let mut toks = Vec::with_capacity(s.len() / 3 + 1);
    let mut i = 0;
    while i < s.len() {
        let (kind, end) = next(s, i);
        toks.push(Token {
            kind,
            text: &s[i..end],
            pos: i as i64,
        });
        i = end;
    }
    toks
}

/// Join concatenates the token texts: for the tokens of Lex(s) it is s.
/// It sizes its buffer from the last token's end, which for Lex tokens
/// is the input length; for other tokens that is only a size hint.
pub fn join(toks: &[Token]) -> String {
    toks.iter().map(|t| t.text).collect()
}

impl<'a> Token<'a> {
    /// NumberValue returns the value and unit of a Number token: the value
    /// is the numeric part parsed as a finite float64 and the unit is the
    /// letter suffix after it ("" for a plain number), so 1IN gives 1 and
    /// "IN", 0.5DL gives 0.5 and "DL" and 1E-4 gives 0.0001 and "". ok is
    /// false for a token that is not a Number and for a number that does
    /// not parse to a finite value (1E400 overflows). The unit is not
    /// validated here: the closed unit list is the later layers' decision.
    pub fn number_value(&self) -> Option<(f64, &'a str)> {
        if self.kind != Kind::Number {
            return None;
        }
        let (num, unit) = self
            .text
            .split_at(vsdx_units::core_end(self.text, 0) as usize);
        let v = gostd::strconv::parse_float(num, 64)
            .ok()
            .filter(|v| v.is_finite())?;
        Some((v, unit))
    }
}

/// next classifies the token at s[i:] and returns its kind and end,
/// which is always past i.
pub(crate) fn next(s: &str, i: usize) -> (Kind, usize) {
    let b = s.as_bytes();
    let after = b.get(i + 1);
    match b[i] {
        b' ' | b'\t' | b'\r' | b'\n' => (Kind::Space, run_end(b, i, is_space)),
        b'"' => lex_string(b, i),
        b'(' => (Kind::LParen, i + 1),
        b')' => (Kind::RParen, i + 1),
        b',' => (Kind::Comma, i + 1),
        b';' => (Kind::Semicolon, i + 1),
        b'+' | b'-' | b'*' | b'/' | b'^' | b'&' | b'=' | b'%' => (Kind::Op, i + 1),
        b'<' if matches!(after, Some(b'=' | b'>')) => (Kind::Op, i + 2),
        b'>' if after == Some(&b'=') => (Kind::Op, i + 2),
        b'<' | b'>' => (Kind::Op, i + 1),
        b'.' if after.is_some_and(u8::is_ascii_digit) => (Kind::Number, number_end(s, i)),
        c if c.is_ascii_digit() => (Kind::Number, number_end(s, i)),
        c if is_name_start(c) => name_token(b, i),
        // Every byte of a multi-byte character starts a name, so this
        // is one ASCII character.
        _ => (Kind::Invalid, i + 1),
    }
}

/// runEnd returns the end of the bytes of b from i on that is accepts.
fn run_end(b: &[u8], i: usize, is: fn(u8) -> bool) -> usize {
    i + b[i..].iter().take_while(|&&c| is(c)).count()
}

/// lexString returns the kind and end of the string literal at s[i:]:
/// String past the closing quote, or Invalid to the end of s when the
/// string is unterminated. A doubled quote ("") is an escaped quote and
/// does not close.
pub(crate) fn lex_string(s: &[u8], i: usize) -> (Kind, usize) {
    let mut j = i + 1;
    while j < s.len() {
        if s[j] == b'"' {
            if s.get(j + 1) != Some(&b'"') {
                return (Kind::String, j + 1);
            }
            j += 1;
        }
        j += 1;
    }
    (Kind::Invalid, s.len())
}

/// nameToken returns the kind and end of the name starting at s[i:]: a
/// Func when a single name is immediately followed by "(", otherwise a
/// Ref, including a reference with a Sheet.N! or Name! prefix.
pub(crate) fn name_token(s: &[u8], i: usize) -> (Kind, usize) {
    let first = name_end(s, i);
    if let Some(rest) = ref_prefix(s, first) {
        if s.get(rest).is_some_and(|&c| is_name_start(c)) {
            return (Kind::Ref, ref_end(s, rest));
        }
        return (Kind::Ref, rest);
    }
    let end = ref_end(s, i);
    if end == first && s.get(end) == Some(&b'(') {
        return (Kind::Func, end);
    }
    (Kind::Ref, end)
}

/// refPrefix returns the index just past a reference prefix ending at
/// the first name's end j, and whether there is one: Name! or
/// Sheet.5! (a name, a dot, digits, "!").
pub(crate) fn ref_prefix(s: &[u8], j: usize) -> Option<usize> {
    match s.get(j) {
        Some(b'!') => Some(j + 1),
        Some(b'.') => {
            let k = run_end(s, j + 1, is_digit);
            (k > j + 1 && s.get(k) == Some(&b'!')).then_some(k + 1)
        }
        _ => None,
    }
}

/// refEnd returns the end of the reference at s[i:], whose first name
/// starts at i: dot-separated names where each name may carry a
/// [digits] index, as Char.Size[2] and Controls.Row_1.Y. A dot or
/// bracket that does not continue the reference is left for the next
/// token, so the scan stays lossless on malformed references.
pub(crate) fn ref_end(s: &[u8], i: usize) -> usize {
    let mut j = bracket_end(s, name_end(s, i));
    while s.get(j) == Some(&b'.') && s.get(j + 1).is_some_and(|&c| is_name_start(c)) {
        j = bracket_end(s, name_end(s, j + 1));
    }
    j
}

/// nameEnd returns the end of the name starting at s[i:].
pub(crate) fn name_end(s: &[u8], i: usize) -> usize {
    run_end(s, i, is_name_char)
}

/// bracketEnd returns the end of a [digits] index at s[j:], or j when
/// there is none.
pub(crate) fn bracket_end(s: &[u8], j: usize) -> usize {
    if s.get(j) != Some(&b'[') {
        return j;
    }
    let k = run_end(s, j + 1, is_digit);
    if k > j + 1 && s.get(k) == Some(&b']') {
        k + 1
    } else {
        j
    }
}

/// numberEnd returns the end of the number at s[i:], unit included.
pub(crate) fn number_end(s: &str, i: usize) -> usize {
    let j = vsdx_units::core_end(s, i as i64) as usize;
    run_end(s.as_bytes(), j, |c| c.is_ascii_alphabetic())
}

/// isSpace reports whether c is a space, tab, carriage return or line
/// feed.
pub(crate) fn is_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\r' | b'\n')
}

/// isDigit reports whether c is an ASCII digit.
fn is_digit(c: u8) -> bool {
    c.is_ascii_digit()
}

/// isNameStart reports whether c can start a name: an ASCII letter, "_"
/// (function names such as _WALKGLUE start with it), or a byte of a
/// multi-byte character, so non-ASCII names tokenize as one reference.
pub(crate) fn is_name_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_' || c >= 0x80
}

/// isNameChar reports whether c can continue a name.
pub(crate) fn is_name_char(c: u8) -> bool {
    is_name_start(c) || c.is_ascii_digit()
}

#[cfg(test)]
mod tests {
    use super::*;
    use Kind::*;

    /// Token kinds and texts, and that the texts join back to the input.
    #[test]
    fn lexes_formulas() {
        let rows: &[(&str, &[(Kind, &str)])] = &[
            (
                "Width*0.5 ",
                &[(Ref, "Width"), (Op, "*"), (Number, "0.5"), (Space, " ")],
            ),
            (
                "GUARD(Sheet.5!Width*0.25)",
                &[
                    (Func, "GUARD"),
                    (LParen, "("),
                    (Ref, "Sheet.5!Width"),
                    (Op, "*"),
                    (Number, "0.25"),
                    (RParen, ")"),
                ],
            ),
            ("\"a\"\"b\"", &[(String, "\"a\"\"b\"")]),
            ("\"abc", &[(Invalid, "\"abc")]),
            ("\"a\"\"", &[(Invalid, "\"a\"\"")]),
            ("Char.Size[2]", &[(Ref, "Char.Size[2]")]),
            ("Char.Size[", &[(Ref, "Char.Size"), (Invalid, "[")]),
            (
                "Sheet.5!Actions.Start.Checked",
                &[(Ref, "Sheet.5!Actions.Start.Checked")],
            ),
            ("Sheet.5!", &[(Ref, "Sheet.5!")]),
            ("Größe!Höhe", &[(Ref, "Größe!Höhe")]),
            ("No Formula", &[(Ref, "No"), (Space, " "), (Ref, "Formula")]),
            ("1 IN", &[(Number, "1"), (Space, " "), (Ref, "IN")]),
            (".5", &[(Number, ".5")]),
            (".", &[(Invalid, ".")]),
            (
                "A*-2.4E-4",
                &[(Ref, "A"), (Op, "*"), (Op, "-"), (Number, "2.4E-4")],
            ),
            ("1é", &[(Number, "1"), (Ref, "é")]),
            ("100%", &[(Number, "100"), (Op, "%")]),
            (
                "A<>B<=C>=D<E>F",
                &[
                    (Ref, "A"),
                    (Op, "<>"),
                    (Ref, "B"),
                    (Op, "<="),
                    (Ref, "C"),
                    (Op, ">="),
                    (Ref, "D"),
                    (Op, "<"),
                    (Ref, "E"),
                    (Op, ">"),
                    (Ref, "F"),
                ],
            ),
            ("A;B", &[(Ref, "A"), (Semicolon, ";"), (Ref, "B")]),
            (
                "F(1)!User.V",
                &[
                    (Func, "F"),
                    (LParen, "("),
                    (Number, "1"),
                    (RParen, ")"),
                    (Invalid, "!"),
                    (Ref, "User.V"),
                ],
            ),
            ("", &[]),
        ];
        for (s, want) in rows {
            let toks = lex(s);
            assert_eq!(
                toks.iter().map(|t| (t.kind, t.text)).collect::<Vec<_>>(),
                *want,
                "{s}"
            );
            assert_eq!(join(&toks), *s);
            assert!(toks.iter().all(|t| s[t.pos as usize..].starts_with(t.text)));
        }
    }

    /// The value and unit of a Number token.
    #[test]
    fn reads_number_tokens() {
        let value = |text| {
            Token {
                kind: Number,
                text,
                pos: 0,
            }
            .number_value()
        };
        for (s, want) in [
            ("1IN", Some((1.0, "IN"))),
            ("25.4MM", Some((25.4, "MM"))),
            ("1E-4", Some((0.0001, ""))),
            ("1.", Some((1.0, ""))),
            ("1XX", Some((1.0, "XX"))),
            ("1E400", None),
            ("", None),
        ] {
            assert_eq!(value(s), want, "{s}");
        }
        assert_eq!(lex("Width")[0].number_value(), None);
    }
}
