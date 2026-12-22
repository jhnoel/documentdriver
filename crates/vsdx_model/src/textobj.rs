use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// textOf sets HTML, Text and HasText from the Text the shape shows
/// (inherit.Text), parsed by text.Parse, formatted by formats (the
/// shape's effective rows, whichever sheet owns the Text) and rendered
/// by text.Render, with the html origin. A cp or pp marker naming a row
/// no sheet of the shape's chain stores is noted (missingRowNotes): its
/// format is left out, not defaulted. Chunk M2c.
pub(crate) fn text_of(o: Option<&Object>, r: Option<&vsdx_inherit::Resolver>, s: Option<&vsdx_inherit::Shape>) {
    todo!()
}

/// textOfInto is textOf building the formats in form (formatsInto),
/// which a page walk reuses for every shape.
pub(crate) fn text_of_into(o: Option<&Object>, r: Option<&vsdx_inherit::Resolver>, s: Option<&vsdx_inherit::Shape>, form: &mut vsdx_text::Formats) {
    todo!()
}

/// missingRowNotes returns one omission on html for each Character or
/// Paragraph row IX that a cp or pp marker of body names and no sheet
/// of the shape's chain stores (neither a key of form nor in have, the
/// style-only rows), in the order the text names them, each once.
pub(crate) fn missing_row_notes(body: &vsdx_text::Body, form: &vsdx_text::Formats, have: &FormatRows) -> Vec<Omission> {
    todo!()
}

/// missingRowNote returns the omission on html for row ix of section,
/// which the text names and no sheet stores.
pub(crate) fn missing_row_note(section: &str, ix: i64) -> Omission {
    todo!()
}
