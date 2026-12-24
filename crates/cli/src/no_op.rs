use crate::*;

/// An operation that people look for and a format does not have: what does
/// the work in its place. It is not an alias, because each of those means
/// something else as well.
#[derive(Clone, Copy, Debug)]
pub struct NoOp {
    /// The name looked for.
    pub name: &'static str,
    /// The operations to use, the first the most likely.
    pub instead: &'static [&'static str],
    /// How they do it, one sentence for the hint.
    pub how: &'static str,
}

/// The entry of table with that name, however its words are written.
fn no_op<'a>(table: &'a [NoOp], name: &str) -> Option<&'a NoOp> {
    let name = spelling(name).replace('.', "_");
    table.iter().find(|n| n.name.replace('.', "_") == name)
}

/// Gives e, the error about an operation or a help topic of that name, the
/// answer of table: its hint and the operations as suggestions. None when
/// table does not have the name.
pub(crate) fn answer_no_op(e: &Error, table: &[NoOp], name: &str) -> Option<Error> {
    let n = no_op(table, name)?;
    let mut e = (e.clone().with_hint(n.how)).with_suggestions(named(n.instead));
    e.told = true;
    Some(e)
}
