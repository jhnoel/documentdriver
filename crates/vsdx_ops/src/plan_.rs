use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Spec is one decoded operation.
pub trait Spec {
}

/// Plan is a decoded vsdx plan: base, units ("pt" or "in"; "" is pt) and
/// the operations in order.
#[derive(Clone, Default)]
pub struct Plan {
    pub base: String,
    pub units: String,
    pub ops: Vec<Rc<dyn Spec>>,
}

/// ParsePlan decodes and checks a plan's text: the envelope
/// (cli.ParsePlan with the setting "units"), every op's fields through
/// the shared decoder and then every op's rules; all document-independent
/// faults come back together in plan order. Chunk O0.
pub fn parse_plan(text: &[u8]) -> (Option<Plan>, cli::Errors) {
    todo!()
}
