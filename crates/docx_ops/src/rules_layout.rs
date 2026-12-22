use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// sectionBreaks are the section break types the layout ops write.
pub(crate) static SECTION_BREAKS: &'static [&'static str] = &["nextPage", "continuous", "oddPage", "evenPage", "nextColumn"];

/// sectioned is an op with a section address (optional in
/// section.set_first_page only).
pub(crate) trait Sectioned {
}

impl<T: Sectioned> Sectioned for Rc<T> {
}

/// sectionOf returns the section address held by section specs, or nil.
pub(crate) fn section_of(s: &dyn std::any::Any) -> Option<SectionAddress> {
    todo!()
}

pub(crate) const SECTION_MSG: &str = "at must be a section address: section:<paraId> (as read shows it), section:final, section:N (N from 1) or section:$name";

/// badSection reports whether a given section address is malformed.
pub(crate) fn bad_section(at: Option<&SectionAddress>) -> bool {
    todo!()
}

/// sectionRules is the one check of the header, footer and first-page ops.
pub(crate) fn section_rules<T: Clone + 'static + Sectioned>(example: &str) -> Vec<Rule> {
    todo!()
}

// PORT: the Go variable setHeaderRules (rules_layout.go:51); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn set_header_rules() -> Vec<Rule> {
    todo!()
}

// PORT: the Go variable setFooterRules (rules_layout.go:55); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn set_footer_rules() -> Vec<Rule> {
    todo!()
}

// PORT: the Go variable setPageMarginsRules (rules_layout.go:59); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn set_page_margins_rules() -> Vec<Rule> {
    todo!()
}

// PORT: the Go variable setSectionBoundaryRules (rules_layout.go:79); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn set_section_boundary_rules() -> Vec<Rule> {
    todo!()
}

/// maxLength is Word's largest length, in twips: 1584 points (22
/// inches), its largest page; the schema's twips measures are wider
/// (unsigned long), and a longer spacing, margin or page is not one Word
/// stores.
pub(crate) const MAX_LENGTH: i64 = 31680;

/// The messages of the length bounds.
pub(crate) const SPACING_MSG: &str = "space_before and space_after must be between 0 and 1584 points";

pub(crate) const INDENT_MSG: &str = "indent_left, indent_right and first_line_indent must be between -1584 and 1584 points";

/// The limit of a multiple is maxLength in 240ths of a line.
pub(crate) const LINE_SPACING_MSG: &str = "an exact or at_least line_spacing must be between 0 and 1584 points";

pub(crate) const LINE_MULTIPLE_MSG: &str = "a multiple line_spacing must be greater than 0 (at least 1/240, what a document stores) and at most 132 lines";

pub(crate) const MARGIN_MSG: &str = "page margins must be between 0 and 1584 points";

pub(crate) const FONT_SIZE_MSG: &str = "font_size must be a multiple of 0.5 between 1 and 1638 points";

/// overLength reports whether points are present and longer than Word's
/// largest length.
pub(crate) fn over_length(p: Option<&Points>) -> bool {
    todo!()
}

/// lineUnits is a line-spacing multiple in 240ths of a line, the nearest.
pub(crate) fn line_units(multiple: f64) -> f64 {
    todo!()
}

/// badMultiple reports whether a line-spacing multiple lies outside the
/// range a line height is stored in.
pub(crate) fn bad_multiple(multiple: f64) -> bool {
    todo!()
}

/// fontSizeStored reports whether a font size is one w:sz stores as
/// given: whole half-points (w:ST_HpsMeasure) from 1 to 1638 points,
/// Word's range (the schema's is wider). A size between half-points would
/// be stored rounded, so read would show another value.
pub(crate) fn font_size_stored(p: Points) -> bool {
    todo!()
}

/// badLength reports whether points are present and outside 1 to 31680.
pub(crate) fn bad_length(p: Option<&Points>) -> bool {
    todo!()
}

// PORT: the Go variable setSectionLayoutRules (rules_layout.go:127); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn set_section_layout_rules() -> Vec<Rule> {
    todo!()
}
