use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// runProps is a run's w:rPr cascade as typed values: what the style
/// chains and direct properties set, the last setter winning, before it is
/// resolved to the formatting the projection renders (fmtState). It holds
/// what collectRunCSS writes as CSS for the style catalog.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct RunProps {
    /// a palette name, "" for unset
    pub(crate) highlight: String,
    pub(crate) weight_set: bool,
    pub(crate) weight_normal: bool,
    pub(crate) style_set: bool,
    pub(crate) style_normal: bool,
    pub(crate) deco_set: bool,
    pub(crate) underline: bool,
    pub(crate) strike: bool,
    pub(crate) vert_set: bool,
    pub(crate) vert: VertAlign,
    pub(crate) color_set: bool,
    /// six hex digits
    pub(crate) color: String,
    pub(crate) size_set: bool,
    /// twips (model.HpsMeasure)
    pub(crate) size: u32,
    pub(crate) font_set: bool,
    /// as written, valid by parseFontFamily
    pub(crate) font: String,
}

/// collectRunProps adds the properties of the w:rPr p to r, as
/// collectRunCSS does to its CSS map. A property whose value read cannot
/// show (model.BadRunValue) is left out, so r keeps what it inherits.
pub(crate) fn collect_run_props(p: Node, r: &mut RunProps) {
    todo!()
}

impl RunProps {
    /// clearSetBy unsets in r every property c sets.
    pub(crate) fn clear_set_by(&mut self, c: &RunProps) {
        todo!()
    }
}

/// cssValue is what declarations makes of a declaration's value v: the
/// trimmed value, whether it is kept ("unset" is dropped) and whether it
/// is unsafe, which fails the whole declaration list.
pub(crate) fn css_value(v: &str) -> (String, bool, bool) {
    todo!()
}

impl RunProps {
    /// format resolves the cascade to the formatting the projection renders.
    /// Every value in r is one the projection can show (collectRunProps
    /// leaves the others out), so each property is carried on its own.
    pub(crate) fn format(&self) -> FmtState {
        todo!()
    }
}

/// hasInlineCSS reports whether inlineCSS(f) is not empty.
pub(crate) fn has_inline_css(f: &FmtState) -> bool {
    todo!()
}

/// inheritFmt is the run formatting a paragraph carries for its bare text:
/// the inheritable properties (color, font family, size, style and
/// weight) of its runs' inline CSS, typed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct InheritFmt {
    pub(crate) weight_normal: bool,
    pub(crate) style_normal: bool,
    pub(crate) has_color: bool,
    pub(crate) has_size: bool,
    pub(crate) has_font: bool,
    pub(crate) color: u32,
    pub(crate) size: u32,
    /// as declarations reads it back
    pub(crate) font: String,
}

/// inheritable is the inheritable part of the inline CSS of a run with
/// formatting f, without color when the paragraph has a hyperlink: what
/// parsing inlineCSS(f) with declarations and keeping those properties
/// gives.
pub(crate) fn inheritable(f: &FmtState, has_link: bool) -> InheritFmt {
    todo!()
}

impl Styles {
    /// hoistable is what a run with formatting f offers its paragraph to
    /// carry (inheritable), less every property its character style sets:
    /// the style's span sits inside the paragraph and its CSS overrides the
    /// paragraph's, so a direct value that differs from the style's must stay
    /// on the span, where it applies over the style.
    pub(crate) fn hoistable(&self, f: &FmtState, has_link: bool) -> InheritFmt {
        todo!()
    }
}

impl InheritFmt {
    /// intersect keeps the properties in and o share with equal values.
    pub(crate) fn intersect(&mut self, o: &InheritFmt) {
        todo!()
    }

    /// keepDistinct restricts paragraph-level sharing to values that survive
    /// subtraction of the named style. Explicit coincident values stay on runs.
    pub(crate) fn keep_distinct(&mut self, base: &std::collections::BTreeMap<String, String>) {
        todo!()
    }

    /// declare writes the properties into the declaration map m.
    pub(crate) fn declare(&self, m: &mut std::collections::BTreeMap<String, String>) {
        todo!()
    }
}
