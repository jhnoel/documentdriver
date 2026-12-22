use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

gostd::sentinel! {
    /// ErrNoProperty is returned when an object kind has no such property.
    pub fn err_no_property = "the object has no such property"
}

/// lastOmission returns the reason of the last omission of prop in n.
pub(crate) fn last_omission(n: &pptx_derive::Notes, prop: &str, def: &str) -> String {
    todo!()
}

/// propsPath returns the path of branch i's shape properties: p:spPr, or
/// p:grpSpPr for a group.
pub(crate) fn props_path(h: &pptx_ops_edit::Handle, i: i64) -> ooxml_edit::Path {
    todo!()
}

/// Fill returns the fill codec of shapes and groups. Its read half is
/// derive.ColorCtx.ReadFill over the inheritance chain, the style and the
/// enclosing groups' fills, as in the read model. A write stores the fill
/// on the object itself (a local override; p:style is kept): a:noFill, or
/// a:solidFill with the colour as given (scheme references stay
/// references). Gradient, pattern and picture fills are shown but not
/// writable: replacing one takes an explicit "none" or solid fill.
pub fn fill() -> ooxml_edit::Codec<Rc<pptx_ops_edit::Handle>, pptx_derive::Fill, pptx_derive::Val<pptx_derive::Fill>> {
    todo!()
}

/// readFill reads branch i's fill through its inheritance chain and enclosing groups.
pub(crate) fn read_fill(h: &pptx_ops_edit::Handle, i: i64) -> pptx_derive::Val<pptx_derive::Fill> {
    todo!()
}

/// writeFill writes the wanted none or solid fill onto the object.
pub(crate) fn write_fill(h: &pptx_ops_edit::Handle, f: &pptx_derive::Fill) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// colorElems maps colour kinds to their elements: all six DrawingML
/// colour types.
pub(crate) static COLOR_ELEMS: LazyLock<std::collections::BTreeMap<&'static str, &'static str>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("hsl", "hslClr"),
    ("prst", "prstClr"),
    ("scheme", "schemeClr"),
    ("scrgb", "scrgbClr"),
    ("srgb", "srgbClr"),
    ("sys", "sysClr"),
]));

/// colorAttrs returns the attributes colour c is written with and those
/// its element must not keep: val (with a system colour's lastClr, the
/// displayed value PowerPoint caches there, removed when c has none), or
/// the hsl and scRGB components.
pub(crate) fn color_attrs(c: &pptx_derive::Color) -> (Vec<[String; 2]>, Vec<String>) {
    todo!()
}

/// writeColor makes the element at parent hold colour c: the colour
/// element of c's kind (replacing another kind; one of the same kind is
/// kept, so the file's reference type stays unless c changes it) with its
/// value, and its modifiers exactly as given, in order. Modifiers already
/// as given are left alone. The six colour types are handled alike; their
/// modifiers are placed by each type's generated child order.
pub(crate) fn write_color(h: &pptx_ops_edit::Handle, parent: &ooxml_edit::Path, c: &pptx_derive::Color) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// ShowColor completes a colour given in a plan with the displayed hex the
/// views would show for it on the handle's slide ("" when the slide has no
/// theme or the colour does not resolve, as on read).
pub fn show_color(h: &pptx_ops_edit::Handle, c: &pptx_derive::Color) -> std::result::Result<pptx_derive::ShownColor, gostd::Error> {
    todo!()
}

/// Line returns the outline codec of shapes, connectors and pictures,
/// shown in units u. Its read half is derive.ColorCtx.ReadLine (each
/// property through the object's a:ln, its placeholders' and the style's
/// lnRef), as in the read model. A write compares property by property
/// and writes only those that differ from what is shown, as local
/// overrides in the object's own a:ln; p:style is kept, so properties not
/// written still come from the style.
pub fn line(u: &Units) -> ooxml_edit::Codec<Rc<pptx_ops_edit::Handle>, pptx_derive::Line, pptx_derive::Val<pptx_derive::Line>> {
    todo!()
}

/// readLine reads branch i's outline through its inheritance chain and style.
pub(crate) fn read_line(h: &pptx_ops_edit::Handle, i: i64) -> pptx_derive::Val<pptx_derive::Line> {
    todo!()
}

// PORT: the Go variable pathLn (paint.go:272); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn path_ln() -> ooxml_edit::Path {
    todo!()
}

/// lnChild returns the path to the named child of a:ln.
pub(crate) fn ln_child(local: &str) -> ooxml_edit::Path {
    todo!()
}

/// colorShow shows a line's colour choice in one string.
pub(crate) fn color_show(l: &pptx_derive::Line) -> String {
    todo!()
}

/// writeLine writes the wanted outline properties onto the object.
pub(crate) fn write_line(h: &pptx_ops_edit::Handle, want: &pptx_derive::Line, num: &mut dyn FnMut(f64) -> String) -> std::result::Result<(), gostd::Error> {
    todo!()
}
