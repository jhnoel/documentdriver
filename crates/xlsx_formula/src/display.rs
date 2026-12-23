use crate::*;
use gostd::strings::equal_fold;
use std::borrow::Cow;
use std::collections::BTreeMap;

/// Display converts a formula as a workbook stores it (no leading "=") to
/// the form Excel shows the user. It is total: it never panics, and it
/// returns the input unchanged when the formula cannot be lexed cleanly
/// or does not validate (Validate).
///
/// The rewrites, all built on the tokens of Lex:
///
///   - The stored function prefixes "_xlfn._xlws.", "_xlfn." and "_xlws."
///     are stripped from function names, and "_xlpm." from LAMBDA and LET
///     parameter names, wherever those appear. Matching ignores case; the
///     rest of the name keeps its case.
///   - ANCHORARRAY with one reference argument becomes that reference
///     followed by the spill operator "#": "_xlfn.ANCHORARRAY(A1)" is
///     "A1#".
///   - SINGLE (stored as "_xlfn.SINGLE") with one argument becomes the
///     implicit-intersection operator "@" before the argument, which is
///     parenthesised unless it is already a self-contained operand: a
///     reference, a name, a function call, a structured reference, a
///     parenthesised expression or an array constant.
///   - A table reference's "#This Row" item is written "@":
///     "Tbl[[#This Row],[Col]]" is "Tbl[@Col]",
///     "[[#This Row],[Col 2]]" is "[@[Col 2]]" (the brackets stay when
///     the column name needs them), and "Tbl[#This Row]" is "Tbl[@]".
///
/// Everything else — strings, whitespace and case — is byte-identical.
/// Display is idempotent: Display(Display(s)) == Display(s).
pub fn display(stored: &str) -> Cow<'_, str> {
    display_with_counts(stored).0
}

/// displayWithCounts is Display that also reports how many times each
/// rewrite fired, for the corpus test.
pub(crate) fn display_with_counts(stored: &str) -> (Cow<'_, str>, BTreeMap<&'static str, i64>) {
    let toks = lex(stored);
    let mut depth = 0;
    for t in &toks {
        match t.kind {
            Kind::Invalid => return (Cow::Borrowed(stored), BTreeMap::new()),
            Kind::LParen => depth += 1,
            Kind::RParen => depth -= 1,
            _ => {}
        }
        // Validate refuses parentheses nested deeper than MaxDepth or closed
        // before they open, so such a formula is shown as stored: rendering
        // it first would recurse into its nested SINGLE calls.
        if !(0..=MAX_DEPTH).contains(&depth) {
            return (Cow::Borrowed(stored), BTreeMap::new());
        }
    }
    let mut d = Disp {
        toks: &toks,
        ..Default::default()
    };
    d.run();
    if !d.changed {
        return (Cow::Borrowed(stored), d.counts);
    }
    // A rewrite of a malformed formula can join tokens ("0_xlfn.E0" to
    // the number "0E0"): one that does not validate is shown as stored.
    // Only formulas a rewrite changed pay for the check.
    if validate_tokens(&toks).is_err() {
        return (Cow::Borrowed(stored), BTreeMap::new());
    }
    (Cow::Owned(d.b), d.counts)
}

/// functionPrefixes are the stored function-name prefixes Display strips,
/// longest first so "_xlfn._xlws." wins over "_xlfn." and "_xlws.".
pub(crate) static FUNCTION_PREFIXES: [&str; 3] = [PREFIX_WORKSHEET, PREFIX_FUTURE, "_xlws."];

/// stripFuncPrefix strips the stored function prefixes, ignoring case:
/// all of them, so that a repeated one ("_xlfn._xlfn.X", which no file
/// Excel wrote has) leaves nothing for a second Display to strip. A
/// prefix is kept when what follows it does not start a name
/// ("_xlfn.0X"): stripped, it would lex as other tokens.
pub(crate) fn strip_func_prefix(mut name: &str) -> &str {
    while let Some(stripped) = FUNCTION_PREFIXES.iter().find_map(|p| strip_fold(name, p)) {
        name = stripped;
    }
    name
}

