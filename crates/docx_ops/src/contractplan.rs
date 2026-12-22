use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ParsePlan decodes, validates and normalises a plan in the agent
/// contract's envelope (docs/contract.md, section 3), through the shared
/// plan decoder (internal/cli): ops is required and not empty; base and
/// contract are optional; change_mode is required; author is required
/// when the plan tracks changes or has a comment operation. Unknown and
/// duplicate keys and null are errors.
///
/// Every fault that can be found without the document is returned
/// together: the envelope's, then per operation its decoding faults
/// (invalid_plan, or invalid_operation for a malformed address) or its
/// first broken rule (invalid_operation), each with the path of the value
/// at fault.
///
/// A plan without a base has an empty Base: the caller fills in the
/// document's hash, which is what "the file as it is" means.
pub fn parse_plan(text: &[u8]) -> (Option<Plan>, cli::Errors) {
    todo!()
}
