use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Book {
    /// validations returns the entries of the sheet's data validations (the
    /// dataValidations element at the Index's span of text) that have a
    /// cell in rows r1..r2, columns c1..c2, each at its whole sqref, in
    /// document order. Left out, each with a NoteValidation note: a
    /// validation whose sqref does not parse, whose type, operator or error
    /// style is not a value of its schema enumeration, or that holds markup
    /// the tool does not model (Validation.Opaque); every validation of the
    /// extension list (x14) that meets the rectangle, which is read-only;
    /// and every validation when the element cannot be read or the sheet
    /// has more than one. The second result holds each entry's areas, for
    /// the read's cut.
    pub(crate) fn validations(&self, sh: &SheetInfo, text: &str, ix: &xlsx_sheet::Index, r1: i64, c1: i64, r2: i64, c2: i64) -> (Vec<ValidationEntry>, Vec<Vec<xlsx_sheet::SheetBox>>) {
        todo!()
    }
}

/// meets reports whether any of boxes shares a cell with rect.
pub(crate) fn meets(boxes: &[xlsx_sheet::SheetBox], rect: xlsx_sheet::SheetBox) -> bool {
    todo!()
}

/// SqrefAt is the address read shows for a validation's areas on sheet:
/// the first area sheet-qualified and each other one after a space,
/// unqualified and without "$" ("Budget!A1:A10 C1 D2:E3"), the form
/// range.set_validation takes in at.
pub fn sqref_at(sheet_name: &str, areas: &[xlsx_sheet::SheetBox]) -> String {
    todo!()
}

/// validationEntry converts v to its entry at at: enumerations through
/// sheet.ShownEnum (an absent type is "none", the schema default),
/// formulas as "=" and formula.Display of the stored text, a list
/// formula ListFormula writes as items, texts and true booleans as
/// stored. False when an enumerated value is not a schema value.
pub(crate) fn validation_entry(at: &str, v: &xlsx_sheet::Validation) -> (ValidationEntry, bool) {
    todo!()
}
