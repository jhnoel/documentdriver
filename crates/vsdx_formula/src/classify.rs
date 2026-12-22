use crate::*;

/// Allowed reports whether f is on the allow list of decision (c),
/// rule 2 (docs/vsdx-design.md): absent (""), Inh, No Formula, a
/// constant (one number with an optional unit of the closed list
/// below), THEMEVAL() or THEMEGUARD(...). Anything else (GUARD(...),
/// a reference, an expression, a string, an unknown unit) is refused.
/// Names and units match case-insensitively, as Visio reads them, and
/// spaces between tokens do not matter.
pub fn allowed(f: &str) -> bool {
    let toks = lex(f);
    let i = skip_spaces(&toks, 0);
    let Some(t) = toks.get(i) else { return true };
    let ends = |i| skip_spaces(&toks, i) == toks.len();
    match t.kind {
        Kind::Ref if ascii::equal_fold(t.text, "Inh") => ends(i + 1),
        Kind::Ref if ascii::equal_fold(t.text, "No") => {
            let j = skip_spaces(&toks, i + 1);
            toks.get(j)
                .is_some_and(|t| t.kind == Kind::Ref && ascii::equal_fold(t.text, "Formula"))
                && ends(j + 1)
        }
        Kind::Number => constant_value(&toks).is_some(),
        Kind::Op if t.text == "+" || t.text == "-" => constant_value(&toks).is_some(),
        Kind::Func if ascii::equal_fold(t.text, "THEMEVAL") => {
            let mut j = i + 1;
            expect(&toks, &mut j, Kind::LParen) && expect(&toks, &mut j, Kind::RParen) && ends(j)
        }
        Kind::Func if ascii::equal_fold(t.text, "THEMEGUARD") => themeguard(&toks, i),
        _ => false,
    }
}

/// Evaluable reports whether f is a formula a write may recompute:
/// on the allow list (Allowed), or in the closed evaluator grammar of
/// Eval (numbers, + - * / and ^ with a constant exponent, unary minus,
/// parentheses, same-shape references including BeginX, BeginY, EndX
/// and EndY, and GUARD, SQRT and ATAN2) without reading a User cell
/// (User.DefaultWidth in decision (g)). A write that changes a cell
/// such a formula reads rewrites its cached value and keeps the
/// formula; a write never replaces such a formula with a value of its
/// own (Allowed is that list). A lone reference (Width, a dependent
/// copy) and a lone number Constant rejects are not evaluable.
/// Chunk CC1, split from Allowed by the gate ruling of 2026-11-17.
pub fn evaluable(f: &str) -> bool {
    if allowed(f) {
        return true;
    }
    let toks = lex(f);
    let i = skip_spaces(&toks, 0);
    if let Some(t) = toks.get(i) {
        if matches!(t.kind, Kind::Ref | Kind::Number) && skip_spaces(&toks, i + 1) == toks.len() {
            return false;
        }
        if t.kind == Kind::Op && (t.text == "+" || t.text == "-") {
            let j = skip_spaces(&toks, i + 1);
            if toks.get(j).is_some_and(|t| t.kind == Kind::Number)
                && skip_spaces(&toks, j + 1) == toks.len()
            {
                return false;
            }
        }
    }
    if !in_grammar(f) {
        return false;
    }
    !refs(f).iter().any(|r| has_prefix_fold(r, "User."))
}

/// hasPrefixFold reports whether s starts with prefix, ASCII letters
/// compared without case.
pub(crate) fn has_prefix_fold(s: &str, prefix: &str) -> bool {
    s.get(..prefix.len())
        .is_some_and(|head| ascii::equal_fold(head, prefix))
}

/// inGrammar reports whether f is in the closed evaluator grammar
/// of Eval, syntactically: Eval with a dummy cell does not report
/// ErrOutsideGrammar. It is the grammar check Evaluable and the
/// corpus sweep share, so they cannot drift apart.
pub(crate) fn in_grammar(f: &str) -> bool {
    Parser {
        toks: lex(f),
        cell: Some(&|_| Some(0.0)),
        syntact: true,
        ..Default::default()
    }
    .parse()
    .is_ok()
}

/// Constant returns the internal value of f when f is a constant (one
/// number with an optional unit of the closed list): inches for a
/// length, radians for an angle. ok is false for anything that is not
/// a constant, for an unknown unit (1XX), and when the converted
/// value is not finite.
pub fn constant(f: &str) -> Option<f64> {
    constant_value(&lex(f))
}

