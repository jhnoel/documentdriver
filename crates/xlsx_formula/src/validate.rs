use crate::*;
use gostd::fmt::q;
use gostd::strings::equal_fold;
use std::borrow::Cow;

/// MaxDepth bounds the nesting of parentheses and function calls Validate
/// follows. Excel's own limit is 64 nested functions; this one is higher so
/// that it only bounds the recursion, and a formula past it is refused with
/// a reason.
pub const MAX_DEPTH: i64 = 256;

/// Refusal is why a formula was refused, or why a rewrite cannot be done:
/// a byte offset into the formula and a sentence. It carries no contract
/// error code or path; the caller maps it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Refusal {
    pub pos: i64,
    pub reason: String,
}

impl gostd::ErrorValue for Refusal {
    fn message(&self) -> String {
        format!("at {}: {}", self.pos, self.reason)
    }
}

impl From<Refusal> for gostd::Error {
    fn from(r: Refusal) -> Self {
        gostd::Error::of(r)
    }
}

/// refuse returns a Refusal at pos with the formatted reason.
pub(crate) fn refuse(pos: i64, msg: impl Into<String>) -> Refusal {
    Refusal {
        pos,
        reason: msg.into(),
    }
}

/// Validate checks that src is a well-formed stored formula: operands and
/// operators alternate (a space between two operands is the intersection
/// operator), brackets balance, function arguments and array constants are
/// well formed, references are inside the grid, and table references are
/// bracketed specifiers. It refuses the display forms "#" and "@", which a
/// file stores as ANCHORARRAY and _xlfn.SINGLE. It does not check function
/// names, argument counts or types. The error is a *Refusal.
pub fn validate(src: &str) -> gostd::Result<()> {
    validate_tokens(&lex(src))
}

/// ValidateTokens is Validate of tokens Lex returned.
pub fn validate_tokens(toks: &[Token]) -> gostd::Result<()> {
    let mut p = Parser {
        toks,
        i: 0,
        refish: false,
    };
    p.skip_space();
    if p.done() {
        return Err(refuse(p.pos(), "empty formula").into());
    }
    p.expr(0, true)?;
    p.skip_space();
    if !p.done() {
        return Err(p.unexpected().into());
    }
    Ok(())
}

/// Parser checks the tokens of one formula from left to right.
pub(crate) struct Parser<'t, 'a> {
    pub(crate) toks: &'t [Token<'a>],
    pub(crate) i: usize,
    /// refish says the last operand parsed can be a reference (a
    /// reference, name, table reference, call or parenthesised
    /// expression): only those take the intersection operator.
    pub(crate) refish: bool,
}

/// refishStart reports whether a token can begin an operand that may be a
/// reference.
pub(crate) fn refish_start(k: Kind) -> bool {
    matches!(
        k,
        Kind::Ref | Kind::Name | Kind::StructRef | Kind::Func | Kind::LParen
    )
}

impl<'a> Parser<'_, 'a> {
    /// done reports whether the parser has consumed every token.
    pub(crate) fn done(&self) -> bool {
        self.i >= self.toks.len()
    }

    /// cur returns the current token; the caller must ensure the parser is not done.
    pub(crate) fn cur(&self) -> Token<'a> {
        self.toks[self.i]
    }

    /// pos returns the current token's offset, or the end of the final token.
    pub(crate) fn pos(&self) -> i64 {
        if self.done() {
            return self.toks.last().map_or(0, |t| t.pos + t.text.len() as i64);
        }
        self.cur().pos
    }

    /// skipSpace skips Space tokens and reports whether there were any.
    pub(crate) fn skip_space(&mut self) -> bool {
        let n = self.i;
        while !self.done() && self.cur().kind == Kind::Space {
            self.i += 1;
        }
        self.i > n
    }

    /// unexpected returns a refusal for a token that cannot appear here, or the end of formula.
    pub(crate) fn unexpected(&self) -> Refusal {
        if self.done() {
            return refuse(self.pos(), "unexpected end of formula");
        }
        let t = self.cur();
        match t.kind {
            Kind::Invalid => invalid_reason(&t),
            Kind::Hash => refuse(
                t.pos,
                r##"display form "#": a stored formula writes the spill operator as ANCHORARRAY"##,
            ),
            Kind::At => refuse(
                t.pos,
                r#"display form "@": a stored formula writes implicit intersection as _xlfn.SINGLE"#,
            ),
            _ => refuse(
                t.pos,
                format!("unexpected {} {}", t.kind.string(), q(t.text)),
            ),
        }
    }
}

