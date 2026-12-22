use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Book {
    /// hyperlinks returns the entries of links (the sheet's, in document
    /// order) whose range intersects rows r1..r2, columns c1..c2, unclipped.
    /// A link's URL is the target of its r:id relationship in the sheet's
    /// relationships, which must be an external hyperlink relationship.
    /// Left out, each with a NoteHyperlink note at the link's range (or the
    /// sheet): a range that does not parse as a cell or area, an r:id whose
    /// relationship is missing, not of the hyperlink type or not external,
    /// or any r:id when the sheet's relationships cannot be read. The
    /// relationships are read only when a link in the rectangle has an r:id.
    /// The second result holds each entry's areas (one), for the read's cut.
    pub(crate) fn hyperlinks(&self, sh: &SheetInfo, links: &[xlsx_sheet::Hyperlink], r1: i64, c1: i64, r2: i64, c2: i64) -> (Vec<HyperlinkEntry>, Vec<Vec<xlsx_sheet::SheetBox>>) {
        todo!()
    }
}