/// constantValue returns the internal value of the tokens as a
/// constant: an optional + or - sign and one Number token, and
/// nothing else.
pub(crate) fn constant_value(toks: &[Token]) -> Option<f64> {
    let mut i = skip_spaces(toks, 0);
    let mut neg = false;
    if let Some(t) = toks.get(i)
        && t.kind == Kind::Op
    {
        if t.text != "+" && t.text != "-" {
            return None;
        }
        neg = t.text == "-";
        i = skip_spaces(toks, i + 1);
    }
    let t = toks.get(i).filter(|t| t.kind == Kind::Number)?;
    if skip_spaces(toks, i + 1) != toks.len() {
        return None;
    }
    let (v, unit) = t.number_value()?;
    let v = vsdx_units::convert(v, unit).filter(|v| v.is_finite())?;
    Some(if neg { -v } else { v })
}

/// themeguard reports whether the Func token at toks[i] opens a
/// THEMEGUARD(...) call that spans the rest of the tokens: balanced
/// parentheses, no Invalid token, and the closing ")" is the last
/// significant token.
pub(crate) fn themeguard(toks: &[Token], i: usize) -> bool {
    let j = skip_spaces(toks, i + 1);
    if toks.get(j).is_none_or(|t| t.kind != Kind::LParen) {
        return false;
    }
    let mut depth = 0i64;
    for (k, t) in toks.iter().enumerate().skip(j) {
        match t.kind {
            Kind::Invalid => return false,
            Kind::LParen => depth += 1,
            Kind::RParen => {
                depth -= 1;
                if depth == 0 {
                    return skip_spaces(toks, k + 1) == toks.len();
                }
            }
            _ => {}
        }
    }
    false
}

/// skipSpaces returns the index of the first token at or after i that
/// is not a Space token, or len(toks) when there is none.
pub(crate) fn skip_spaces(toks: &[Token], mut i: usize) -> usize {
    while toks.get(i).is_some_and(|t| t.kind == Kind::Space) {
        i += 1;
    }
    i
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    /// allowed and evaluable: both, evaluable only, neither.
    #[test]
    fn classifies_formulas() {
        for f in [
            "",
            " ",
            "Inh",
            "No Formula",
            "2.5",
            "1IN",
            "0.5DL",
            "25.4MM",
            "90DEG",
            "-1IN",
            "1in",
            "THEMEVAL()",
            "THEMEGUARD(RGB(0,0,0))",
        ] {
            assert!(allowed(f) && evaluable(f), "{f}");
        }
        for f in [
            "GUARD(1)",
            "Width*0.5",
            "GUARD(EndX-BeginX)",
            "GUARD(0.19685039370079DL)",
            "GUARD((BeginX+EndX)/2)",
            "SQRT((EndX-BeginX)^2+(EndY-BeginY)^2)",
            "ATAN2(EndY-BeginY,EndX-BeginX)",
            "Width^2",
            "SQRT(4)",
            "1FT+2IN",
        ] {
            assert!(!allowed(f) && evaluable(f), "{f}");
        }
        for f in [
            "Sheet.10!Width*0.25",
            "PAR(PNT(Sheet.135!Connections.X1,Sheet.135!Connections.Y1))",
            "_WALKGLUE(BegTrigger,EndTrigger,WalkPreference)",
            "_XFTRIGGER(Sheet.41!EventXFMod)",
            "GUARD(TEXTWIDTH(TheText))",
            "User.DefaultWidth",
            "user.x*2",
            "IF(Width,1,0)",
            "SETATREF(Width)",
            "1XX",
            "Width",
            "\"abc\"",
            "1E400",
            "THEMEVAL(\"LineWeight\",0DT)",
            "THEMEGUARD(1",
            "THEMEGUARD(1))",
            "InhX",
            "1E308FT",
            "100%",
            "ééé*2é",
        ] {
            assert!(!allowed(f) && !evaluable(f), "{f}");
        }
    }

    /// The value of a constant in internal units.
    #[test]
    fn reads_constants() {
        for (f, want) in [
            ("25.4MM", 1.0),
            ("1FT", 12.0),
            ("90DEG", PI / 2.0),
            ("0.5DL", 0.5),
            ("-1IN", -1.0),
            ("1E-4", 0.0001),
            ("36PT", 0.5),
            ("2.54CM", 1.0),
            ("1M", 1.0 / 0.0254),
            ("180DEG", PI),
            ("1RAD", 1.0),
            ("1DA", 1.0),
        ] {
            assert_eq!(constant(f), Some(want), "{f}");
        }
        for f in [
            "1XX",
            "1FT+2IN",
            "Width*0.5",
            "",
            "Inh",
            "THEMEVAL()",
            "1E400",
            "1E308FT",
        ] {
            assert_eq!(constant(f), None, "{f}");
        }
    }
}