/// invalidReason returns a refusal explaining an Invalid token's malformed text.
pub(crate) fn invalid_reason(t: &Token) -> Refusal {
    let reason = match t.text.as_bytes().first() {
        Some(b'"') => "unterminated string".to_string(),
        Some(b'\'') => format!(
            "quoted sheet name {} not followed by a reference",
            q(t.text)
        ),
        Some(b'[') => format!("unbalanced bracket in {}", q(t.text)),
        _ => format!("unexpected {}", q(t.text)),
    };
    refuse(t.pos, reason)
}

/// startsOperand reports whether a token can begin an operand.
pub(crate) fn starts_operand(k: Kind) -> bool {
    use Kind::*;
    matches!(
        k,
        Number | String | Bool | Error | Ref | Name | Func | StructRef | LParen | LBrace
    )
}

impl<'a> Parser<'_, 'a> {
    /// expr parses operands joined by binary operators. commaIsUnion is true
    /// at the top level and inside plain parentheses, where "," is the union
    /// operator; inside a call it separates arguments and ends the expression.
    pub(crate) fn expr(&mut self, depth: i64, comma_is_union: bool) -> Result<(), Refusal> {
        loop {
            self.operand(depth)?;
            let mut spaced = self.skip_space();
            while !self.done() && self.cur().kind == Kind::Op && self.cur().text == "%" {
                self.i += 1;
                self.refish = false;
                spaced = self.skip_space();
            }
            if self.done() {
                return Ok(());
            }
            let t = self.cur();
            match t.kind {
                Kind::Op => self.i += 1,
                Kind::Comma if comma_is_union => self.i += 1,
                // Intersection: the space is the operator.
                k if spaced && self.refish && refish_start(k) => {}
                Kind::Hash | Kind::At | Kind::Invalid => return Err(self.unexpected()),
                k if starts_operand(k) => {
                    return Err(refuse(
                        t.pos,
                        format!("missing operator before {}", q(t.text)),
                    ));
                }
                _ => return Ok(()),
            }
        }
    }

    /// operand parses prefix signs and one primary.
    pub(crate) fn operand(&mut self, depth: i64) -> Result<(), Refusal> {
        loop {
            self.skip_space();
            if self.done() {
                return Err(refuse(self.pos(), "expected an operand at end of formula"));
            }
            let t = self.cur();
            if t.kind != Kind::Op || t.text != "-" && t.text != "+" {
                break;
            }
            self.i += 1;
        }
        let t = self.cur();
        match t.kind {
            Kind::Number | Kind::String | Kind::Bool | Kind::Error | Kind::Name => {
                check_qualified(&t)?;
                self.i += 1;
            }
            Kind::Ref => {
                check_ref(&t)?;
                self.i += 1;
            }
            Kind::StructRef => {
                check_struct_ref(&t)?;
                self.i += 1;
            }
            Kind::Func => {
                check_qualified(&t)?;
                self.call(depth)?;
            }
            Kind::LParen => {
                if depth >= MAX_DEPTH {
                    return Err(refuse(t.pos, format!("nesting deeper than {MAX_DEPTH}")));
                }
                self.i += 1;
                self.expr(depth + 1, true)?;
                self.skip_space();
                if self.done() || self.cur().kind != Kind::RParen {
                    return Err(refuse(self.pos(), r#"missing ")""#));
                }
                self.i += 1;
            }
            Kind::LBrace => self.array()?,
            Kind::Op | Kind::Comma | Kind::Semicolon | Kind::RParen | Kind::RBrace => {
                return Err(refuse(
                    t.pos,
                    format!("expected an operand before {}", q(t.text)),
                ));
            }
            _ => return Err(self.unexpected()),
        }
        // Set after the primary: a call or parentheses parse operands of
        // their own.
        self.refish = refish_start(t.kind);
        Ok(())
    }

    /// call parses a function name, "(" and its arguments, any of which may be
    /// empty (IF(A1,,1)).
    pub(crate) fn call(&mut self, depth: i64) -> Result<(), Refusal> {
        let name = self.cur();
        if depth >= MAX_DEPTH {
            return Err(refuse(name.pos, format!("nesting deeper than {MAX_DEPTH}")));
        }
        self.i += 1;
        if self.done() || self.cur().kind != Kind::LParen {
            return Err(refuse(
                self.pos(),
                format!(r#"function {} without "(""#, q(name.text)),
            ));
        }
        self.i += 1;
        self.skip_space();
        if !self.done() && self.cur().kind == Kind::RParen {
            self.i += 1;
            return Ok(());
        }
        let missing = |p: &Self| {
            refuse(
                p.pos(),
                format!(r#"missing ")" after the arguments of {}"#, name.text),
            )
        };
        loop {
            self.skip_space();
            if self.done() {
                return Err(missing(self));
            }
            if !matches!(self.cur().kind, Kind::Comma | Kind::RParen) {
                self.expr(depth + 1, false)?;
                self.skip_space();
            }
            if self.done() {
                return Err(missing(self));
            }
            match self.cur().kind {
                Kind::Comma => self.i += 1,
                Kind::RParen => {
                    self.i += 1;
                    return Ok(());
                }
                _ => return Err(self.unexpected()),
            }
        }
    }

    /// array parses an array constant: rows of constants of equal length.
    pub(crate) fn array(&mut self) -> Result<(), Refusal> {
        let open = self.cur();
        self.i += 1;
        let (mut cols, mut row_cols) = (None, 0);
        loop {
            self.skip_space();
            while !self.done()
                && self.cur().kind == Kind::Op
                && matches!(self.cur().text, "-" | "+")
            {
                self.i += 1;
                self.skip_space();
            }
            if self.done() {
                return Err(refuse(open.pos, "unterminated array constant"));
            }
            let t = self.cur();
            if !matches!(
                t.kind,
                Kind::Number | Kind::String | Kind::Bool | Kind::Error
            ) {
                return Err(refuse(
                    t.pos,
                    format!("array constant element {} is not a constant", q(t.text)),
                ));
            }
            self.i += 1;
            row_cols += 1;
            self.skip_space();
            if self.done() {
                return Err(refuse(open.pos, "unterminated array constant"));
            }
            let t = self.cur();
            match t.kind {
                Kind::Comma => self.i += 1,
                Kind::Semicolon | Kind::RBrace => {
                    if cols.is_some_and(|cols| cols != row_cols) {
                        return Err(refuse(t.pos, "array constant rows differ in length"));
                    }
                    (cols, row_cols) = (Some(row_cols), 0);
                    self.i += 1;
                    if t.kind == Kind::RBrace {
                        return Ok(());
                    }
                }
                _ => {
                    return Err(refuse(
                        t.pos,
                        format!("unexpected {} in an array constant", q(t.text)),
                    ));
                }
            }
        }
    }
}

/// checkQualified checks the prefix of a Name or Func token.
pub(crate) fn check_qualified(t: &Token) -> Result<(), Refusal> {
    if matches!(t.kind, Kind::Name | Kind::Func) && split_qualified(t.text).is_none() {
        return Err(refuse(t.pos, format!("malformed prefix in {}", q(t.text))));
    }
    Ok(())
}

/// checkRef returns a refusal when a Ref token's prefix or reference body is malformed.
pub(crate) fn check_ref(t: &Token) -> Result<(), Refusal> {
    let Some((pre, body)) = split_qualified(t.text) else {
        return Err(refuse(t.pos, format!("malformed prefix in {}", q(t.text))));
    };
    match parse_ref_body(body) {
        Some((_, is_err)) if !is_err || !pre.text.is_empty() => Ok(()),
        _ => Err(refuse(t.pos, format!("malformed reference {}", q(t.text)))),
    }
}

/// structKeywords are the special items of a table reference (ECMA-376
/// Part 1 §18.17.6.2, intra-table-reference keywords).
pub(crate) static STRUCT_KEYWORDS: [&str; 5] =
    ["#All", "#Data", "#Headers", "#Totals", "#This Row"];

/// checkStructRef checks a table reference's bracketed specifier: empty, a
/// column or keyword, or bracketed items joined by "," or ":".
pub(crate) fn check_struct_ref(t: &Token) -> Result<(), Refusal> {
    let start = t.text.find('[').map_or(0, |i| i + 1);
    let inner = t.text[start..].strip_suffix(']').unwrap_or_default();
    let pos = t.pos + start as i64;
    if !unescaped_only(inner).contains('[') {
        return check_struct_item(inner, pos);
    }
    let mut i = 0;
    let mut expect_item = true;
    while let Some(&c) = inner.as_bytes().get(i) {
        match c {
            b' ' => i += 1,
            b'[' if expect_item => {
                let e = bracket_end(inner, i as i64);
                if e < 0 {
                    return Err(refuse(
                        pos + i as i64,
                        format!("unbalanced bracket in {}", q(t.text)),
                    ));
                }
                check_struct_item(&inner[i + 1..e as usize - 1], pos + i as i64 + 1)?;
                i = e as usize;
                expect_item = false;
            }
            b',' | b':' if !expect_item => {
                i += 1;
                expect_item = true;
            }
            _ => {
                let c = q(&(c as char).to_string());
                return Err(refuse(
                    pos + i as i64,
                    format!("unexpected {c} in table reference {}", q(t.text)),
                ));
            }
        }
    }
    if expect_item {
        return Err(refuse(
            pos + inner.len() as i64,
            format!("table reference {} ends without an item", q(t.text)),
        ));
    }
    Ok(())
}

/// checkStructItem checks one item: a keyword or a column name with "'"
/// escapes and no bare brackets.
pub(crate) fn check_struct_item(item: &str, pos: i64) -> Result<(), Refusal> {
    if item.starts_with('#') {
        if STRUCT_KEYWORDS.iter().any(|k| equal_fold(item, k)) {
            return Ok(());
        }
        return Err(refuse(pos, format!("unknown table keyword {}", q(item))));
    }
    if item.starts_with('@') {
        return Err(refuse(
            pos,
            r#"display form "@": a stored table reference writes [#This Row]"#,
        ));
    }
    if unescaped_only(item).contains(['[', ']']) {
        return Err(refuse(
            pos,
            format!("unescaped bracket in table column {}", q(item)),
        ));
    }
    Ok(())
}

/// unescapedOnly drops every "'"-escaped character pair, leaving the text
/// a bracket check reads.
pub(crate) fn unescaped_only(s: &str) -> Cow<'_, str> {
    if !s.contains('\'') {
        return Cow::Borrowed(s);
    }
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\'' {
            chars.next();
        } else {
            out.push(c);
        }
    }
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reason(s: &str) -> Option<String> {
        validate(s)
            .err()
            .map(|e| e.downcast_ref::<Refusal>().expect(s).reason.clone())
    }

    #[test]
    fn accepts() {
        for s in [
            "1",
            " SUM( A1 , B2 ) ",
            "-2^-2%",
            "IF(A1,,B1)",
            "F()",
            "F(,)",
            "A1:B2 B1:C3",
            "(A1,B1)",
            "Sheet1!$A$1:$B$2,Sheet1!$D$1",
            "SUM((A1,B1))",
            "{1,2;3,4}",
            "{-1;\"x\";TRUE;#N/A}",
            "A1:OFFSET(A1,1,1)",
            "'My Sheet'!A1&\"x\"",
            "Sales[[#This Row],[Qty]]*2",
            "T[]",
            "T[#All]",
            "T[[#Headers],[A]:[B]]",
            "_xlfn.SINGLE(A1:A3)",
            "_xlfn.ANCHORARRAY(A1)",
            "[1]Sheet1!A1+[1]!Rate",
            "Sheet2!#REF!",
            "#REF!",
            "A1=B1",
            "A1<>B1",
            "1E+5*.5",
            "\"a\"\"b\"",
            "_xlfn.LET(_xlpm.x,1,_xlpm.x+1)",
            "A1\n+B1",
            "TRUE",
            "Sheet1:Sheet3!A1",
            "!A1",
            "T['é]",
            "T[[a'[é],[b]]",
        ] {
            assert_eq!(reason(s), None, "{s:?}");
        }
    }

    #[test]
    fn refuses() {
        for (s, want) in [
            ("", "empty formula"),
            ("   ", "empty formula"),
            ("=A1", "expected an operand"),
            ("A1 +", "end of formula"),
            ("SUM(A1", "missing"),
            ("(A1", "missing"),
            ("A1)", "unexpected"),
            ("A1 B1 C1 (", "end of formula"),
            ("1 2", ""),
            ("A1B1(", ""),
            ("\"abc", "unterminated string"),
            ("'x'", "quoted sheet name"),
            ("{1,2;3}", "differ in length"),
            ("{1,,3}", "not a constant"),
            ("{A1}", "not a constant"),
            ("{}", "not a constant"),
            ("A1#", "display form"),
            ("@A1", "display form"),
            ("T[@Qty]", "display form"),
            ("T[#Bogus]", "unknown table keyword"),
            ("T[[A],]", "ends without an item"),
            ("1 % 2", ""),
            ("A1++", "end of formula"),
            ("SUM(1,2))", "unexpected"),
            ("Sheet1!", ""),
            ("*1", "expected an operand"),
            ("T[[A]é]", "unexpected \"Ã\" in table reference \"T[[A]é]\""),
        ] {
            let got = reason(s).unwrap_or_else(|| panic!("{s:?} accepted"));
            assert!(
                got.contains(want),
                "{s:?}: reason {got:?}, want it to contain {want:?}"
            );
        }
        assert_eq!(
            validate("SUM(A1").unwrap_err().to_string(),
            r#"at 6: missing ")" after the arguments of SUM"#
        );
    }

    /// Deep nesting is refused with a reason and bounded recursion, for
    /// parentheses and calls alike; nesting up to the limit is accepted.
    #[test]
    fn depth() {
        let nest = |open: &str, n: usize| open.repeat(n) + "1" + &")".repeat(n);
        assert_eq!(reason(&nest("(", MAX_DEPTH as usize)), None);
        assert_eq!(reason(&nest("F(", MAX_DEPTH as usize)), None);
        for s in [
            nest("(", 1_000_000),
            nest("F(", 1_000_000),
            nest("(", MAX_DEPTH as usize + 1),
        ] {
            assert!(reason(&s).unwrap().contains("nesting deeper"));
        }
        assert_eq!(reason(&("-".repeat(1_000_000) + "1")), None);
    }
}
