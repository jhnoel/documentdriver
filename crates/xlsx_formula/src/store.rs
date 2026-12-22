use crate::*;
use gostd::fmt::q;
use gostd::{Error, Result, strings};

/// Store converts a formula as Excel shows it and a plan writes it (no
/// leading "=") to the form a workbook stores (chunk K4a, this file: the
/// prefixes and Spills; StoreAt, store_at.go, chunk K4b, does "@" and
/// "[#This Row]" and Store calls it last). It is Display's inverse on
/// what Display produces, and like Display it rewrites only tokens and
/// copies every other byte:
///
///   - a function the corpus table knows with a stored prefix
///     (LookupFunction: Prefix PrefixFuture or PrefixWorksheet) gets it,
///     whatever case it is written in; a name already prefixed keeps its
///     prefix. Functions the table does not know are written as given
///     (an open question: Microsoft's published list of future functions
///     is not in the table yet).
///   - LAMBDA and LET parameter names get PrefixParam.
///   - the implicit-intersection operator "@" before an operand becomes
///     _xlfn.SINGLE(operand); "@" inside a structured reference
///     ("Tbl[@Col]", "[@[Col 2]]", "Tbl[@]") becomes "[#This Row]"
///     ("Tbl[[#This Row],[Col]]").
///   - the spill operator "A1#" is refused: it reads a dynamic array,
///     which v1 does not write (decision 8).
///
/// The result lexes and is Validate's input; Display(Store(s)) == s for
/// every s Store accepts that Display could have produced. The error is a
/// *Refusal (a formula that does not lex cleanly, a spill operator).
pub fn store(display: &str) -> Result<String> {
    let toks = lex(display);
    let mut stack = Vec::new();
    for t in &toks {
        match t.kind {
            Kind::Invalid => return Err(Error::of(invalid_reason(t))),
            Kind::Hash => return Err(Error::of(refuse(t.pos, "spill operator is not supported"))),
            Kind::LParen => stack.push(Kind::RParen),
            Kind::LBrace => stack.push(Kind::RBrace),
            Kind::RParen | Kind::RBrace if stack.pop() != Some(t.kind) => {
                return Err(Error::of(refuse(
                    t.pos,
                    format!("unmatched bracket {}", q(t.text)),
                )));
            }
            _ => {}
        }
    }
    if !stack.is_empty() {
        return Err(Error::of(refuse(display.len() as i64, "unclosed bracket")));
    }
    let bindings = param_bindings(&toks);
    let mut b = String::with_capacity(display.len());
    for (i, t) in toks.iter().enumerate() {
        match (t.kind, split_qualified(t.text)) {
            (Kind::Func, Some((pre, rest)))
                if split_prefix(rest).0.is_empty() && strip_func_prefix(rest) == rest =>
            {
                if let Some(f) = lookup_function(rest) {
                    b.push_str(&pre.text);
                    b.push_str(f.prefix);
                    b.push_str(rest);
                    continue;
                }
            }
            (Kind::Name, Some((pre, rest)))
                if pre.text.is_empty() && split_prefix(rest).0.is_empty() =>
            {
                let bound =
                    |p: &Binding| i >= p.start && i < p.end && strings::equal_fold(rest, p.name);
                if bindings.iter().any(bound) {
                    b.push_str(PREFIX_PARAM);
                }
            }
            _ => {}
        }
        b.push_str(t.text);
    }
    store_at(&b)
}

/// Binding is one LAMBDA or LET parameter name and the tokens (from start
/// to before end) that read it.
struct Binding<'a> {
    name: &'a str,
    start: usize,
    end: usize,
}

/// param_bindings lists the parameters the LAMBDA and LET calls in toks
/// declare.
fn param_bindings<'a>(toks: &[Token<'a>]) -> Vec<Binding<'a>> {
    let mut bindings = Vec::new();
    for (i, t) in toks.iter().enumerate() {
        if t.kind != Kind::Func || toks.get(i + 1).map(|n| n.kind) != Some(Kind::LParen) {
            continue;
        }
        let base = split_prefix(t.text).1;
        let is_let = strings::equal_fold(base, "LET");
        if !is_let && !strings::equal_fold(base, "LAMBDA") {
            continue;
        }
        let end = closes_at(toks, i as i64 + 1);
        if end < 0 {
            continue;
        }
        let end = end as usize;
        let mut starts = vec![i + 2];
        let mut depth = 0;
        for (j, t) in toks.iter().enumerate().take(end).skip(i + 2) {
            match t.kind {
                Kind::LParen | Kind::LBrace => depth += 1,
                Kind::RParen | Kind::RBrace => depth -= 1,
                Kind::Comma if depth == 0 => starts.push(j + 1),
                _ => {}
            }
        }
        let skip_space = |mut j: usize| {
            while j < end && toks[j].kind == Kind::Space {
                j += 1;
            }
            j
        };
        starts.pop(); // the last argument is the body
        for (arg, &start) in starts.iter().enumerate() {
            if is_let && arg % 2 != 0 {
                continue;
            }
            let start = skip_space(start);
            if start >= end || toks[start].kind != Kind::Name {
                continue;
            }
            let next = skip_space(start + 1);
            if next >= end || toks[next].kind != Kind::Comma {
                continue;
            }
            bindings.push(Binding {
                name: split_prefix(toks[start].text).1,
                start,
                end,
            });
        }
    }
    bindings
}

/// Spills returns the first function in the stored formula that
/// IsDynamicArray says spills on its own, and whether there is one:
/// writes refuse such a formula (decision 8). It looks at Func tokens
/// only, so a string literal "SEQUENCE(" is not a call.
pub fn spills(stored: &str) -> Option<String> {
    lex(stored)
        .iter()
        .filter(|t| t.kind == Kind::Func)
        .filter_map(|t| split_qualified(t.text))
        .find(|(_, name)| is_dynamic_array(name))
        .map(|(_, name)| name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stores() {
        for (s, want) in [
            ("B2+C2", "B2+C2"),
            ("concat(A1,A2)", "_xlfn.concat(A1,A2)"),
            ("_xlfn.CONCAT(A1)", "_xlfn.CONCAT(A1)"),
            (r#""CONCAT(" & A1"#, r#""CONCAT(" & A1"#),
            ("@A1:A3", "_xlfn.SINGLE(A1:A3)"),
            ("Tbl[@Col]", "Tbl[[#This Row],[Col]]"),
            ("[@[Col 2]]", "[[#This Row],[Col 2]]"),
            ("Tbl[@]", "Tbl[#This Row]"),
            ("SUM(Sheet2!A1:B2)", "SUM(Sheet2!A1:B2)"),
            (
                "LET(a,1,b , a+1,a*b)+a",
                "_xlfn.LET(_xlpm.a,1,_xlpm.b , _xlpm.a+1,_xlpm.a*_xlpm.b)+a",
            ),
        ] {
            let got = store(s).unwrap();
            assert_eq!(got, want, "{s:?}");
            assert_eq!(display(&got), display(s), "{s:?}");
        }
        for s in ["A1#", "SUM(A1#)", "(1", "\"unterminated"] {
            assert!(
                store(s).unwrap_err().downcast_ref::<Refusal>().is_some(),
                "{s:?}"
            );
        }
    }

    #[test]
    fn finds_spills() {
        assert_eq!(
            spills("1+_xlfn.SEQUENCE(3)").as_deref(),
            Some("_xlfn.SEQUENCE")
        );
        assert_eq!(spills(r#"SUM(A1:A3)&"SEQUENCE(""#), None);
    }
}
