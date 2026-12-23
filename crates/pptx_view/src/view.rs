use gostd::math;
use pptx_model::Object;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// Detail levels.
pub const DEFAULT: &str = "";

pub const SITES: &str = "sites";

pub const FULL: &str = "full";

/// Options select what a view shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Options {
    /// Detail is Default, Sites or Full.
    pub detail: String,
    /// Units is "pt" (default) or "emu".
    pub units: String,
    /// IDs limits output to these short ids and the descendants of any
    /// listed group. Empty means all.
    pub ids: Vec<String>,
    /// Region, if set, limits output to objects whose slide-space bounding
    /// box intersects x, y, w, h (in Units).
    pub region: Option<[f64; 4]>,
    /// Slide is the slide's name. With it, object ids are shown as full
    /// addresses (slide3/s17), the form a plan's `at` takes. JSON and SVG
    /// set it from the slide they render.
    pub slide: String,
    /// Base is the hash of the deck file ("sha256:<hex>"), shown first
    /// when set.
    pub base: String,
}

impl Options {
    /// addr is an object id as the views show it: the full address when the
    /// slide is known.
    pub(crate) fn addr(&self, id: &str) -> String {
        if self.slide.is_empty() || id.is_empty() {
            return id.to_string();
        }
        format!("{}/{id}", self.slide)
    }

    /// emu reports whether the selected units are EMU.
    pub(crate) fn emu(&self) -> bool {
        self.units == "emu"
    }

    /// sites reports whether the selected detail shows connection sites.
    pub(crate) fn sites(&self) -> bool {
        self.detail == SITES || self.detail == FULL
    }

    /// full reports whether the selected detail is full.
    pub(crate) fn full(&self) -> bool {
        self.detail == FULL
    }

    /// unitName is the units label shown in both views.
    pub(crate) fn unit_name(&self) -> &'static str {
        if self.emu() { "emu" } else { "pt" }
    }

    /// num formats an EMU value in the selected units.
    pub(crate) fn num(&self, emu: f64) -> String {
        pptx_derive::format_num(if self.emu() {
            emu
        } else {
            emu / pptx_model::EMU_PER_POINT as f64
        })
    }

    /// toEMU converts a value in the selected units to EMU.
    pub(crate) fn to_emu(&self, v: f64) -> f64 {
        if self.emu() {
            v
        } else {
            v * pptx_model::EMU_PER_POINT as f64
        }
    }
}

/// rot formats a rotation in degrees.
pub(crate) fn rot(d: f64) -> String {
    pptx_derive::format_num(d)
}

/// Select returns the objects chosen by o.IDs (with their descendants), in
/// document order; every object when o.IDs is empty.
pub fn select(s: &pptx_model::Slide, ids: &[String]) -> Vec<Rc<Object>> {
    selected(
        s,
        &Options {
            ids: ids.to_vec(),
            ..Default::default()
        },
    )
}

/// selected returns the objects to show, in document order.
pub(crate) fn selected(s: &pptx_model::Slide, o: &Options) -> Vec<Rc<Object>> {
    let objects = get(&s.objects);
    let by_id: HashMap<&str, &Rc<Object>> = objects.iter().map(|ob| (ob.id.as_str(), ob)).collect();
    // An id is given as shown (slide3/s12) or short (s12).
    let ids: HashSet<&str> = o
        .ids
        .iter()
        .map(|id| id.split_once('/').map_or(id.as_str(), |(_, short)| short))
        .collect();
    let in_ids = |ob: &Rc<Object>| {
        if ids.is_empty() {
            return true;
        }
        let mut p = Some(ob);
        while let Some(ob) = p {
            if ids.contains(ob.id.as_str()) {
                return true;
            }
            if ob.parent.is_empty() {
                break;
            }
            p = by_id.get(ob.parent.as_str()).copied();
        }
        false
    };
    objects
        .iter()
        .filter(|ob| in_ids(ob) && o.region.is_none_or(|r| intersects(ob, o, r)))
        .cloned()
        .collect()
}

/// intersects reports whether an object's placed box intersects the selected region r.
pub(crate) fn intersects(ob: &Object, o: &Options, r: [f64; 4]) -> bool {
    let (Some(_), Some(stored)) = (&ob.box_, &ob.stored) else {
        return false;
    };
    let c = pptx_derive::corners(
        pptx_derive::Placed {
            m: ob.m,
            ..Default::default()
        },
        stored.w,
        stored.h,
    );
    let (mut min_x, mut min_y) = (f64::INFINITY, f64::INFINITY);
    let (mut max_x, mut max_y) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in c {
        (min_x, max_x) = (math::min(min_x, p.x), math::max(max_x, p.x));
        (min_y, max_y) = (math::min(min_y, p.y), math::max(max_y, p.y));
    }
    let [rx, ry, rw, rh] = r.map(|v| o.to_emu(v));
    max_x >= rx && min_x <= rx + rw && max_y >= ry && min_y <= ry + rh
}

/// adjValue shows an adjust formula as the views show it.
pub(crate) fn adj_value(f: &str) -> String {
    pptx_show::adj_value(f)
}

/// isConnectorShape reports whether an object is shown with endpoints
/// rather than a box.
pub(crate) fn is_connector_shape(ob: &Object) -> bool {
    ob.kind == pptx_model::CONNECTOR
}

/// slideOmits reports whether the slide records an omission of prop.
pub(crate) fn slide_omits(s: &pptx_model::Slide, prop: &str) -> bool {
    s.omitted.borrow().iter().any(|x| x.prop == prop)
}

/// flipName is "h", "v", "hv" or "".
pub(crate) fn flip_name(x: &geom::GeomBox) -> &'static str {
    match (x.flip_h, x.flip_v) {
        (true, true) => "hv",
        (true, false) => "h",
        (false, true) => "v",
        (false, false) => "",
    }
}

/// data_value is a JSON value as a data attribute holds it: a string
/// without its quotes, any other value as JSON.
pub(crate) fn data_value(v: &gostd::json::RawMessage) -> String {
    gostd::json::parse_string(v).unwrap_or_else(|_| v.as_str().to_string())
}

/// get returns a copy of a cell's value, so that no borrow is held.
pub(crate) fn get<T: Clone>(c: &std::cell::RefCell<T>) -> T {
    c.borrow().clone()
}
