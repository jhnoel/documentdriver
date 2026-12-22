use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ShapeRef names a shape by its part and its ID: the key that pairs a
/// copy with its source across the input and the output, whose page
/// addresses come from different readings of the drawing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ShapeRef {
    pub part: String,
    pub id: u32,
}

/// Carried is a finding of the output on a shape the plan made as a copy
/// that the copy's source held in the input: the input's defect carried
/// into the copy (contract §10), not one the tool introduced. Source is
/// the source's address as the input's finding gives it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Carried {
    pub finding: Finding,
    pub source: String,
}

/// Gate sorts the findings of output on the changed parts against the
/// findings of input. copies maps each shape the plan made as a copy to
/// the input shape it came from (copies of copies already followed to
/// the input). A finding of a copy is carried when the copy holds that
/// kind no more often than its source held it in the input; otherwise
/// every finding of that kind on the copy is introduced. Any other
/// finding is introduced unless input has it exactly (kind, part,
/// address and detail). Findings on parts the plan did not change are
/// neither.
pub fn gate(input: &[Finding], output: &[Finding], changed: &[String], copies: &std::collections::BTreeMap<ShapeRef, ShapeRef>) -> (Vec<Finding>, Vec<Carried>) {
    todo!()
}

/// kindAt keys a finding kind on one shape.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct KindAt {
    pub(crate) kind: String,
    pub(crate) shape: ShapeRef,
}

/// shapeRef returns the shape finding f is located at, by part key and
/// ID, or false when its address is not a page shape's.
pub(crate) fn shape_ref(f: &Finding) -> Option<ShapeRef> {
    todo!()
}
