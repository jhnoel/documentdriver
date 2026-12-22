use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// pageJSON is one page as read shows it, with keys in the golden layout order.
#[derive(Clone, Default)]
#[derive(godrive::ToJson)]
pub(crate) struct PageJSON {
    #[tag(json = "base")]
    pub base: String,
    #[tag(json = "page")]
    pub page: String,
    #[tag(json = "name")]
    pub name: String,
    #[tag(json = "units")]
    pub units: String,
    #[tag(json = "size,omitempty")]
    pub size: Vec<gostd::json::Number>,
    #[tag(json = "orientation,omitempty")]
    pub orientation: String,
    #[tag(json = "print_orientation,omitempty")]
    pub print_orientation: String,
    #[tag(json = "background,omitempty")]
    pub background: bool,
    #[tag(json = "background_page,omitempty")]
    pub background_page: String,
    #[tag(json = "layers")]
    pub layers: Vec<LayerJSON>,
    #[tag(json = "objects")]
    pub objects: Vec<ObjectJSON>,
    #[tag(json = "connections")]
    pub connections: Vec<ConnectionJSON>,
    #[tag(json = "hazards")]
    pub hazards: Vec<HazardJSON>,
    #[tag(json = "notes")]
    pub notes: Vec<Note>,
}

/// layerJSON is one page layer as read shows it.
#[derive(Clone, Default)]
#[derive(godrive::ToJson)]
pub(crate) struct LayerJSON {
    #[tag(json = "id")]
    pub id: String,
    #[tag(json = "name")]
    pub name: String,
    #[tag(json = "index")]
    pub index: i64,
    #[tag(json = "visible")]
    pub visible: bool,
    #[tag(json = "print")]
    pub print: bool,
    #[tag(json = "lock,omitempty")]
    pub lock: bool,
    /// Color is the layer's colour, absent when it has none.
    #[tag(json = "color,omitempty")]
    pub color: Option<LayerColorJSON>,
}

/// layerColorJSON is a layer's colour as read shows it: the colour and
/// its transparency in percent, absent when 0.
#[derive(Clone, Debug, Default, PartialEq)]
#[derive(godrive::ToJson)]
pub(crate) struct LayerColorJSON {
    #[tag(json = "hex")]
    pub hex: String,
    #[tag(json = "transparency,omitempty")]
    pub transparency: gostd::json::Number,
}

/// connectionJSON is one connector's glue as read shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub(crate) struct ConnectionJSON {
    #[tag(json = "connector")]
    pub connector: String,
    #[tag(json = "from,omitempty")]
    pub from: String,
    #[tag(json = "to,omitempty")]
    pub to: String,
    #[tag(json = "from_glue,omitempty")]
    pub from_glue: String,
    #[tag(json = "to_glue,omitempty")]
    pub to_glue: String,
}

/// hazardJSON is one page hazard as read shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub(crate) struct HazardJSON {
    #[tag(json = "kind")]
    pub kind: String,
    #[tag(json = "id")]
    pub id: String,
    #[tag(json = "detail")]
    pub detail: String,
}

/// pageHeadJSON is a page result up to and including its layers:
/// the head of the streamed page output, marshalled on its own so
/// the objects can be written one by one into the same buffer.
#[derive(Clone, Default)]
#[derive(godrive::ToJson)]
pub(crate) struct PageHeadJSON {
    #[tag(json = "base")]
    pub base: String,
    #[tag(json = "page")]
    pub page: String,
    #[tag(json = "name")]
    pub name: String,
    #[tag(json = "units")]
    pub units: String,
    #[tag(json = "size,omitempty")]
    pub size: Vec<gostd::json::Number>,
    #[tag(json = "orientation,omitempty")]
    pub orientation: String,
    #[tag(json = "print_orientation,omitempty")]
    pub print_orientation: String,
    #[tag(json = "background,omitempty")]
    pub background: bool,
    #[tag(json = "background_page,omitempty")]
    pub background_page: String,
    #[tag(json = "layers")]
    pub layers: Vec<LayerJSON>,
}

/// pageTailJSON is a page result's connections, hazards and notes:
/// the tail of the streamed page output, marshalled on its own.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub(crate) struct PageTailJSON {
    #[tag(json = "connections")]
    pub connections: Vec<ConnectionJSON>,
    #[tag(json = "hazards")]
    pub hazards: Vec<HazardJSON>,
    #[tag(json = "notes")]
    pub notes: Vec<Note>,
}

/// hexJSON is a colour as read shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub(crate) struct HexJSON {
    #[tag(json = "hex")]
    pub hex: String,
}

