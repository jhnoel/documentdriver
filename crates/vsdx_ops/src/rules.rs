use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// addressOK reports whether s parses as an address whose kind is one
/// of allowed, or as an alias (bare $name, or $name with a suffix
/// that could follow a page or shape address), which any op may
/// name; the op's resolver refuses a suffix that names a kind it
/// does not take.
pub(crate) fn address_ok(s: &str, allowed: &[vsdx_vsd::Kind]) -> bool {
    todo!()
}

/// masterOK reports whether s names a master: a master address, or a
/// master name, which carries no address punctuation.
pub(crate) fn master_ok(s: &str) -> bool {
    todo!()
}

/// glueOK reports whether s is a glue reference: a shape or an alias
/// (with what may follow a shape, such as a page alias's /s5),
/// with an optional colon and a point number, and "none" only on
/// the ops that disconnect.
pub(crate) fn glue_ok(s: &str, allow_none: bool) -> bool {
    todo!()
}

/// idOK reports whether s is a canonical stored id, as an address
/// holds it.
pub(crate) fn id_ok(s: &str) -> bool {
    todo!()
}

/// pointOK reports whether s is a canonical 1-based point number.
pub(crate) fn point_ok(s: &str) -> bool {
    todo!()
}

/// boxRule is the rule a box breaks when it is not [x, y, width,
/// height] with positive width and height: object.add's check, and
/// object.set's (and text_block's) when the box is not the one read
/// shows.
pub(crate) const BOX_RULE: &str = "box must be four numbers with positive width and height";

/// boxSetRule is object.set's document-independent box rule: four
/// numbers. Whether the width and height are positive is checked
/// against the document, as a box read shows (a connector drawn right
/// to left, a shape of zero height) sent back is a no-op.
pub(crate) const BOX_SET_RULE: &str = "box must be four numbers";

/// boxOK reports whether b is [x, y, width, height] with positive
/// width and height.
pub(crate) fn box_ok(b: &[f64]) -> bool {
    todo!()
}

/// pointOK2 reports whether p is [x, y].
pub(crate) fn point_ok2(p: &[f64]) -> bool {
    todo!()
}

/// sizeOK reports whether s is [width, height] with both positive.
pub(crate) fn size_ok(s: &[f64]) -> bool {
    todo!()
}

/// orientationOK reports whether s is portrait or landscape.
pub(crate) fn orientation_ok(s: &str) -> bool {
    todo!()
}

/// geomOK reports whether s is rect, ellipse, polyline or curve.
pub(crate) fn geom_ok(s: &str) -> bool {
    todo!()
}

/// isPathGeom reports whether s is a geom placed by points (polyline or
/// curve) rather than by box or pin.
pub(crate) fn is_path_geom(s: &str) -> bool {
    todo!()
}

/// checkObjectAdd reports the first rule object.add breaks: its
/// message and its field relative to the operation, or false.
pub(crate) fn check_object_add(s: &ObjectAddSpec) -> Option<(String, String)> {
    todo!()
}

/// checkObjectSet reports the first rule object.set breaks: its
/// message and its field relative to the operation, or false.
pub(crate) fn check_object_set(s: &ObjectSetSpec) -> Option<(String, String)> {
    todo!()
}

/// checkTextSet reports the first rule text.set breaks: its message
/// and its field relative to the operation, or false. Its delete
/// must list field addresses (a $name may name one, as at);
/// whether a listed field is one of the shape's is the op's
/// (not_found, with the document open).
pub(crate) fn check_text_set(s: &TextSetSpec) -> Option<(String, String)> {
    todo!()
}

/// checkPropAdd reports the first rule prop.add breaks: its message
/// and its field relative to the operation, or false.
pub(crate) fn check_prop_add(s: &PropAddSpec) -> Option<(String, String)> {
    todo!()
}

/// checkPropSet reports the first rule prop.set breaks: its message
/// and its field relative to the operation, or false.
pub(crate) fn check_prop_set(s: &PropSetSpec) -> Option<(String, String)> {
    todo!()
}

/// checkPageAdd reports the first rule page.add breaks: its message
/// and its field relative to the operation, or false.
pub(crate) fn check_page_add(s: &PageAddSpec) -> Option<(String, String)> {
    todo!()
}

/// checkPageRename reports the first rule page.rename breaks: its
/// message and its field relative to the operation, or false.
pub(crate) fn check_page_rename(s: &PageRenameSpec) -> Option<(String, String)> {
    todo!()
}

/// checkPageSet reports the first rule page.set breaks: its message
/// and its field relative to the operation, or false.
pub(crate) fn check_page_set(s: &PageSetSpec) -> Option<(String, String)> {
    todo!()
}

/// extraRules are document-independent rules that chunks add in files
/// of their own (rules_<topic>.go, each appending in an init function),
/// checked after the op's own rules in the order they were added: the
/// extension rule for this file (contract-review chunks CC5, CC8, CC10,
/// CC13). A rule returns false for a spec it does not apply to.
// PORT: the Go variable extraRules (rules.go:364); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn extra_rules() -> Vec<Rc<dyn Fn(&dyn Spec) -> (String, String, bool)>> {
    todo!()
}

/// checkSpec reports the first rule s breaks: its message and its
/// field relative to the operation, or false when s breaks none. The
/// op's own rules come first, then extraRules.
pub(crate) fn check_spec(s: &dyn Spec) -> Option<(String, String)> {
    todo!()
}

/// checkOwn reports the first of the op's own rules s breaks.
pub(crate) fn check_own(s: &dyn Spec) -> Option<(String, String)> {
    todo!()
}

/// checker is a spec whose rules live in its own spec_<name>.go file
/// (the extension rule: a new op adds files, it does not extend this
/// switch).
pub(crate) trait Checker {
    fn check(&self) -> (String, String, bool);
}

/// needAddress reports the rule "field must be <what> or $name" broken
/// when s is not an address of one of kinds (or an alias), for the
/// spec_<name>.go checks.
pub(crate) fn need_address(s: &str, field: &str, what: &str, kinds: &[vsdx_vsd::Kind]) -> Option<(String, String)> {
    todo!()
}

/// checkPictureAdd reports the first rule an object.add of kind
/// picture breaks (docs/contract.md §3, Pictures).
pub(crate) fn check_picture_add(s: &ObjectAddSpec) -> Option<(String, String)> {
    todo!()
}
