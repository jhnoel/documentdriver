use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// validateCommand is the grammar and help of docx validate.
pub(crate) fn validate_command() -> Rc<cli::Command> {
    todo!()
}

/// maxPlaces is how many places a finding lists.
pub(crate) const MAX_PLACES: i64 = 5;

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub(crate) struct Place {
    #[tag(json = "element")]
    pub element: String,
    #[tag(json = "offset")]
    pub offset: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub(crate) struct Finding {
    #[tag(json = "part")]
    pub part: String,
    #[tag(json = "message")]
    pub message: String,
    #[tag(json = "count")]
    pub count: i64,
    #[tag(json = "at")]
    pub at: Vec<Place>,
    #[tag(json = "new,omitempty")]
    pub new: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub(crate) struct ValidateResult {
    #[tag(json = "base")]
    pub base: String,
    #[tag(json = "valid")]
    pub valid: bool,
    #[tag(json = "findings")]
    pub findings: Vec<Finding>,
}

/// runValidate checks the named document and writes the JSON result.
pub(crate) fn run_validate(p: &cli::Parsed, stdout: &mut dyn std::io::Write) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// syntaxOffset is where parsing stops in the part of a finding of XML
/// that does not parse: the check words the fault as docxdriver did,
/// without a position, so the part is parsed again for it.
pub(crate) fn syntax_offset(input: &[u8], k: &docx_integrity::Finding) -> Option<i64> {
    todo!()
}
