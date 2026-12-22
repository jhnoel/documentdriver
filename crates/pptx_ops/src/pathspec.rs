use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// PathSpec is a custom geometry's paths in the views' form: a string in
/// the SVG path subset (M L H V C Q Z, absolute or relative) for one path
/// with the default fill and stroke, or an array of {"d", "fill",
/// "stroke"} objects, one per a:path. Coordinates are in the plan's units,
/// relative to the shape's slide-space box (its top-left before rotation
/// and flips), as the read view shows them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct PathSpec {
    #[tag(go = "Items")]
    pub items: Vec<PathItemSpec>,
}

/// PathItemSpec is one path of a PathSpec.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct PathItemSpec {
    #[tag(json = "d")]
    pub d: String,
    #[tag(json = "fill")]
    pub fill: Opt<String>,
    #[tag(json = "stroke")]
    pub stroke: Opt<bool>,
}

impl PathSpec {
    /// DecodePlan implements cli.PlanDecoder: a path string, or a list of
    /// {d, fill, stroke}, with the path of any fault inside it.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }

    /// value parses the paths into the codec's value, lengths in EMU.
    pub(crate) fn value(&self, u: &pptx_ops_prop::Units) -> std::result::Result<pptx_ops_prop::PathVal, gostd::Error> {
        todo!()
    }
}

/// CustomSpec is a custom geometry's lists in the views' form ("custom"
/// in --detail full): av and gd as [name, formula] pairs, ah as handles
/// ({"ahXY": {attributes}, "pos": [x, y]}), cxn as [angle, x, y] sites and
/// rect as [l, t, r, b]. Coordinates and angles are numbers (the plan's
/// units relative to the box; degrees) or guide names (strings). Adjust
/// values, guides and handles are read-only: they are written back as
/// shown. A key left out keeps the list shown (as other fields do); an
/// empty array empties a list.
#[derive(Clone, Debug, Default, PartialEq)]
#[derive(godrive::Plan)]
pub struct CustomSpec {
    #[tag(json = "av")]
    pub av: Opt<Vec<[String; 2]>>,
    #[tag(json = "gd")]
    pub gd: Opt<Vec<[String; 2]>>,
    #[tag(json = "ah")]
    pub ah: Opt<gostd::json::RawMessage>,
    #[tag(json = "cxn")]
    pub cxn: Opt<Vec<[gostd::json::RawMessage; 3]>>,
    #[tag(json = "rect")]
    pub rect: Opt<[gostd::json::RawMessage; 4]>,
}

impl CustomSpec {
    /// value converts the lists into the codec's value, lengths in EMU.
    pub(crate) fn value(&self, u: &pptx_ops_prop::Units, base: &pptx_derive::ShownCustom) -> std::result::Result<pptx_derive::ShownCustom, gostd::Error> {
        todo!()
    }
}

/// handles reads the ah list keeping each handle's attribute order, so it
/// can be compared with the list as written.
pub(crate) fn handles(raw: &gostd::json::RawMessage) -> std::result::Result<Vec<pptx_derive::Handle>, gostd::Error> {
    todo!()
}
