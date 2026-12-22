use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// checkFields checks, before the deck is opened, every value object.add
/// and object.set would write against the schema type of the attribute
/// it is written to (edit.CheckAttr, edit.CheckColor: tables generated
/// from the pinned schemas), so that a value outside the schema fails the
/// plan naming the field, the value and what the type allows, and nothing
/// is written. Values the tool's own vocabulary carries ("custom" geometry
/// and dashes, fills shown by type, first, glue syntax) are checked as far
/// as they can be without the deck. The HTML is parsed here too, by
/// parse: text.Parse for a new object, text.ParseEdit for an existing
/// one, whose text may already hold a value out of its range (read shows
/// it; the build refuses it only where the text does not hold it).
///
/// kept is nil for a new object. For an existing one (object.set) a
/// field whose value the schema does not allow is not a fault of the
/// plan: read shows such a value as the file stores it, so the field's
/// schema fault is recorded in kept, by field, and the operation refuses
/// it only where it would write it (keptField).
pub(crate) fn check_fields(f: &Fields, u: &pptx_ops_prop::Units, html: &Opt<String>, parse: &mut dyn FnMut(&str) -> std::result::Result<pptx_ops_text::Body, gostd::Error>, kept: &mut std::collections::BTreeMap<String, gostd::Error>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// checkBody checks a plan's text body properties: each stored value
/// against its a:bodyPr attribute's type (a:ST_TextAnchoringType,
/// a:ST_TextWrappingType, a:ST_Coordinate32, a:ST_TextVerticalType,
/// a:ST_Angle, a:ST_TextColumnCount, a:ST_PositiveCoordinate32,
/// xsd:boolean, a:ST_TextVertOverflowType, a:ST_TextHorzOverflowType),
/// the autofit mode, and the scales against a:CT_TextNormalAutofit's
/// types, which need autofit shrink.
pub(crate) fn check_body(b: &BodySpec, u: &pptx_ops_prop::Units) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// lockName returns the a:picLocks attribute a plan's lock key names
/// (no_change_aspect is noChangeAspect), checked against the schema.
pub(crate) fn lock_name(key: &str) -> Option<String> {
    todo!()
}

/// checkPicture checks a plan's picture fields (a schema fault of crop
/// or fill_rect through fault, as checkFields does): crop and fill rectangle
/// sides in a:ST_Percentage once rounded to 1000ths of a percent, the fill
/// mode's name, the lock flags against a:CT_PictureLocking, and that image
/// and svg name something. Whether a file or part is an image of the
/// right format is checked when the operation runs, against the deck.
pub(crate) fn check_picture(p: &PictureFields, fault: &mut dyn FnMut(&str, &str, &gostd::Error) -> std::result::Result<(), gostd::Error>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// percents rounds [l, t, r, b] in percent to whole 1000ths of a percent,
/// the unit a:ST_Percentage stores.
pub(crate) fn percents(v: [f64; 4]) -> std::result::Result<[i64; 4], gostd::Error> {
    todo!()
}

/// checkLength checks a length in the plan's units, rounded to whole EMU
/// as it would be stored, against the schema type of attr.
pub(crate) fn check_length(ctype: &str, attr: &str, u: &pptx_ops_prop::Units, v: f64) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// checkEMU checks a length in EMU, rounded to whole EMU as it would be
/// stored, against the schema type of attr, refusing before conversion a
/// value too large for an int64 (which would wrap).
pub(crate) fn check_emu(ctype: &str, attr: &str, x: f64) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// checkDelta checks a move's dx or dy (field) in the plan's units: in
/// EMU a whole number, since a stored offset is whole EMU and a move is
/// applied to it exactly; in any units no larger than a coordinate
/// (a:ST_Coordinate) can be, so that no arithmetic on it can overflow.
/// Whether the moved object still fits is known only with the deck.
pub(crate) fn check_delta(field: &str, u: &pptx_ops_prop::Units, v: Opt<f64>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// checkChars refuses a string field (field names it) holding a
/// character XML 1.0 cannot store (xmlscan.InvalidCharAt: a control
/// character other than tab, line feed and carriage return, U+FFFE or
/// U+FFFF), in cli.CharFault's words. It runs in Compile, so the fault
/// is reported with the plan's other document-free faults.
pub(crate) fn check_chars(field: &str, s: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// checkGlue checks a glue reference's syntax and site index; the object
/// it names resolves when the operation runs.
pub(crate) fn check_glue(s: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// checkColor checks a plan colour: one kind, its value, components and
/// modifiers in the schema.
pub(crate) fn check_color(cs: &ColorSpec) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// checkLine checks a plan outline's width, cap, dash, arrows and colour.
pub(crate) fn check_line(l: &LineSpec, u: &pptx_ops_prop::Units) -> std::result::Result<(), gostd::Error> {
    todo!()
}