/// strip_fold is name without prefix p, ignoring case, when what follows
/// starts a name.
fn strip_fold<'a>(name: &'a str, p: &str) -> Option<&'a str> {
    // p is ASCII, and as many bytes of name fold to it only when they are too.
    let head = name.as_bytes().get(..p.len())?;
    let rest = head
        .eq_ignore_ascii_case(p.as_bytes())
        .then(|| &name[p.len()..])?;
    starts_name(rest).then_some(rest)
}

/// stripParamPrefix strips the LAMBDA/LET parameter prefix, ignoring case,
/// repeated ones too (as stripFuncPrefix).
pub(crate) fn strip_param_prefix(mut name: &str) -> &str {
    while let Some(stripped) = strip_fold(name, PREFIX_PARAM) {
        name = stripped;
    }
    name
}

/// startsName reports whether s starts with a character a name may start
/// with.
pub(crate) fn starts_name(s: &str) -> bool {
    s.chars().next().is_some_and(is_name_start)
}

/// disp renders a token slice, rewriting as it goes. Its fields are all
/// set before use; changed reports whether any token differs from its
/// input text, and counts tallies the rewrites.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Disp<'t, 'a> {
    pub(crate) toks: &'t [Token<'a>],
    pub(crate) i: usize,
    pub(crate) b: String,
    pub(crate) changed: bool,
    pub(crate) counts: BTreeMap<&'static str, i64>,
}

impl<'a> Disp<'_, 'a> {
    /// count records one rewrite of kind key in d.counts, when present.
    pub(crate) fn count(&mut self, key: &'static str) {
        *self.counts.entry(key).or_default() += 1;
    }

    /// run renders the remaining tokens into d.b.
    pub(crate) fn run(&mut self) {
        while self.i < self.toks.len() {
            self.step();
        }
    }

    /// step renders one token (or one whole ANCHORARRAY/SINGLE call).
    pub(crate) fn step(&mut self) {
        let t = self.toks[self.i];
        match t.kind {
            Kind::Func => return self.func_tok(),
            Kind::Name => match split_qualified(t.text) {
                Some((pre, rest)) if strip_param_prefix(rest) != rest => {
                    self.changed = true;
                    self.count("param prefix");
                    self.b.push_str(&pre.text);
                    self.b.push_str(strip_param_prefix(rest));
                }
                _ => self.b.push_str(t.text),
            },
            Kind::StructRef => {
                let s = display_struct_ref(t.text);
                if s != t.text {
                    self.changed = true;
                    self.count("struct ref");
                }
                self.b.push_str(&s);
            }
            _ => self.b.push_str(t.text),
        }
        self.i += 1;
    }

    /// funcTok renders a function token, rewriting ANCHORARRAY and SINGLE
    /// calls of the right shape and stripping the stored prefix otherwise.
    pub(crate) fn func_tok(&mut self) {
        let t = self.toks[self.i];
        let Some((pre, rest)) = split_qualified(t.text) else {
            self.b.push_str(t.text);
            self.i += 1;
            return;
        };
        let base = strip_func_prefix(rest);
        let anchor = equal_fold(base, "ANCHORARRAY");
        if pre.text.is_empty()
            && (anchor || equal_fold(base, "SINGLE"))
            && self
                .toks
                .get(self.i + 1)
                .is_some_and(|t| t.kind == Kind::LParen)
            && let Ok(cl) = usize::try_from(closes_at(self.toks, self.i as i64 + 1))
        {
            let arg = &self.toks[self.i + 2..cl];
            if anchor && arg.len() == 1 && is_ref_arg(&arg[0]) {
                self.changed = true;
                self.count("anchorarray");
                self.b.push_str(arg[0].text);
                self.b.push('#');
                self.i = cl + 1;
                return;
            }
            if !anchor && single_arg(arg) {
                self.changed = true;
                self.count("single");
                let text = self.render_slice(arg);
                self.b.push('@');
                if self_contained(arg) {
                    self.b.push_str(&text);
                } else {
                    self.b.extend(["(", &text, ")"]);
                }
                self.i = cl + 1;
                return;
            }
        }
        if base != rest {
            self.changed = true;
            self.count("func prefix");
        }
        self.b.push_str(&pre.text);
        self.b.push_str(base);
        self.i += 1;
    }

    /// renderSlice renders a token slice on its own, sharing d.counts so the
    /// rewrites inside a SINGLE argument are tallied too.
    pub(crate) fn render_slice(&mut self, toks: &[Token<'a>]) -> String {
        let mut sub = Disp {
            toks,
            counts: std::mem::take(&mut self.counts),
            ..Default::default()
        };
        sub.run();
        self.counts = sub.counts;
        sub.b
    }
}

