use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// refuseAt places err, an operation's failure, at the plan field it is
/// about (at, to, at[1], from_glue, ...), relative to the operation, with
/// the message in the plan's terms: addr (the object's address as a plan
/// writes it, slide3/s17), when given, then err. What is already placed
/// keeps its own code and path: an error the operation classified (a
/// *cli.Error), and the kinds the edit result classifies by type (an
/// ambiguous or out-of-range text match, a value outside what its type
/// allows, a value of the target that cannot be read, which is at at).
/// An address that names nothing is not_found at field; anything else
/// is operation_failed there.
pub(crate) fn refuse_at(field: &str, addr: &str, err: Option<&gostd::Error>) -> std::result::Result<(), gostd::Error> {
    todo!()
}
