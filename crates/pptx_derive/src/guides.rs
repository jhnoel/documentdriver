use crate::*;
use gostd::fmt::q;
use gostd::{errorf, math};
use std::collections::{BTreeMap, HashMap};
use std::f64::consts::PI;

/// guide is one shape guide: a name and its formula, as written.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Guide<'a> {
    pub(crate) name: &'a str,
    pub(crate) fmla: &'a str,
}

/// cxnDef is one connection site of a preset: angle and position, as guide
/// references.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CxnDef<'a> {
    pub(crate) ang: &'a str,
    pub(crate) x: &'a str,
    pub(crate) y: &'a str,
}

/// One path of a preset geometry: the points of each of its commands
/// (moveTo, lnTo, cubicBezTo, close) as guide references. No tabulated path
/// has a coordinate space of its own.
///
/// (Go: `pathDef`)
pub(crate) type PathDef = &'static [&'static [[&'static str; 2]]];

/// presetDef is the extract of one preset from presetShapeDefinitions.xml.
/// cxn is empty for a preset outside the site table, paths for one that is
/// not a connector.
#[derive(Debug)]
pub(crate) struct PresetDef {
    pub(crate) av: &'static [Guide<'static>],
    pub(crate) gd: &'static [Guide<'static>],
    pub(crate) cxn: &'static [CxnDef<'static>],
    pub(crate) paths: &'static [PathDef],
}

/// Adjust is an adjust value as stored in a shape's avLst: the guide name
/// and its formula (normally "val N").
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Adjust {
    pub name: String,
    pub fmla: String,
}

/// Guides holds evaluated shape guides for one shape size: those defined, by
/// name, over the builtin ones, which follow from the size.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Guides<'a> {
    pub(crate) w: f64,
    pub(crate) h: f64,
    pub(crate) vals: BTreeMap<&'a str, f64>,
}

/// ANGLE_UNIT for float arithmetic.
///
/// (Go: `angleUnit`)
pub(crate) const ANGLE_UNIT_F: f64 = 60000.0;

/// NewGuides evaluates the builtin guides for a shape of width w and height
/// h (any consistent unit, normally EMU), then the adjust values (defaults
/// in av, replaced by the shape's own values in adj, matched by name), then
/// the formulas in gd, in order.
pub(crate) fn new_guides<'a>(
    w: f64,
    h: f64,
    av: &[Guide<'a>],
    adj: &[Adjust],
    gd: &[Guide<'a>],
) -> std::result::Result<Guides<'a>, gostd::Error> {
    let mut g = Guides {
        w,
        h,
        vals: BTreeMap::new(),
    };
    let set: HashMap<&str, &str> = adj
        .iter()
        .map(|a| (a.name.as_str(), a.fmla.as_str()))
        .collect();
    for a in av {
        g.define(a.name, set.get(a.name).unwrap_or(&a.fmla))?;
    }
    for d in gd {
        g.define(d.name, d.fmla)?;
    }
    Ok(g)
}

/// builtin is the value of the builtin guide name for a shape of width w and
/// height h, None for another name.
fn builtin(name: &str, w: f64, h: f64) -> Option<f64> {
    let ss = || math::min(w, h);
    Some(match name {
        "l" => 0.0,
        "t" => 0.0,
        "r" => w,
        "b" => h,
        "w" => w,
        "h" => h,
        "hc" => w / 2.0,
        "vc" => h / 2.0,
        "ls" => math::max(w, h),
        "ss" => ss(),
        "wd2" => w / 2.0,
        "wd3" => w / 3.0,
        "wd4" => w / 4.0,
        "wd5" => w / 5.0,
        "wd6" => w / 6.0,
        "wd8" => w / 8.0,
        "wd10" => w / 10.0,
        "wd12" => w / 12.0,
        "wd32" => w / 32.0,
        "hd2" => h / 2.0,
        "hd3" => h / 3.0,
        "hd4" => h / 4.0,
        "hd5" => h / 5.0,
        "hd6" => h / 6.0,
        "hd8" => h / 8.0,
        "hd10" => h / 10.0,
        "ssd2" => ss() / 2.0,
        "ssd4" => ss() / 4.0,
        "ssd6" => ss() / 6.0,
        "ssd8" => ss() / 8.0,
        "ssd16" => ss() / 16.0,
        "ssd32" => ss() / 32.0,
        "cd2" => 10800000.0,
        "cd3" => 7200000.0,
        "cd4" => 5400000.0,
        "cd8" => 2700000.0,
        "3cd4" => 16200000.0,
        "3cd8" => 8100000.0,
        "5cd8" => 13500000.0,
        "7cd8" => 18900000.0,
        _ => return None,
    })
}

