use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// FormatText is text.format (docxdriver's format_text).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct FormatText {
    #[tag(json = "at")]
    pub at: ParagraphAddress,
    #[tag(json = "select")]
    pub select: String,
    #[tag(json = "occurrence", default_ = "null")]
    pub occurrence: Option<Whole>,
    #[tag(json = "style", doc = "Declared character style id.", default_ = "null")]
    pub style: Option<String>,
    #[tag(json = "bold", default_ = "null")]
    pub bold: Option<bool>,
    #[tag(json = "italic", default_ = "null")]
    pub italic: Option<bool>,
    #[tag(json = "underline", default_ = "null")]
    pub underline: Option<bool>,
    #[tag(json = "strike", default_ = "null")]
    pub strike: Option<bool>,
    #[tag(json = "superscript", default_ = "null")]
    pub superscript: Option<bool>,
    #[tag(json = "subscript", default_ = "null")]
    pub subscript: Option<bool>,
    #[tag(json = "color", default_ = "null")]
    pub color: Option<String>,
    #[tag(json = "highlight", default_ = "null")]
    pub highlight: Option<HighlightColor>,
    #[tag(json = "font_size", default_ = "null")]
    pub font_size: Option<Points>,
    #[tag(json = "clear", default_ = "[]", enum_ = "bold,italic,underline,strike,superscript,subscript,highlight,color,font_size,style")]
    pub clear: Vec<String>,
}

impl Spec for FormatText {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opTextFormat is text.format's entry in the operation table.
// PORT: the Go variable opTextFormat (run_text_format.go:34); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_text_format() -> OpDef {
    todo!()
}

/// runProp is one requested direct run property: its w:rPr child and its
/// w:val, or clear (removed, so styles supply it again).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct RunProp {
    pub(crate) name: String,
    pub(crate) val: String,
    pub(crate) clear: bool,
}

impl FormatText {
    /// requested is the properties the operation asks for (typed.rs
    /// char_format_properties): false writes an explicit off value, and clear
    /// wins over a value set in the same operation; superscript and subscript
    /// share w:vertAlign, the later winning.
    pub(crate) fn requested(&self) -> Vec<RunProp> {
        todo!()
    }
}

/// changes returns the requested properties run's direct properties do
/// not already hold (typed.rs changed_run_properties): a property is held
/// when it is absent and cleared, or present once with the requested
/// value and no other attribute or content (a themed colour is rewritten).
pub(crate) fn changes(run: Node, want: &[RunProp]) -> Vec<RunProp> {
    todo!()
}

impl FormatText {
    /// Run applies character formatting to the selected text (typed.rs
    /// format_text_typed): the span is isolated, and every run in it whose
    /// direct properties change gets them, recorded as a w:rPrChange with the
    /// properties before (Reviser.Property; direct mode accepts it). A run
    /// whose properties already record a pending change keeps that record,
    /// whose snapshot holds the properties before any pending change (Word's
    /// rule; docxdriver refuses the operation).
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// writeRunProps sets each property in rpr (typed.rs write_run_properties):
/// existing elements of its name go, and a set value is placed where the
/// schema puts it. A font size is written in the form the size it
/// replaces was in, or with none in the form of the part's conformance
/// class (heldFontSize).
pub(crate) fn write_run_props(t: &TextTarget, rpr: impl Into<Option<Node>>, ch: &[RunProp]) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// qualified is local in the WordprocessingML namespace as n's scope
/// spells it.
pub(crate) fn qualified(n: Node, local: &str) -> String {
    todo!()
}

/// sameFontSize reports whether held, a w:sz's w:val (half points or a
/// universal measure, read in twips: model.HpsMeasure), is the size
/// want, a count of half points.
pub(crate) fn same_font_size(held: &str, want: &str) -> bool {
    todo!()
}

/// heldFontSize is the w:val to write for a font size of want half points
/// (a count) on w:sz element c, or on the one it replaces: want in the
/// form c's value is in, or with none the form of the part's conformance
/// class (model.FormatHalfPoints).
pub(crate) fn held_font_size(c: impl Into<Option<Node>>, want: &str) -> String {
    todo!()
}