/// patternJSON is a pattern fill as read shows it (docs/contract.md §3,
/// Pattern fills): the foreground colour, the pattern's name or stored
/// number, and the background, a colour or "none" (left out when not
/// derived).
#[derive(Clone, Default)]
#[derive(godrive::ToJson)]
pub(crate) struct PatternJSON {
    #[tag(json = "hex")]
    pub hex: String,
    #[tag(json = "pattern")]
    pub pattern: String,
    #[tag(json = "bg,omitempty")]
    pub bg: gostd::json::Value,
}

/// lineJSON is a line as read shows it.
#[derive(Clone, Default)]
#[derive(godrive::ToJson)]
pub(crate) struct LineJSON {
    #[tag(json = "w,omitempty")]
    pub w: gostd::json::Number,
    #[tag(json = "color,omitempty")]
    pub color: Option<HexJSON>,
    #[tag(json = "dash,omitempty")]
    pub dash: String,
    #[tag(json = "begin,omitempty")]
    pub begin: Option<LineEndJSON>,
    #[tag(json = "end,omitempty")]
    pub end: Option<LineEndJSON>,
}

/// lineEndJSON is one arrowhead as read shows it (docs/contract.md §3).
#[derive(Clone, Debug, Default, PartialEq)]
#[derive(godrive::ToJson)]
pub(crate) struct LineEndJSON {
    #[tag(json = "arrow")]
    pub arrow: String,
    #[tag(json = "size,omitempty")]
    pub size: gostd::json::Number,
}

/// mediaJSON is a picture's media facts as read shows them (§8).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub(crate) struct MediaJSON {
    #[tag(json = "type")]
    pub type_: String,
    #[tag(json = "bytes")]
    pub bytes: i64,
    #[tag(json = "sha256")]
    pub sha256: String,
    #[tag(json = "px,omitempty")]
    pub px: Vec<i64>,
}

/// shadowJSON is a shadow as read shows it (docs/contract.md §8).
#[derive(Clone, Default)]
#[derive(godrive::ToJson)]
pub(crate) struct ShadowJSON {
    #[tag(json = "color,omitempty")]
    pub color: Option<HexJSON>,
    #[tag(json = "transparency,omitempty")]
    pub transparency: gostd::json::Number,
    #[tag(json = "offset,omitempty")]
    pub offset: Vec<gostd::json::Number>,
}

/// gluedJSON is one non-end Connect row as read shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub(crate) struct GluedJSON {
    #[tag(json = "cell")]
    pub cell: String,
    #[tag(json = "to")]
    pub to: String,
}

/// dateJSON is a date prop value as read shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub(crate) struct DateJSON {
    #[tag(json = "date")]
    pub date: String,
}

/// propJSON is one shape data row as read shows it.
#[derive(Clone)]
#[derive(godrive::ToJson)]
pub(crate) struct PropJSON {
    #[tag(json = "id")]
    pub id: String,
    #[tag(json = "label")]
    pub label: String,
    #[tag(json = "type")]
    pub type_: String,
    /// absent, never null, when there is none (§4)
    #[tag(json = "value,omitzero")]
    pub value: gostd::json::Value,
    #[tag(json = "format,omitempty")]
    pub format: String,
    #[tag(json = "unit,omitempty")]
    pub unit: String,
    #[tag(json = "hidden,omitempty")]
    pub hidden: bool,
    #[tag(json = "linked,omitempty")]
    pub linked: bool,
}

/// hyperlinkJSON is one hyperlink as read shows it in hyperlinks: the
/// row name, then each text cell that is not empty and each boolean
/// cell that is true (docs/contract.md §8).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub(crate) struct HyperlinkJSON {
    #[tag(json = "name")]
    pub name: String,
    #[tag(json = "address,omitempty")]
    pub address: String,
    #[tag(json = "sub_address,omitempty")]
    pub sub_address: String,
    #[tag(json = "description,omitempty")]
    pub description: String,
    #[tag(json = "extra_info,omitempty")]
    pub extra_info: String,
    #[tag(json = "frame,omitempty")]
    pub frame: String,
    #[tag(json = "sort_key,omitempty")]
    pub sort_key: String,
    #[tag(json = "new_window,omitempty")]
    pub new_window: bool,
    #[tag(json = "default,omitempty")]
    pub default: bool,
    #[tag(json = "invisible,omitempty")]
    pub invisible: bool,
}

