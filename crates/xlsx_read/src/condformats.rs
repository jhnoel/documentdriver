use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Book {
    /// condFormats returns the entries of the sheet's conditional formats
    /// (the conditionalFormatting elements at the Index's spans of text)
    /// that have a cell in rows r1..r2, columns c1..c2, each at its whole
    /// sqref, in document order, its rules as sheet.ShowRule shows them and
    /// each dxf as cellfmt.OfDxf does. Left out, each with a
    /// NoteConditionalFormat note: a block whose sqref does not parse, that
    /// belongs to a pivot table, that holds markup the tool does not model,
    /// or one of whose rules cannot be shown (a type that is not a schema
    /// value); every block the element cannot be read for; and every
    /// extension-list (x14) conditional format that meets the rectangle,
    /// which is read-only. Noted but shown: a read-only rule, and a dxf that
    /// shows in part or names no dxfs entry. The second result holds each
    /// entry's areas, for the read's cut.
    pub(crate) fn cond_formats(&self, sh: &SheetInfo, text: &str, ix: &xlsx_sheet::Index, r1: i64, c1: i64, r2: i64, c2: i64) -> (Vec<CondFormatEntry>, Vec<Vec<xlsx_sheet::SheetBox>>) {
        todo!()
    }

    /// condFormatEntry converts blk, at at, to its entry: false (with a
    /// note) when a rule cannot be shown. A read-only rule and a dxf that
    /// shows in part are noted at at.
    pub(crate) fn cond_format_entry(&self, at: &str, blk: &xlsx_sheet::CFBlock) -> Option<CondFormatEntry> {
        todo!()
    }

    /// dxf returns dxfs entry id of the workbook's styles as range.format's
    /// fields show it, the reasons for what they leave out, and false when
    /// there is no such entry (or no readable styles part).
    pub(crate) fn dxf(&self, id: i64) -> Option<(xlsx_cellfmt::Format, Vec<String>)> {
        todo!()
    }
}
