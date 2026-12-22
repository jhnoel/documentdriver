use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// obj is a JSON object that keeps its keys in insertion order.
#[derive(Clone, Default)]
pub(crate) struct Obj {
    pub(crate) keys: RefCell<Vec<String>>,
    pub(crate) vals: RefCell<Vec<Rc<dyn std::any::Any>>>,
}

impl gostd::json::ToJson for Obj {
    fn to_json(&self, e: &mut gostd::json::Encoder) {
        todo!()
    }
}

impl Obj {
    /// set appends one key and value to the object and returns it.
    pub(crate) fn set(self: &Rc<Self>, k: &str, v: Rc<dyn std::any::Any>) -> Rc<Obj> {
        todo!()
    }

    /// MarshalJSON writes the keys in insertion order.
    pub fn marshal_json(&self) -> std::result::Result<Vec<u8>, gostd::Error> {
        todo!()
    }
}

/// marshal encodes a value as JSON without HTML escaping.
pub(crate) fn marshal(v: &dyn std::any::Any) -> std::result::Result<Vec<u8>, gostd::Error> {
    todo!()
}

/// n is a number already formatted.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct N(pub String);

impl gostd::json::ToJson for N {
    fn to_json(&self, e: &mut gostd::json::Encoder) {
        todo!()
    }
}

impl N {
    /// MarshalJSON writes the number as is.
    pub fn marshal_json(&self) -> std::result::Result<Vec<u8>, gostd::Error> {
        todo!()
    }
}

impl Options {
    /// pt returns a point as two formatted numbers.
    pub(crate) fn pt(&self, p: geom::Pt) -> Vec<N> {
        todo!()
    }

    /// box returns a transform's x, y, width, and height as formatted numbers.
    pub(crate) fn box_(&self, x: &geom::GeomBox) -> Vec<N> {
        todo!()
    }
}

/// JSON renders the slide as the JSON view.
pub fn json(s: &pptx_model::Slide, o: &mut Options) -> std::result::Result<Vec<u8>, gostd::Error> {
    todo!()
}

/// ObjectJSON renders one object exactly as it appears in the JSON view's
/// objects array; o.Slide is the object's slide.
pub fn object_json(ob: &pptx_model::Object, o: &Options) -> std::result::Result<Vec<u8>, gostd::Error> {
    todo!()
}

/// layout writes the root object with one key per line and each element
/// of the objects, hazards, notes, slides and layouts arrays on its own line,
/// everything else compact.
pub(crate) fn layout(root: &Obj) -> std::result::Result<Vec<u8>, gostd::Error> {
    todo!()
}

/// notes lists what the view left out or could not read, as {at, reason}:
/// the slide's own omissions (a layout, master or theme that is missing
/// or unreadable, the slide size), at the slide. An empty list means the
/// slide was read in full. A property of one object that is not derived
/// is left out of that object, with its reason in the object's "omitted"
/// under --detail full.
pub(crate) fn notes(s: &pptx_model::Slide, _arg1: &Options) -> Vec<Rc<dyn std::any::Any>> {
    todo!()
}

/// omissions converts omissions into JSON objects with prop and reason.
pub(crate) fn omissions(om: &[pptx_model::Omission]) -> Vec<Rc<dyn std::any::Any>> {
    todo!()
}

/// jsonFill shows a fill as a JSON value.
pub(crate) fn json_fill(f: &pptx_derive::Fill, o: &Options) -> Rc<dyn std::any::Any> {
    todo!()
}

/// jsonLine shows a line as a JSON value.
pub(crate) fn json_line(l: &pptx_derive::Line, o: &Options) -> Rc<dyn std::any::Any> {
    todo!()
}

/// jsonObject converts an object into its JSON representation.
pub(crate) fn json_object(ob: &pptx_model::Object, o: &Options) -> Rc<Obj> {
    todo!()
}

/// bodyJSON shows the text body properties (show.BodyJSON, shared with the
/// body codec).
pub(crate) fn body_json(t: &pptx_model::Text, o: &Options) -> gostd::json::RawMessage {
    todo!()
}

/// jsonPicture adds a picture's SVG part, media facts, crop, fill mode,
/// fill rectangle and locks, each only where the file says it (show
/// formats them, as the picture codecs do).
pub(crate) fn json_picture(j: &Rc<Obj>, p: &pptx_model::PicProps) {
    todo!()
}

/// jsonTable adds a table's grid: cols (widths) and rows (heights) in
/// the selected units, and cells, a list of rows each a list of one
/// object per grid column: {html} (no html for a cell without a text
/// body) with column_span and row_span when above 1, or {merged: true}
/// for a cell another cell's span covers. Each is left out when it
/// cannot be read (the reason is in omitted).
pub(crate) fn json_table(j: &Rc<Obj>, t: &pptx_model::Table, o: &Options) {
    todo!()
}

/// insets shows the four body insets when all are derived.
pub(crate) fn insets(t: &pptx_model::Text, o: &Options) -> Vec<N> {
    todo!()
}

/// glueString is "s12:3", or "#17:3" when id 17 does not name exactly one
/// object on the slide (dangling, or shared by several objects).
pub(crate) fn glue_string(g: &pptx_model::Glue) -> String {
    todo!()
}
