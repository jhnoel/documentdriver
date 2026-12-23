use crate::*;
use gostd::fmt::{q, v_f64};
use gostd::{errorf, math};

gostd::sentinel! {
    /// ErrOutsideGrammar reports that a formula is outside the closed
    /// grammar of decision (c) (docs/vsdx-design.md): anything other than
    /// numbers with the closed unit list (IN, FT, MM, CM, M, PT, DEG, RAD,
    /// the implicit DL, DP, DT and DA, and none), the operators + - * / and
    /// ^ with a constant exponent, unary minus, parentheses, same-shape
    /// references, and the functions GUARD(x), SQRT(x) and ATAN2(y,x).
    /// The error names the token that puts it outside.
    pub fn err_outside_grammar = "formula outside closed grammar"
}

gostd::sentinel! {
    /// ErrUnknownCell reports that a formula in the closed grammar names
    /// a same-shape reference the cell callback does not know. The error
    /// names the reference.
    pub fn err_unknown_cell = "formula cell unknown"
}

/// maxEvalDepth is the nesting limit of the closed evaluator: 64
/// nested parentheses, unary minuses or function calls evaluate, the
/// 65th is outside the grammar. A flat chain of operators is
/// iterative and does not count towards it.
pub(crate) const MAX_EVAL_DEPTH: i64 = 64;

/// CellOf looks up the value of a same-shape reference; none when it knows
/// no such cell.
pub type CellOf<'a> = &'a dyn Fn(&str) -> Option<f64>;

/// Eval evaluates f in the closed grammar of decision (c): numbers
/// with units from the closed list, + - * /, ^ with a constant
/// exponent, unary minus, parentheses, same-shape references (including
/// the 1-D names BeginX, BeginY, EndX and EndY), and GUARD(x) (the
/// value of x), SQRT(x) and ATAN2(y,x). A reference is looked up through cell
/// with the reference as stored: the callback decides, case
/// insensitively as Visio reads names, whether it knows it. Units
/// convert to internal units with the exact factors of Constant:
/// inches for a length, radians for an angle. Nesting deeper than 64
/// is an error. Anything outside the grammar is ErrOutsideGrammar
/// naming the token; a reference cell does not know is ErrUnknownCell
/// naming the reference; a non-finite intermediate or cell value is a
/// plain error. It never panics, including for a nil cell when f
/// names no reference.
pub fn eval(f: &str, cell: Option<CellOf>) -> std::result::Result<f64, gostd::Error> {
    Parser {
        toks: lex(f),
        cell,
        ..Default::default()
    }
    .parse()
}

/// Refs returns the same-shape references of f in the order they
/// occur, duplicates included, when f is in the closed grammar: the
/// references a dependency closure walks, including those inside
/// GUARD, SQRT and ATAN2 and the base of ^. It returns nil when f is
/// outside the grammar, including when it names a Sheet.N! or
/// ThePage! reference, a function other than GUARD, SQRT and ATAN2,
/// or a ^ with a non-constant exponent, and nil when f names none.
pub fn refs(f: &str) -> Vec<String> {
    let mut p = Parser {
        toks: lex(f),
        cell: Some(&|_| Some(0.0)),
        syntact: true,
        want_refs: true,
        ..Default::default()
    };
    if p.parse().is_err() {
        return Vec::new();
    }
    p.refs
}

/// parser is a recursive-descent parser over the tokens of one
/// formula: expr over term over power over factor over primary. The
/// `+ -`, `* /` and `^` loops are iterative, so a flat formula of any
/// length recurses at most a fixed depth; only parentheses, unary
/// minuses and function calls recurse, and depth bounds all three.
/// It evaluates as it parses, so it holds no tree and copies no token
/// text.
#[derive(Clone, Default)]
pub(crate) struct Parser<'a> {
    /// toks are the tokens Lex(f) produced for the formula.
    pub(crate) toks: Vec<Token<'a>>,
    /// pos is the index of the next token to consider; peek advances
    /// it past Space tokens.
    pub(crate) pos: usize,
    /// cell looks up a same-shape reference; nil knows none.
    pub(crate) cell: Option<CellOf<'a>>,
    /// syntact validates the grammar only, for Refs: cell supplies a
    /// dummy value and non-finite results do not fail.
    pub(crate) syntact: bool,
    /// wantRefs collects the references in order of occurrence.
    pub(crate) want_refs: bool,
    /// refs are the references collected, in order of occurrence.
    pub(crate) refs: Vec<String>,
    /// depth is the current parenthesis, unary-minus and call nesting.
    pub(crate) depth: i64,
    /// refCount counts the references parsed so far, so power can tell
    /// whether an exponent named one.
    pub(crate) ref_count: i64,
}

