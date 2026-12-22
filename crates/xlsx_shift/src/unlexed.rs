use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Unlexed is a stored formula the shift must rewrite that does not lex
/// cleanly (formula.Validate fails), so its rewrite cannot be faithful:
/// either it names the edited sheet and cannot be read, or its rewritten
/// text would lex into other tokens ("#N/D1" moved to "#N/AL1"). It is a
/// defect of the input in what the op must edit, so Apply reports it as
/// *edit.Unreadable (unreadable_target, contract §10; ruling C2), never
/// as a *Refused limit of the tool.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Unlexed {
    /// Target is the unit id of what holds the formula: the sheet
    /// ("sheet:Budget") or the defined name ("name:Tax").
    pub target: String,
    /// Where names the formula as the detail shows it: a cell
    /// ("Budget!B2"), a name, or a block ("an x14 extension formula on
    /// Budget").
    pub where_: String,
    /// Text is the formula as stored.
    pub text: String,
}

impl gostd::ErrorValue for Unlexed {
    fn message(&self) -> String {
        todo!()
    }
}

/// unlexed returns u (Text set to text) when err is a formula rewrite
/// refusal (*formula.Refusal) of a text that does not lex cleanly, and
/// err otherwise: a refusal of a well-formed formula stays a limit of
/// the tool (*Refused through shiftError). formula.Validate runs only on
/// this error path.
pub(crate) fn unlexed(err: Option<&gostd::Error>, u: &mut Unlexed, text: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}
