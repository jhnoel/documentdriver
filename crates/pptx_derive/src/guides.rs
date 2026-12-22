use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// guide is one shape guide: a name and its formula, as written.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Guide {
    pub(crate) name: String,
    pub(crate) fmla: String,
}

/// cxnDef is one connection site of a preset: angle and position, as guide
/// references.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct CxnDef {
    pub(crate) ang: String,
    pub(crate) x: String,
    pub(crate) y: String,
}

/// pathCmd is one path command (moveTo, lnTo, cubicBezTo, quadBezTo, arcTo,
/// close) with its points as guide references.
///
/// (Go: `pathCmd`)
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct PathCmdInner {
    pub(crate) op: String,
    pub(crate) pts: Vec<[String; 2]>,
}

/// pathDef is one path of a preset geometry, with its coordinate space.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct PathDef {
    pub(crate) w: String,
    pub(crate) h: String,
    pub(crate) cmds: Vec<PathCmdInner>,
}

/// presetDef is the extract of one preset from presetShapeDefinitions.xml.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct PresetDef {
    pub(crate) av: Vec<Guide>,
    pub(crate) gd: Vec<Guide>,
    pub(crate) cxn: Vec<CxnDef>,
    pub(crate) paths: Vec<PathDef>,
}

/// Adjust is an adjust value as stored in a shape's avLst: the guide name
/// and its formula (normally "val N").
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Adjust {
    pub name: String,
    pub fmla: String,
}

/// Guides holds evaluated shape guides for one shape size.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Guides {
    pub(crate) w: f64,
    pub(crate) h: f64,
    pub(crate) vals: std::collections::BTreeMap<String, f64>,
}

/// angle units: 60000ths of a degree.
pub(crate) const ANGLE_UNIT: f64 = 60000.0;

/// NewGuides evaluates the builtin guides for a shape of width w and height
/// h (any consistent unit, normally EMU), then the adjust values (defaults
/// in av, replaced by the shape's own values in adj, matched by name), then
/// the formulas in gd, in order.
pub(crate) fn new_guides(w: f64, h: f64, av: &[Guide], adj: &[Adjust], gd: &[Guide]) -> std::result::Result<Guides, gostd::Error> {
    todo!()
}

impl Guides {
    /// define evaluates a guide formula and stores its value.
    pub(crate) fn define(&mut self, name: &str, fmla: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Value returns a guide reference's value: a guide or builtin name, or an
    /// integer literal.
    pub fn value(&self, ref_: &str) -> std::result::Result<f64, gostd::Error> {
        todo!()
    }

    /// Eval evaluates one formula of the DrawingML shape-guide language
    /// (ECMA-376 Part 1, 20.1.10.56 ST_GeomGuideFormula). Angles are in
    /// 60000ths of a degree.
    pub fn eval(&self, fmla: &str) -> std::result::Result<f64, gostd::Error> {
        todo!()
    }

    /// Point evaluates a pair of guide references.
    pub fn point(&self, p: &[String; 2]) -> std::result::Result<geom::Pt, gostd::Error> {
        todo!()
    }
}

/// HasSiteTable reports whether prst is in the connection-site table.
pub fn has_site_table(prst: &str) -> bool {
    todo!()
}

/// SitePresets lists the presets in the connection-site table.
pub fn site_presets() -> Vec<String> {
    todo!()
}