impl<'a> Parser<'a> {
    /// parse parses a whole formula, refusing any token left over.
    pub(crate) fn parse(&mut self) -> std::result::Result<f64, gostd::Error> {
        let v = self.expr()?;
        match self.peek() {
            Some(tok) => Err(outside_grammar(tok.text)),
            None => Ok(v),
        }
    }

    /// expr parses terms joined by + or -.
    pub(crate) fn expr(&mut self) -> std::result::Result<f64, gostd::Error> {
        let mut left = self.term()?;
        while let Some(tok) = self.peek_op(&["+", "-"]) {
            self.consume();
            let right = self.term()?;
            left = self.finite(if tok.text == "+" {
                left + right
            } else {
                left - right
            })?;
        }
        Ok(left)
    }

    /// term parses powers joined by * or /.
    pub(crate) fn term(&mut self) -> std::result::Result<f64, gostd::Error> {
        let mut left = self.power()?;
        while let Some(tok) = self.peek_op(&["*", "/"]) {
            self.consume();
            let right = self.power()?;
            left = self.finite(if tok.text == "*" {
                left * right
            } else {
                left / right
            })?;
        }
        Ok(left)
    }

    /// power parses a factor raised to a constant exponent by ^: the
    /// exponent is a factor that names no reference, as the corpus's
    /// ^2 does. A chain a^2^3 reads as (a^2)^3. The ^ loop is iterative.
    pub(crate) fn power(&mut self) -> std::result::Result<f64, gostd::Error> {
        let mut left = self.factor()?;
        while let Some(tok) = self.peek_op(&["^"]) {
            self.consume();
            let start = self.pos;
            let refs = self.ref_count;
            let exp = self.factor()?;
            if self.ref_count != refs {
                let named = self.toks[start..self.pos]
                    .iter()
                    .find(|t| t.kind == Kind::Ref);
                return Err(outside_grammar(named.unwrap_or(&tok).text));
            }
            left = self.finite(math::pow(left, exp))?;
        }
        Ok(left)
    }

    /// factor parses an optional unary minus before a primary. A unary
    /// plus is not in the grammar.
    pub(crate) fn factor(&mut self) -> std::result::Result<f64, gostd::Error> {
        if let Some(tok) = self.peek_op(&["-"]) {
            self.consume();
            self.depth += 1;
            if self.depth > MAX_EVAL_DEPTH {
                return Err(outside_grammar(tok.text));
            }
            let v = self.factor()?;
            self.depth -= 1;
            return self.finite(-v);
        }
        if let Some(tok) = self.peek_op(&["+"]) {
            return Err(outside_grammar(tok.text));
        }
        self.primary()
    }

