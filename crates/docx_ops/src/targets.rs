use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ParagraphTargets retains the input shape for canonical JSON and diagnostics.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct ParagraphTargets {
    #[tag(go = "Items")]
    pub items: Vec<ParagraphAddress>,
    #[tag(go = "List")]
    pub list: bool,
    /// Origins maps expanded aliases back to their original array indices.
    #[tag(go = "Origins")]
    pub origins: Vec<i64>,
}

impl Encoder for ParagraphTargets {
    fn encode_json(&self) -> Rc<Value> {
        todo!() // PORT: call the method of the same name
    }
}

/// OneParagraph addresses a single paragraph using the scalar syntax.
pub fn one_paragraph(at: &ParagraphAddress) -> ParagraphTargets {
    todo!()
}

impl ParagraphTargets {
    /// DecodePlan reads one paragraph address or a nonempty list.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }

    /// encodeJSON preserves the distinction between one address and a list of one.
    pub(crate) fn encode_json(&self) -> Rc<Value> {
        todo!()
    }
}