/// cellJSON is one stored cell as --detail full shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub(crate) struct CellJSON {
    #[tag(json = "n")]
    pub n: String,
    #[tag(json = "v")]
    pub v: String,
    #[tag(json = "u,omitempty")]
    pub u: String,
    #[tag(json = "f,omitempty")]
    pub f: String,
}

/// omissionJSON is one omitted property as --detail full shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub(crate) struct OmissionJSON {
    #[tag(json = "prop")]
    pub prop: String,
    #[tag(json = "reason")]
    pub reason: String,
}

/// objectJSON is one object as read shows it, with keys in the golden layout order.
#[derive(Clone, Default)]
#[derive(godrive::ToJson)]
pub(crate) struct ObjectJSON {
    #[tag(json = "id")]
    pub id: String,
    #[tag(json = "kind")]
    pub kind: String,
    #[tag(json = "type,omitempty")]
    pub type_: String,
    #[tag(json = "name,omitempty")]
    pub name: String,
    #[tag(json = "name_u,omitempty")]
    pub name_u: String,
    #[tag(json = "master,omitempty")]
    pub master: String,
    #[tag(json = "parent,omitempty")]
    pub parent: String,
    #[tag(json = "hidden,omitempty")]
    pub hidden: bool,
    #[tag(json = "box,omitempty")]
    pub box_: Vec<gostd::json::Number>,
    #[tag(json = "rot,omitempty")]
    pub rot: gostd::json::Number,
    #[tag(json = "flip_h,omitempty")]
    pub flip_h: bool,
    #[tag(json = "flip_v,omitempty")]
    pub flip_v: bool,
    #[tag(json = "geom,omitempty")]
    pub geom: String,
    #[tag(json = "closed,omitempty")]
    pub closed: bool,
    #[tag(json = "points,omitempty")]
    pub points: Vec<Vec<gostd::json::Number>>,
    #[tag(json = "paths,omitempty")]
    pub paths: Vec<PathJSON>,
    #[tag(json = "from,omitempty")]
    pub from: Vec<gostd::json::Number>,
    #[tag(json = "to,omitempty")]
    pub to: Vec<gostd::json::Number>,
    #[tag(json = "from_glue,omitempty")]
    pub from_glue: String,
    #[tag(json = "to_glue,omitempty")]
    pub to_glue: String,
    #[tag(json = "glued,omitempty")]
    pub glued: Vec<GluedJSON>,
    #[tag(json = "fill,omitempty")]
    pub fill: gostd::json::Value,
    #[tag(json = "line,omitempty")]
    pub line: gostd::json::Value,
    #[tag(json = "shadow,omitempty")]
    pub shadow: Option<ShadowJSON>,
    #[tag(json = "text_block,omitempty")]
    pub text_block: Option<TextBlockJSON>,
    #[tag(json = "image,omitempty")]
    pub image: String,
    #[tag(json = "media,omitempty")]
    pub media: Option<MediaJSON>,
    #[tag(json = "crop,omitempty")]
    pub crop: Vec<gostd::json::Number>,
    #[tag(json = "html,omitempty")]
    pub html: String,
    #[tag(json = "text,omitempty")]
    pub text: String,
    #[tag(json = "props,omitempty")]
    pub props: Vec<PropJSON>,
    #[tag(json = "hyperlinks,omitempty")]
    pub hyperlinks: Vec<HyperlinkJSON>,
    #[tag(json = "layers,omitempty")]
    pub layers: Vec<String>,
    #[tag(json = "sites,omitempty")]
    pub sites: Vec<Vec<gostd::json::Number>>,
    #[tag(json = "z,omitempty")]
    pub z: Option<i64>,
    #[tag(json = "origins,omitempty")]
    pub origins: std::collections::BTreeMap<String, String>,
    #[tag(json = "cells,omitempty")]
    pub cells: Vec<CellJSON>,
    #[tag(json = "omitted,omitempty")]
    pub omitted: Vec<OmissionJSON>,
}

/// Page reads one page (or master, for an address master<N>) as JSON in
/// the layout pptx read --slide uses: base, page, name, units, size,
/// orientation, background, background_page, layers, objects,
/// connections, hazards, notes. Chunk R2. Page is the bytes.Buffer
/// wrapper over WritePage, for tests and goldens; the CLI streams
/// through WritePage itself (chunk RM3).
pub fn page(input: &[u8], base: &str, address: &str, o: &Options) -> std::result::Result<Vec<u8>, gostd::Error> {
    todo!()
}

/// lengthNum formats a length in view points in the selected units.
pub(crate) fn length_num(pts: f64, in_: bool) -> gostd::json::Number {
    todo!()
}