    /// primary parses a number, a same-shape reference, a parenthesised
    /// expression or a GUARD, SQRT or ATAN2 call.
    pub(crate) fn primary(&mut self) -> std::result::Result<f64, gostd::Error> {
        let Some(tok) = self.peek() else {
            return Err(outside_grammar(""));
        };
        match tok.kind {
            Kind::Func => self.call(tok),
            Kind::Number => {
                self.consume();
                match tok
                    .number_value()
                    .and_then(|(v, unit)| vsdx_units::convert(v, unit))
                {
                    Some(v) => self.finite(v),
                    None => Err(outside_grammar(tok.text)),
                }
            }
            Kind::Ref => {
                if tok.text.contains('!') {
                    return Err(outside_grammar(tok.text));
                }
                self.consume();
                self.ref_count += 1;
                if self.want_refs {
                    self.refs.push(tok.text.to_string());
                }
                let Some(v) = self.cell.and_then(|cell| cell(tok.text)) else {
                    let e = err_unknown_cell();
                    return Err(errorf!(wrap e; "{e}: {}", q(tok.text)));
                };
                if !self.syntact && !v.is_finite() {
                    return Err(errorf!(
                        "formula cell {} is not finite: {}",
                        q(tok.text),
                        v_f64(v)
                    ));
                }
                Ok(v)
            }
            Kind::LParen => {
                self.consume();
                self.depth += 1;
                if self.depth > MAX_EVAL_DEPTH {
                    return Err(outside_grammar(tok.text));
                }
                let v = self.expr()?;
                self.depth -= 1;
                self.take(Kind::RParen)?;
                Ok(v)
            }
            _ => Err(outside_grammar(tok.text)),
        }
    }

    /// call parses a GUARD(x), SQRT(x) or ATAN2(y,x) call whose Func
    /// token is tok: GUARD is the value of its argument, SQRT its square
    /// root and ATAN2 the angle of (y,x). Any other function, a missing
    /// "(", a wrong argument count or a missing "," or ")" is outside
    /// the grammar naming the token that puts it there. Depth counts the
    /// call as it counts parentheses.
    pub(crate) fn call(&mut self, tok: Token) -> std::result::Result<f64, gostd::Error> {
        let guard = ascii::equal_fold(tok.text, "GUARD");
        let one = guard || ascii::equal_fold(tok.text, "SQRT");
        if !one && !ascii::equal_fold(tok.text, "ATAN2") {
            return Err(outside_grammar(tok.text));
        }
        self.consume();
        let open = self.take(Kind::LParen)?;
        self.depth += 1;
        if self.depth > MAX_EVAL_DEPTH {
            return Err(outside_grammar(open.text));
        }
        let first = self.expr()?;
        let v = if one {
            self.take(Kind::RParen)?;
            if guard {
                Ok(first)
            } else {
                self.finite(first.sqrt())
            }
        } else {
            self.take(Kind::Comma)?;
            let second = self.expr()?;
            self.take(Kind::RParen)?;
            self.finite(math::atan2(first, second))
        };
        self.depth -= 1;
        v
    }

    /// take consumes the next token when it is of kind, or reports the
    /// token that should have been it as outside the grammar.
    pub(crate) fn take(&mut self, kind: Kind) -> std::result::Result<Token<'a>, gostd::Error> {
        match self.peek() {
            Some(tok) if tok.kind == kind => {
                self.consume();
                Ok(tok)
            }
            Some(tok) => Err(outside_grammar(tok.text)),
            None => Err(outside_grammar("")),
        }
    }

    /// finite reports a non-finite intermediate or result as an error,
    /// except while validating the grammar only for Refs.
    pub(crate) fn finite(&self, v: f64) -> std::result::Result<f64, gostd::Error> {
        if self.syntact || v.is_finite() {
            return Ok(v);
        }
        Err(errorf!("formula result is not finite: {}", v_f64(v)))
    }

    /// peek returns the next non-space token without consuming it.
    pub(crate) fn peek(&mut self) -> Option<Token<'a>> {
        self.pos = skip_spaces(&self.toks, self.pos);
        self.toks.get(self.pos).copied()
    }

    /// peekOp returns the next token when it is one of the operators ops.
    fn peek_op(&mut self, ops: &[&str]) -> Option<Token<'a>> {
        self.peek()
            .filter(|t| t.kind == Kind::Op && ops.contains(&t.text))
    }

    /// consume drops the token peek last returned.
    pub(crate) fn consume(&mut self) {
        self.pos += 1;
    }
}