/// singleArg reports whether toks holds exactly one function argument: it
/// is not empty and has no top-level comma.
pub(crate) fn single_arg(toks: &[Token]) -> bool {
    let mut depth = 0;
    for t in toks {
        match t.kind {
            Kind::LParen | Kind::LBrace => depth += 1,
            Kind::RParen | Kind::RBrace => depth -= 1,
            Kind::Comma if depth == 0 => return false,
            _ => {}
        }
    }
    !toks.is_empty()
}

/// closesAt returns the index of the bracket matching the LParen or LBrace
/// at i, or -1. It counts only that bracket's kind.
pub(crate) fn closes_at(toks: &[Token], i: i64) -> i64 {
    let closing = match toks.get(i as usize).map(|t| t.kind) {
        Some(Kind::LParen) => Kind::RParen,
        Some(Kind::LBrace) => Kind::RBrace,
        _ => return -1,
    };
    let open = toks[i as usize].kind;
    let mut depth = 0;
    for (j, t) in toks.iter().enumerate().skip(i as usize) {
        if t.kind == open {
            depth += 1;
        } else if t.kind == closing {
            depth -= 1;
            if depth == 0 {
                return j as i64;
            }
        }
    }
    -1
}

/// selfContained reports whether the argument needs no parentheses after
/// "@": a single reference, name or structured reference, a function call,
/// a parenthesised expression or an array constant.
pub(crate) fn self_contained(toks: &[Token]) -> bool {
    let last = toks.len() as i64 - 1;
    match toks.first().map(|t| t.kind) {
        Some(Kind::Ref | Kind::Name | Kind::StructRef) => last == 0,
        Some(Kind::LParen | Kind::LBrace) => closes_at(toks, 0) == last,
        Some(Kind::Func) => last >= 1 && toks[1].kind == Kind::LParen && closes_at(toks, 1) == last,
        _ => false,
    }
}

/// isRefArg reports whether t is a reference token that ANCHORARRAY may
/// turn into "t#": a real reference, not #REF!.
pub(crate) fn is_ref_arg(t: &Token) -> bool {
    if t.kind != Kind::Ref {
        return false;
    }
    let Some((_, body)) = split_qualified(t.text) else {
        return false;
    };
    matches!(parse_ref_body(body), Some((_, false)))
}

/// displayStructRef rewrites a table reference's "#This Row" item to the
/// "@" display form.
pub(crate) fn display_struct_ref(text: &str) -> Cow<'_, str> {
    let Some(open) = text.find('[') else {
        return Cow::Borrowed(text);
    };
    let (table, spec) = text.split_at(open);

    // A lone "#This Row" item: "Tbl[#This Row]" -> "Tbl[@]".
    if equal_fold(spec, "[#This Row]") {
        return Cow::Owned(format!("{table}[@]"));
    }

    // "#This Row" as the first item of a multi-item specifier:
    // "Tbl[[#This Row],[Col]]" -> "Tbl[@Col]".
    const KW: &str = "[#This Row],";
    if index_fold(spec, KW) != 1 {
        return Cow::Borrowed(text);
    }
    // Excel's "space after comma" option stores "[#This Row], [Col]".
    let rest = spec[1 + KW.len()..].trim_start_matches(' ');
    let Some(inner) = rest.strip_suffix(']') else {
        return Cow::Borrowed(text);
    };
    if is_simple_column_item(inner) {
        return Cow::Owned(format!("{table}[@{}]", &inner[1..inner.len() - 1]));
    }
    Cow::Owned(format!("{table}[@{inner}]"))
}

/// isSimpleColumnItem reports whether inner is a single bracketed column
/// whose name needs no brackets after "@": "[Col]" is simple, "[Col 2]"
/// is not.
pub(crate) fn is_simple_column_item(inner: &str) -> bool {
    inner
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .is_some_and(simple_column_name)
}

/// simpleColumnName reports whether s is a bare defined-name-shaped
/// identifier (letters, digits, "_", "\", "." and "?").
pub(crate) fn simple_column_name(s: &str) -> bool {
    starts_name(s) && s.chars().skip(1).all(is_name_char)
}