/// boxJSON formats a view box in the selected units.
pub(crate) fn box_json(b: Option<&geom::GeomBox>, in_: bool) -> Vec<gostd::json::Number> {
    todo!()
}

/// pointJSON formats a view point in the selected units.
pub(crate) fn point_json(p: Option<&geom::Pt>, in_: bool) -> Vec<gostd::json::Number> {
    todo!()
}

/// storedMaster returns the master address the shape element itself
/// stores, "" when it stores none: the StoredMaster the walk set, so
/// it needs no node (Page releases the nodes before marshalling).
pub(crate) fn stored_master(obj: Option<&vsdx_model::Object>) -> String {
    todo!()
}

/// fillJSON shows a fill as read shows it: nil for a fill not derived
/// or one read leaves out (Unshown, named in omitted).
pub(crate) fn fill_json(p: Option<&vsdx_model::Paint>) -> Option<Rc<dyn std::any::Any>> {
    todo!()
}

/// lineJSONOf shows a line as read shows it.
pub(crate) fn line_json_of(l: Option<&vsdx_model::Line>, in_: bool) -> Option<Rc<dyn std::any::Any>> {
    todo!()
}

/// lineEndJSONOf shows one arrowhead, nil when there is none.
pub(crate) fn line_end_json_of(e: Option<&vsdx_model::LineEnd>) -> Option<LineEndJSON> {
    todo!()
}

/// shadowJSONOf shows a shadow, nil when there is none.
pub(crate) fn shadow_json_of(s: Option<&vsdx_model::Shadow>, in_: bool) -> Option<ShadowJSON> {
    todo!()
}

/// pathJSON is one path of a polyline or curve of several paths, as
/// read shows it in paths: its points, and closed when it is closed.
#[derive(Clone, Debug, Default, PartialEq)]
#[derive(godrive::ToJson)]
pub(crate) struct PathJSON {
    #[tag(json = "points")]
    pub points: Vec<Vec<gostd::json::Number>>,
    #[tag(json = "closed,omitempty")]
    pub closed: bool,
}

/// textBlockJSON is an object's text block as read shows it.
#[derive(Clone, Default)]
#[derive(godrive::ToJson)]
pub(crate) struct TextBlockJSON {
    #[tag(json = "box,omitempty")]
    pub box_: Vec<gostd::json::Number>,
    #[tag(json = "angle,omitempty")]
    pub angle: gostd::json::Number,
    #[tag(json = "valign,omitempty")]
    pub v_align: String,
    #[tag(json = "margins,omitempty")]
    pub margins: Vec<gostd::json::Number>,
    #[tag(json = "background,omitempty")]
    pub background: gostd::json::Value,
}

/// textBgJSON is a text background colour: hex, and its transparency
/// in percent when not 0.
#[derive(Clone, Debug, Default, PartialEq)]
#[derive(godrive::ToJson)]
pub(crate) struct TextBgJSON {
    #[tag(json = "hex")]
    pub hex: String,
    #[tag(json = "transparency,omitempty")]
    pub transparency: gostd::json::Number,
}

/// textBlockJSONOf shows a text block: box (the block's place on the
/// page) and angle (when not 0) in the selected units, valign, margins
/// and background "none" or {hex, transparency}, each when derived.
pub(crate) fn text_block_json_of(tb: &vsdx_model::TextBlockInfo, in_: bool) -> TextBlockJSON {
    todo!()
}

/// propValue shows a shape data value as read shows it.
pub(crate) fn prop_value(v: &dyn std::any::Any) -> Rc<dyn std::any::Any> {
    todo!()
}

/// objectJSONOf converts one model object into its read form.
pub(crate) fn object_json_of(obj: Option<&vsdx_model::Object>, in_: bool, full: bool) -> ObjectJSON {
    todo!()
}

/// selectObjects returns the objects of p kept by o.IDs and o.Region, in paint order.
pub(crate) fn select_objects(p: &vsdx_model::Page, o: &Options) -> Vec<Rc<vsdx_model::Object>> {
    todo!()
}

/// shortID returns the part of address after the last slash, the short id.
pub(crate) fn short_id(id: &str) -> String {
    todo!()
}

/// inIDs reports whether obj or any of its ancestors is in ids.
pub(crate) fn in_ids(obj: &vsdx_model::Object, ids: &std::collections::BTreeMap<String, bool>, by_id: &std::collections::BTreeMap<String, Rc<vsdx_model::Object>>) -> bool {
    todo!()
}

/// intersects reports whether an object's box intersects the selected region.
pub(crate) fn intersects(obj: &vsdx_model::Object, o: &Options) -> bool {
    todo!()
}