/// outsideGrammar returns an ErrOutsideGrammar naming the token, or
/// the end of the formula when the token is empty.
pub(crate) fn outside_grammar(token: &str) -> gostd::Error {
    let e = err_outside_grammar();
    if token.is_empty() {
        return errorf!(wrap e; "{e}: <end>");
    }
    errorf!(wrap e; "{e}: {}", q(token))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    /// The cells the tests know.
    fn cell(name: &str) -> Option<f64> {
        match name {
            "Width" => Some(2.0),
            "Height" => Some(1.0),
            "Geometry1.X1" => Some(2.5),
            _ => None,
        }
    }

    /// Values in the closed grammar.
    #[test]
    fn evaluates() {
        for (f, want) in [
            ("  Width * 0.5 ", 1.0),
            ("Height*1-0.25IN", 0.75),
            ("(Width+Height)/2", 1.5),
            ("-Width", -2.0),
            ("--Width", 2.0),
            ("-(Width+Height)", -3.0),
            ("Geometry1.X1", 2.5),
            ("2+3*4", 14.0),
            ("1-2-3", -4.0),
            ("8/4/2", 1.0),
            ("90DEG", PI / 2.0),
            ("GUARD(Width*0.5)", 1.0),
            ("SQRT(Width^2)", 2.0),
            ("2^3^2", 64.0),
            ("Width^0.5", 2f64.sqrt()),
            ("ATAN2(1,1)", PI / 4.0),
        ] {
            assert_eq!(eval(f, Some(&cell)).unwrap(), want, "{f}");
        }
        assert_eq!(eval("25.4MM", None).unwrap(), 1.0);
        for (open, close) in [("(", ")"), ("GUARD(", ")"), ("-", "")] {
            let nest = |n: usize| open.repeat(n) + "1" + &close.repeat(n);
            assert!(eval(&nest(64), None).is_ok());
            assert!(
                eval(&nest(65), None)
                    .unwrap_err()
                    .is(&err_outside_grammar())
            );
        }
    }

    /// What is outside the grammar, with the token named.
    #[test]
    fn refuses_what_is_outside() {
        for (f, token) in [
            ("Sheet.5!Width", "\"Sheet.5!Width\""),
            ("1XX", "\"1XX\""),
            ("Width%Height", "\"%\""),
            ("\"abc\"", r#""\"abc\"""#),
            ("Width*", "<end>"),
            ("*Width", "\"*\""),
            ("+Width", "\"+\""),
            ("()", "\")\""),
            ("(Width", "<end>"),
            ("Width)", "\")\""),
            ("Width Height", "\"Height\""),
            ("1E400", "\"1E400\""),
            ("", "<end>"),
            ("GUARD(TEXTWIDTH(TheText))", "\"TEXTWIDTH\""),
            ("Width^Height", "\"Height\""),
            ("Width^(Height)", "\"Height\""),
            ("GUARD(Width,Height)", "\",\""),
            ("ATAN2(Width)", "\")\""),
            ("ATAN2(Width,Height,Width)", "\",\""),
        ] {
            let e = eval(f, Some(&cell)).unwrap_err();
            assert!(e.is(&err_outside_grammar()), "{f}: {e}");
            assert_eq!(
                e.to_string(),
                format!("formula outside closed grammar: {token}"),
                "{f}"
            );
        }
        for (f, want) in [
            ("SQRT(-1)", "formula result is not finite: NaN"),
            ("1/0", "formula result is not finite: +Inf"),
            ("X*0.5", "formula cell unknown: \"X\""),
        ] {
            assert_eq!(eval(f, Some(&cell)).unwrap_err().to_string(), want);
        }
        assert!(eval("Width", None).unwrap_err().is(&err_unknown_cell()));
        assert_eq!(
            eval("X", Some(&|_| Some(f64::NAN)))
                .unwrap_err()
                .to_string(),
            "formula cell \"X\" is not finite: NaN"
        );
    }

    /// References in the order they occur; none outside the grammar.
    #[test]
    fn lists_references() {
        assert_eq!(
            refs("SQRT((EndX-BeginX)^2+(EndY-BeginY)^2)"),
            ["EndX", "BeginX", "EndY", "BeginY"]
        );
        assert_eq!(refs("Width+Width/0"), ["Width", "Width"]);
        for f in [
            "25.4MM",
            "Width^Height",
            "IF(Width,1,0)",
            "Sheet.5!Width+Width",
            "Width*",
            "",
        ] {
            assert!(refs(f).is_empty(), "{f}");
        }
    }
}