/// indexFold returns the index of the first occurrence of sub in s,
/// ignoring case, or -1.
pub(crate) fn index_fold(s: &str, sub: &str) -> i64 {
    // sub is ASCII, and as many bytes of s fold to it only when they are too.
    s.as_bytes()
        .windows(sub.len())
        .position(|w| w.eq_ignore_ascii_case(sub.as_bytes()))
        .map_or(-1, |i| i as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Calls nested as deep as Validate follows are rewritten; one level
    /// more is shown as stored, and so is a formula whose closing
    /// parentheses come first, without rendering its calls.
    #[test]
    fn display_depth() {
        let nest = |n: usize| format!("{}A1{}", "SINGLE(".repeat(n), ")".repeat(n));
        let max = MAX_DEPTH as usize;
        assert_eq!(display(&nest(max)), "@".repeat(max) + "A1");
        // So deep that rendering the calls would overflow the stack.
        let deep = 200_000;
        for s in [
            nest(max + 1),
            format!("){}", nest(2)),
            ")".repeat(deep) + &nest(deep),
        ] {
            let (got, counts) = display_with_counts(&s);
            assert!(got == s && counts.is_empty(), "{s:.40}");
        }
    }

    #[test]
    fn display_forms() {
        for (s, want) in [
            // Function prefixes.
            ("SUM(A1:B2)", "SUM(A1:B2)"),
            ("_xlfn.XLOOKUP(A1)", "XLOOKUP(A1)"),
            ("_xlfn._xlws.SORT(A1:A3)", "SORT(A1:A3)"),
            ("_xlws.FOO(A1)", "FOO(A1)"),
            ("_XLFN.XLOOKUP(A1)", "XLOOKUP(A1)"),
            ("_xlfn.xlookup(A1)", "xlookup(A1)"),
            ("_xlfn.IF(_xlfn.CONCAT(A1),1,2)", "IF(CONCAT(A1),1,2)"),
            // LAMBDA/LET parameters.
            ("_xlfn.LET(_xlpm.x,1,_xlpm.x)", "LET(x,1,x)"),
            ("_xlpm.x+_xlpm.y", "x+y"),
            // ANCHORARRAY.
            ("_xlfn.ANCHORARRAY(A1)", "A1#"),
            ("ANCHORARRAY(A1)", "A1#"),
            ("_xlfn.ANCHORARRAY(A1:B2)", "A1:B2#"),
            ("_xlfn.ANCHORARRAY(Sheet1!A1)", "Sheet1!A1#"),
            (
                "_xlfn.ANCHORARRAY(OFFSET(G4,1,1))",
                "ANCHORARRAY(OFFSET(G4,1,1))",
            ),
            ("_xlfn.ANCHORARRAY(A1,B1)", "ANCHORARRAY(A1,B1)"),
            (
                "_xlfn.ANCHORARRAY(Sheet2!#REF!)",
                "ANCHORARRAY(Sheet2!#REF!)",
            ),
            // SINGLE.
            ("_xlfn.SINGLE(A1)", "@A1"),
            ("_xlfn.SINGLE($A$1)", "@$A$1"),
            ("_xlfn.SINGLE(Sheet1!A1)", "@Sheet1!A1"),
            ("_xlfn.SINGLE(Rate)", "@Rate"),
            ("_xlfn.SINGLE(A1:B2)", "@A1:B2"),
            ("_xlfn.SINGLE(SUM(A1:A3))", "@SUM(A1:A3)"),
            ("_xlfn.SINGLE((A1:B2))", "@(A1:B2)"),
            ("_xlfn.SINGLE(5)", "@(5)"),
            ("_xlfn.SINGLE(\"x\")", "@(\"x\")"),
            ("_xlfn.SINGLE(-F5:F7)", "@(-F5:F7)"),
            ("_xlfn.SINGLE(A1+B1)", "@(A1+B1)"),
            ("_xlfn.SINGLE(A1,B1)", "SINGLE(A1,B1)"),
            // Nesting.
            ("_xlfn._xlws.SORT(_xlfn.ANCHORARRAY(A1))", "SORT(A1#)"),
            ("_xlfn.SINGLE(_xlfn.ANCHORARRAY(A1))", "@A1#"),
            ("_xlfn.SINGLE((_xlfn.ANCHORARRAY(A1)))", "@(A1#)"),
            ("_xlfn.SINGLE(SUM(_xlfn.ANCHORARRAY(F5)))", "@SUM(F5#)"),
            (
                "_xlfn.SINGLE((_xlfn._xlws.SORT(_xlfn.ANCHORARRAY(F58))))",
                "@(SORT(F58#))",
            ),
            // Structured references.
            ("Tbl[[#This Row],[Col]]", "Tbl[@Col]"),
            ("[[#This Row],[Col 2]]", "[@[Col 2]]"),
            ("Tbl[[#This Row], [Amount]]", "Tbl[@Amount]"),
            ("Tbl[[#This Row], [Col 2]]", "Tbl[@[Col 2]]"),
            ("Tbl[#This Row]", "Tbl[@]"),
            ("Sales[[#This Row],[Qty]]*2", "Sales[@Qty]*2"),
            (
                "Tabelle1[[#This Row],[Belegdatum]]",
                "Tabelle1[@Belegdatum]",
            ),
            (
                "MyTable1[[#This Row],[This is the,second column]]",
                "MyTable1[@[This is the,second column]]",
            ),
            (
                "Tbl[[#This Row],[Field 2]:[Field 3]]",
                "Tbl[@[Field 2]:[Field 3]]",
            ),
            ("Tbl[[#this row],[Col]]", "Tbl[@Col]"),
            ("Tbl[#All]", "Tbl[#All]"),
            ("Tbl[[#Headers],[A]:[B]]", "Tbl[[#Headers],[A]:[B]]"),
            ("Größe[[#This Row],[Menge é]]", "Größe[@[Menge é]]"),
            // Strings and names hold their text.
            ("\"a _xlfn.b string\"", "\"a _xlfn.b string\""),
            ("\"x\"&_xlfn.XLOOKUP(A1)", "\"x\"&XLOOKUP(A1)"),
            ("'_xlfn.Sheet'!A1", "'_xlfn.Sheet'!A1"),
            ("_xlfn.FOO", "_xlfn.FOO"),
            ("'S'!_xlfn.XLOOKUP(A1)", "'S'!XLOOKUP(A1)"),
        ] {
            let got = display(s);
            assert_eq!(got, want, "display({s:?})");
            assert_eq!(display(&got), got, "display({s:?}) is not idempotent");
        }
    }

    /// Text the lexer cannot classify is returned unchanged, so a malformed
    /// formula is never mangled.
    #[test]
    fn lex_failure() {
        for s in [
            "\"open _xlfn.FOO",
            "[open",
            "'no bang'",
            "\u{FFFD}_xlfn.FOO",
        ] {
            assert_eq!(display(s), s);
        }
    }

    #[test]
    fn counts() {
        let (out, counts) = display_with_counts(
            "_xlfn.SINGLE(_xlfn.ANCHORARRAY(A1))+_xlfn.LET(_xlpm.x,1,Tbl[[#This Row],[Col]])+_xlfn.XLOOKUP(B1)",
        );
        assert_eq!(out, "@A1#+LET(x,1,Tbl[@Col])+XLOOKUP(B1)");
        let want = [
            ("anchorarray", 1),
            ("func prefix", 2),
            ("param prefix", 1),
            ("single", 1),
            ("struct ref", 1),
        ];
        assert_eq!(counts, BTreeMap::from(want));
    }

    /// The seeds of FuzzDisplay, and nesting past what Validate follows.
    #[test]
    fn idempotent_on_seeds() {
        for s in [
            "SINGLE(SI)NGLE(0)",
            "_Xlfn._Xlfn.0(0",
            "0_Xlfn.E0_Xlfn.A(",
            "_Xlfn.0ANCHORARRAY(A1)",
            "_xlfn.é(1)",
            "_xlfnéé(1)",
        ] {
            let out = display(s);
            assert_eq!(display(&out), out, "{s:?}");
        }
        for depth in [MAX_DEPTH as usize, 1_000_000] {
            let s = "SINGLE(".repeat(depth) + "A1" + &")".repeat(depth);
            let want = if depth == MAX_DEPTH as usize {
                "@".repeat(depth) + "A1"
            } else {
                s.clone()
            };
            assert!(display(&s) == want, "depth {depth}");
        }
    }
}
