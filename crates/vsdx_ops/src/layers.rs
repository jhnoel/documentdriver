use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// LayerSpec is one layer of page.set's layers, in read's form
/// (docs/contract.md §3, Layers): id as read shows it (taken and not
/// used: a layer is matched by index), the index of an existing layer
/// (absent for a new layer), and the members to set (nil keeps the
/// stored value on an existing layer; on a new one Visible and Print
/// default to true and Lock to false, as Visio adds a layer), and the
/// layer's colour (nil keeps it; a new layer has none).
#[derive(Clone, Default)]
#[derive(godrive::Plan)]
pub struct LayerSpec {
    #[tag(go = "ID")]
    pub id: String,
    #[tag(go = "Index")]
    pub index: Option<i64>,
    #[tag(go = "Name")]
    pub name: Option<String>,
    #[tag(go = "Visible")]
    pub visible: Option<bool>,
    #[tag(go = "Print")]
    pub print: Option<bool>,
    #[tag(go = "Lock")]
    pub lock: Option<bool>,
    #[tag(go = "Color")]
    pub color: Option<Rc<LayerColorSpec>>,
}

/// LayerColorSpec is a layer's colour in page.set's layers: None
/// ("none") stores Color 255, a layer with no colour, whose shapes keep
/// their own; otherwise Hex (#RRGGBB, upper case) with Transparency in
/// percent, 0 to 100 (0 when not given).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LayerColorSpec {
    pub none: bool,
    pub hex: String,
    pub transparency: f64,
}

/// layerFields are the members a layer object takes, for the
/// unknown-field hint.
pub(crate) static LAYER_FIELDS: &'static [&'static str] = &["id", "name", "index", "visible", "print", "lock", "color"];

/// decodeLayers decodes page.set's layers: an array (possibly empty)
/// of layer objects. A value of another form, an item that is not an
/// object, an unknown member and a member of the wrong type are
/// invalid_plan faults; an empty name or one with a control
/// character, a negative index, an index given twice and a new layer
/// (no index) without a name are invalid_operation faults at the
/// member, all reported together.
pub(crate) fn decode_layers(v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) -> Option<Vec<LayerSpec>> {
    todo!()
}

/// decodeLayerColor decodes a layer's color at path: "none", a string
/// "#RRGGBB", or {"hex": "#RRGGBB", "transparency": percent}. Another
/// JSON kind, an unknown member or a missing hex is an invalid_plan
/// fault; a hex that is not #RRGGBB, another string, and a
/// transparency that is not from 0 to 100 are invalid_operation faults
/// at the member. It returns nil after a fault.
pub(crate) fn decode_layer_color(v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) -> Option<Rc<LayerColorSpec>> {
    todo!()
}

/// layerNameOK reports whether s may be stored as a layer's Name: not
/// empty, and no control character (XML cannot store most of them, and
/// a layer address must not hide them).
pub(crate) fn layer_name_ok(s: &str) -> bool {
    todo!()
}

/// decodeLayerMembers decodes object.set's and object.add's layers: an
/// array (possibly empty) of layer addresses as read shows them
/// (page0/layer:Connector, or $name/layer:Connector). A value of
/// another form and an item that is not a string are invalid_plan
/// faults; an item that is not a layer address and an address given
/// twice, and one holding a character XML cannot store, are
/// invalid_operation faults at the item.
pub(crate) fn decode_layer_members(v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) -> Option<Vec<String>> {
    todo!()
}

/// layerAddressOK reports whether s has the form of a layer address: a
/// page layer (vsd.Parse gives KindLayer), or a $name alias followed by
/// /layer:<name>.
pub(crate) fn layer_address_ok(s: &str) -> bool {
    todo!()
}
