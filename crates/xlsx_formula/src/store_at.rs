use crate::*;
use gostd::{Error, Result};
use std::borrow::Cow;

/// StoreAt rewrites the implicit-intersection forms of a formula to their
/// stored forms (chunk K4b): "@" before an operand becomes
/// _xlfn.SINGLE(operand) (the operand's extent as Display's SINGLE rule
/// reads it: a reference, a name, a call, a structured reference, a
/// parenthesised expression or an array constant; anything else is
/// parenthesised), and "@" inside a structured reference becomes
/// "[#This Row]" ("Tbl[@Col]" is "Tbl[[#This Row],[Col]]", "[@[Col 2]]"
/// is "[[#This Row],[Col 2]]", "Tbl[@]" is "Tbl[#This Row]"). Every other
/// byte is copied. The error is a *Refusal ("@" with no operand).
pub fn store_at(s: &str) -> Result<String> {
    let toks = lex(s);
    let kind = |j: usize| toks.get(j).map(|t| t.kind);
    let mut ends = vec![0; toks.len() + 1];
    let mut b = String::with_capacity(s.len());
    for (i, t) in toks.iter().enumerate() {
        match t.kind {
            Kind::At => {
                let skip_space = |mut j: usize| {
                    while kind(j) == Some(Kind::Space) {
                        j += 1;
                    }
                    j
                };
                let start = skip_space(i + 1);
                let mut j = start;
                while toks
                    .get(j)
                    .is_some_and(|t| t.kind == Kind::Op && (t.text == "+" || t.text == "-"))
                {
                    j = skip_space(j + 1);
                }
                let Some(operand) = kind(j).filter(|&k| starts_operand(k)) else {
                    return Err(Error::of(refuse(t.pos, "@ without an operand")));
                };
                let mut end = j + 1;
                let open = match operand {
                    Kind::Func if kind(end) == Some(Kind::LParen) => Some(end),
                    Kind::LParen | Kind::LBrace => Some(j),
                    _ => None,
                };
                if let Some(open) = open {
                    let close = closes_at(&toks, open as i64);
                    if close >= 0 {
                        end = close as usize + 1;
                    }
                }
                b.push_str("_xlfn.SINGLE(");
                if start != j || !self_contained(&toks[j..end]) {
                    b.push('(');
                    ends[end] += 1;
                }
                ends[end] += 1;
            }
            Kind::StructRef => b.push_str(&store_at_struct(t.text)),
            _ => b.push_str(t.text),
        }
        for _ in 0..ends[i + 1] {
            b.push(')');
        }
    }
    Ok(b)
}

/// storeAtStruct reverses Display's leading this-row shorthand only.
pub(crate) fn store_at_struct(text: &str) -> Cow<'_, str> {
    let Some((table, item)) = text.split_once('[') else {
        return Cow::Borrowed(text);
    };
    let Some(inner) = item
        .strip_prefix('@')
        .and_then(|inner| inner.strip_suffix(']'))
    else {
        return Cow::Borrowed(text);
    };
    Cow::Owned(if inner.is_empty() {
        format!("{table}[#This Row]")
    } else if inner.starts_with('[') {
        format!("{table}[[#This Row],{inner}]")
    } else {
        format!("{table}[[#This Row],[{inner}]]")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stores_at() {
        for (s, want) in [
            ("@A1:A3", "_xlfn.SINGLE(A1:A3)"),
            ("1+@Rates", "1+_xlfn.SINGLE(Rates)"),
            ("@INDEX(A:A,2)", "_xlfn.SINGLE(INDEX(A:A,2))"),
            ("Tbl[@Col]", "Tbl[[#This Row],[Col]]"),
            ("[@[Col 2]]", "[[#This Row],[Col 2]]"),
            ("Tbl[@]", "Tbl[#This Row]"),
            (r#""@x"&A1"#, r#""@x"&A1"#),
            ("@5+@TRUE", "_xlfn.SINGLE((5))+_xlfn.SINGLE((TRUE))"),
            (
                "@SUM(@A1,Tbl[@X])",
                "_xlfn.SINGLE(SUM(_xlfn.SINGLE(A1),Tbl[[#This Row],[X]]))",
            ),
            ("@(A1+B1)", "_xlfn.SINGLE((A1+B1))"),
            ("@{1,2}", "_xlfn.SINGLE({1,2})"),
            ("Tbl['@Col]+\"@\"", "Tbl['@Col]+\"@\""),
        ] {
            assert_eq!(store_at(s).unwrap(), want, "{s:?}");
        }
        for s in ["1+@", "@", "@  ", "@+", "@)"] {
            assert!(
                store_at(s).unwrap_err().downcast_ref::<Refusal>().is_some(),
                "{s:?}"
            );
        }
    }
}
