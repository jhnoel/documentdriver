use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Allowed reports whether f is on the allow list of decision (c),
/// rule 2 (docs/vsdx-design.md): absent (""), Inh, No Formula, a
/// constant (one number with an optional unit of the closed list
/// below), THEMEVAL() or THEMEGUARD(...). Anything else (GUARD(...),
/// a reference, an expression, a string, an unknown unit) is refused.
/// Names and units match case-insensitively, as Visio reads them, and
/// spaces between tokens do not matter.
pub fn allowed(f: &str) -> bool {
    todo!()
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
    todo!()
}

/// inGrammar reports whether f is in the closed evaluator grammar
/// of Eval, syntactically: Eval with a dummy cell does not report
/// ErrOutsideGrammar. It is the grammar check Evaluable and the
/// corpus sweep share, so they cannot drift apart.
pub(crate) fn in_grammar(f: &str) -> bool {
    todo!()
}

/// Constant returns the internal value of f when f is a constant (one
/// number with an optional unit of the closed list): inches for a
/// length, radians for an angle. ok is false for anything that is not
/// a constant, for an unknown unit (1XX), and when the converted
/// value is not finite.
pub fn constant(f: &str) -> Option<f64> {
    todo!()
}

/// constantValue returns the internal value of the tokens as a
/// constant: an optional + or - sign and one Number token, and
/// nothing else.
pub(crate) fn constant_value(toks: &[Token]) -> Option<f64> {
    todo!()
}

/// themeguard reports whether the Func token at toks[i] opens a
/// THEMEGUARD(...) call that spans the rest of the tokens: balanced
/// parentheses, no Invalid token, and the closing ")" is the last
/// significant token.
pub(crate) fn themeguard(toks: &[Token], i: i64) -> bool {
    todo!()
}

/// skipSpaces returns the index of the first token at or after i that
/// is not a Space token, or len(toks) when there is none.
pub(crate) fn skip_spaces(toks: &[Token], i: i64) -> i64 {
    todo!()
}