impl<'a> Guides<'a> {
    /// define evaluates a guide formula and stores its value, which must be
    /// finite.
    pub(crate) fn define(
        &mut self,
        name: &'a str,
        fmla: &str,
    ) -> std::result::Result<(), gostd::Error> {
        let v = self
            .eval(fmla)
            .map_err(|err| errorf!(wrap err; "guide {name}: {err}"))?;
        if !finite(&[v]) {
            return Err(errorf!("guide {name}: {}: result is not finite", q(fmla)));
        }
        self.vals.insert(name, v);
        Ok(())
    }

    /// Value returns a guide reference's value: a guide or builtin name, or a
    /// finite literal.
    pub fn value(&self, ref_: &str) -> std::result::Result<f64, gostd::Error> {
        if let Some(v) = self
            .vals
            .get(ref_)
            .copied()
            .or_else(|| builtin(ref_, self.w, self.h))
        {
            return Ok(v);
        }
        match gostd::strconv::parse_float(ref_, 64) {
            Ok(f) if finite(&[f]) => Ok(f),
            _ => Err(errorf!("unknown guide {}", q(ref_))),
        }
    }

    /// Eval evaluates one formula of the DrawingML shape-guide language
    /// (ECMA-376 Part 1, 20.1.10.56 ST_GeomGuideFormula). Angles are in
    /// 60000ths of a degree.
    pub fn eval(&self, fmla: &str) -> std::result::Result<f64, gostd::Error> {
        let f = gostd::strings::fields(fmla);
        let Some(&op) = f.first() else {
            return Err(errorf!("empty formula"));
        };
        let n = match op {
            "abs" | "sqrt" | "val" => 1,
            "at2" | "cos" | "max" | "min" | "sin" | "tan" => 2,
            "*/" | "+-" | "+/" | "?:" | "cat2" | "mod" | "pin" | "sat2" => 3,
            _ => return Err(errorf!("unknown operator {}", q(op))),
        };
        if f.len() - 1 != n {
            return Err(errorf!("{}: want {n} arguments", q(fmla)));
        }
        let mut a = [0.0f64; 3];
        for (v, r) in a.iter_mut().zip(&f[1..]) {
            *v = self.value(r)?;
        }
        let rad = |x: f64| x / ANGLE_UNIT_F * PI / 180.0;
        let deg = |r: f64| r * 180.0 / PI * ANGLE_UNIT_F;
        Ok(match op {
            "*/" | "+/" if a[2] == 0.0 => return Err(errorf!("{}: division by zero", q(fmla))),
            "*/" => a[0] * a[1] / a[2],
            "+-" => a[0] + a[1] - a[2],
            "+/" => (a[0] + a[1]) / a[2],
            "?:" if a[0] > 0.0 => a[1],
            "?:" => a[2],
            "abs" => a[0].abs(),
            "at2" => deg(math::atan2(a[1], a[0])),
            "cat2" => a[0] * math::cos(math::atan2(a[2], a[1])),
            "cos" => a[0] * math::cos(rad(a[1])),
            "max" => math::max(a[0], a[1]),
            "min" => math::min(a[0], a[1]),
            "mod" => (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt(),
            "pin" if a[1] < a[0] => a[0],
            "pin" if a[1] > a[2] => a[2],
            "pin" => a[1],
            "sat2" => a[0] * math::sin(math::atan2(a[2], a[1])),
            "sin" => a[0] * math::sin(rad(a[1])),
            "sqrt" if a[0] < 0.0 => return Err(errorf!("{}: square root of negative", q(fmla))),
            "sqrt" => a[0].sqrt(),
            "tan" => a[0] * math::tan(rad(a[1])),
            _ => a[0], // val
        })
    }

    /// Point evaluates a pair of guide references.
    pub fn point<S: AsRef<str>>(&self, p: &[S; 2]) -> std::result::Result<geom::Pt, gostd::Error> {
        Ok(Pt {
            x: self.value(p[0].as_ref())?,
            y: self.value(p[1].as_ref())?,
        })
    }
}

/// HasSiteTable reports whether prst is in the connection-site table.
pub fn has_site_table(prst: &str) -> bool {
    preset(prst).is_some_and(|d| !d.cxn.is_empty())
}

/// SitePresets lists the presets in the connection-site table.
pub fn site_presets() -> Vec<String> {
    PRESET_TABLE
        .iter()
        .filter(|(_, d)| !d.cxn.is_empty())
        .map(|(n, _)| n.to_string())
        .collect()
}
