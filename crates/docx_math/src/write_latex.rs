use crate::*;
use ooxml_tree::Document;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Writing context for a list.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i64)]
pub(crate) enum WriteCtx {
    #[default]
    CtxMath = 0,
    CtxEqArr = 1,
    CtxSplit = 2,
}

/// writeEquation writes the model in the canonical LaTeX of the grammar.
pub(crate) fn write_equation(eq: &Equation) -> String {
    todo!()
}

/// writeLine writes one m:oMath: in a split environment when it holds
/// line breaks or alignment points.
pub(crate) fn write_line(l: &List) -> String {
    todo!()
}

/// join concatenates LaTeX pieces, putting a space between a control word
/// and a following letter.
pub(crate) fn join(parts: &[String]) -> String {
    todo!()
}

/// endsWithControlWord reports whether s ends with an unescaped backslash and letters.
pub(crate) fn ends_with_control_word(s: &str) -> bool {
    todo!()
}

/// writeList writes each node of l to LaTeX, passing the following node's text as context.
pub(crate) fn write_list(l: &List, ctx: WriteCtx) -> String {
    todo!()
}

/// arg returns list l written as a braced LaTeX argument.
pub(crate) fn arg(l: &List) -> String {
    todo!()
}

/// writeNode writes node n to LaTeX in context ctx, given the next node's text.
pub(crate) fn write_node(n: &dyn Node, ctx: WriteCtx, next: &str) -> String {
    todo!()
}

/// firstRune returns the first rune of s, or 0 when s is empty.
pub(crate) fn first_rune(s: &str) -> char {
    todo!()
}

/// absorbsScripts reports whether a script after the node's LaTeX would
/// belong to the node rather than make a script of it, or whether the
/// node's LaTeX does not stand as one atom; such a base is braced.
pub(crate) fn single_atom(l: &List) -> bool {
    todo!()
}

/// baseOf writes a script base: braced unless it is one atom.
pub(crate) fn base_of(l: &List) -> String {
    todo!()
}

/// writeScripts returns base with subscript and superscript, writing prime-only superscripts as primes.
pub(crate) fn write_scripts(base: &str, sub: &List, sup: &List, has_sub: bool, has_sup: bool) -> String {
    todo!()
}

/// isPrimes reports whether l is only prime characters, written x'.
pub(crate) fn is_primes(l: &List) -> bool {
    todo!()
}

/// writeDelim writes delim d as a binom, matrix or cases environment, or a left-right delimited expression.
pub(crate) fn write_delim(d: &Delim) -> String {
    todo!()
}

/// delimToken returns the LaTeX token for delimiter character c, "" for
/// none. A full stop, which \left reads as no delimiter, and the spacing
/// characters, whose commands are not delimiters, are written by code.
pub(crate) fn delim_token(c: &str) -> String {
    todo!()
}

/// unicodeCommand returns the \unicode command that names character r by its code.
pub(crate) fn unicode_command(r: char) -> String {
    todo!()
}

/// writeMatrix writes matrix m as a begin-end environment named env.
pub(crate) fn write_matrix(env: &str, m: &Matrix) -> String {
    todo!()
}

/// writeEqArr writes eqArr a as an aligned or cases environment.
pub(crate) fn write_eq_arr(env: &str, a: &EqArr) -> String {
    todo!()
}

/// writeLimit writes limit n as a named limit script or \underset/\overset.
pub(crate) fn write_limit(n: &Limit) -> String {
    todo!()
}

/// operatorName returns the operator name a list is, if it is one upright
/// run of letters.
pub(crate) fn operator_name(l: &List) -> Option<String> {
    todo!()
}

/// nameCommand returns the LaTeX command for name, or \operatorname{name} for other names.
pub(crate) fn name_command(name: &str) -> String {
    todo!()
}

/// writeFunctionName writes function-name list l as an operator, limit or \docxfunc.
pub(crate) fn write_function_name(l: &List) -> String {
    todo!()
}

/// writePhantom writes phantom n as \phantom, \vphantom, \hphantom, \smash or \docxphantom.
pub(crate) fn write_phantom(n: &Phantom) -> String {
    todo!()
}

pub(crate) static BORDER_FLAGS: &'static [&'static str] = &[
    "hideTop",
    "hideBot",
    "hideLeft",
    "hideRight",
    "strikeH",
    "strikeV",
    "strikeBLTR",
    "strikeTLBR",
];

/// writeBorderBox writes borderBox n as \boxed, a cancel command or \docxboxed.
pub(crate) fn write_border_box(n: &BorderBox) -> String {
    todo!()
}

/// segment is part of a run written with one wrapper.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Segment {
    pub(crate) text: String,
    pub(crate) sty: String,
    pub(crate) scr: String,
}

/// segments splits a math run where the commands it needs change: a
/// character needs a style command when its style differs from its
/// default.
pub(crate) fn segments(r: &Run) -> Vec<Segment> {
    todo!()
}

/// writeRun writes run r to LaTeX with style and script wrappers, \docxlit or \text.
pub(crate) fn write_run(r: &mut Run, ctx: WriteCtx, next: &str) -> String {
    todo!()
}

/// writeRunText writes math characters.
pub(crate) fn write_run_text(text: &str, ctx: WriteCtx) -> String {
    todo!()
}

/// writeChar writes the single math character r to LaTeX, escaping or naming it as needed.
pub(crate) fn write_char(r: char, ctx: WriteCtx) -> String {
    todo!()
}

/// writeText writes normal text as \text{...}; in an equation-array row
/// an & stays an alignment mark outside it.
pub(crate) fn write_text(text: &str, ctx: WriteCtx) -> String {
    todo!()
}
