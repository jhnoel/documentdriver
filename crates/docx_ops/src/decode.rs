use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// bad records an invalid_plan fault about v at path.
pub(crate) fn bad(d: &mut cli::Decoder, v: Option<&cli::Value>, path: &str, msg: impl Into<String>) {
    todo!()
}

/// badValue records an invalid_operation fault about v at path: a
/// number of the right type that the field does not take (out of range,
/// finer than the field stores), a rule a value breaks rather than the
/// plan's shape (docs/contract.md section 2), still found with the plan.
pub(crate) fn bad_value(d: &mut cli::Decoder, v: Option<&cli::Value>, path: &str, msg: impl Into<String>) {
    todo!()
}

/// planString returns v's string, or records a fault.
pub(crate) fn plan_string(d: &mut cli::Decoder, v: Option<&cli::Value>, path: &str) -> Option<String> {
    todo!()
}

/// planNumber returns v's number, or records a fault.
pub(crate) fn plan_number(d: &mut cli::Decoder, v: Option<&cli::Value>, path: &str) -> Option<f64> {
    todo!()
}

impl Whole {
    /// DecodePlan implements cli.PlanDecoder: a number that is not whole is
    /// the wrong shape; a negative one, or one too large to be exact, is a
    /// value the field does not take. 1.0 is the number 1.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

/// decodeSpec decodes an operation object into its Spec; the "op" member
/// is the operation's name, not a field. It reports whether it decoded
/// without a fault.
pub(crate) fn decode_spec(d: &mut cli::Decoder, v: Option<&cli::Value>, path: &str, spec: &mut dyn Spec) -> bool {
    todo!()
}

impl Points {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

impl SignedPoints {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

/// paragraphForm is what a paragraph address is, for the message that
/// refuses one.
pub(crate) const PARAGRAPH_FORM: &str = "a paragraph address is the paragraph's id as read shows it, eight upper-case hexadecimal digits such as 0A1B2C3D (0A1B2C3D~2 for the second paragraph sharing it), or an alias $name an earlier operation's as defined";

/// parseParagraphAddress checks a paragraph address; msg says what is
/// wrong.
pub(crate) fn parse_paragraph_address(s: &str) -> (ParagraphAddress, String) {
    todo!()
}

/// badAddress records a malformed address in v at path: an
/// invalid_operation (a value that breaks the address grammar, as in the
/// other tools), not invalid_plan (the plan's shape).
pub(crate) fn bad_address(d: &mut cli::Decoder, v: Option<&cli::Value>, path: &str, msg: impl Into<String>) {
    todo!()
}

impl ParagraphAddress {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

impl InsertAnchor {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

impl ParagraphContent {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

impl SourceHash {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

impl ChangeMode {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

impl InsertPosition {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

impl CommentStatus {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

impl ChromeKind {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

impl HighlightColor {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

/// percentage is the value of a width in percent.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
#[derive(godrive::Plan)]
pub(crate) struct Percentage(pub f64);

impl Percentage {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

impl TableWidth {
    /// DecodePlan implements cli.PlanDecoder: an object whose unit names the
    /// kind, with a value for points and percent.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

impl LineSpacing {
    /// DecodePlan implements cli.PlanDecoder: an object with a mode and a
    /// value, a multiple or a length in points by the mode.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

impl EquationAddress {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

impl RevisionAuthor {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

impl RevisionScope {
    /// DecodePlan implements cli.PlanDecoder: one revision address, or a list
    /// of paragraph addresses.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

/// isRevisionNumber reports whether s is a revision number as read shows
/// it: the decimal id (no leading zero), optionally followed by "~k" (k from 2, no leading
/// zero), as a repeated paragraph id is numbered.
pub(crate) fn is_revision_number(s: &str) -> bool {
    todo!()
}

/// validDuplicate reports whether n is the N of a duplicated id's "~N":
/// decimal, from 2, without a leading zero (as read numbers duplicates).
pub(crate) fn valid_duplicate(n: &str) -> bool {
    todo!()
}
