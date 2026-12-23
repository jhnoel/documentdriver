//! Unit tests of the derivations.

use crate::*;
use gostd::strconv::format_float;
use ooxml_tree::Node;

mod color;
mod connector;
mod finite;
mod geometry;
mod path;
mod read;
mod xform;

const PT: f64 = 12700.0;

/// Reports whether a and b are equal but for rounding.
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6 * a.abs().max(b.abs()).max(1.0)
}

/// Reports whether p is (x, y) points.
fn pt_near(p: Pt, x: f64, y: f64) -> bool {
    near(p.x, x * PT) && near(p.y, y * PT)
}

/// An upright box in points.
fn xf(x: f64, y: f64, w: f64, h: f64) -> Xfrm {
    Xfrm {
        x: x * PT,
        y: y * PT,
        w: w * PT,
        h: h * PT,
        ..Default::default()
    }
}

/// The root element of an XML document.
fn parse(s: &str) -> Node {
    ooxml_tree::parse(s.as_bytes()).unwrap().root().unwrap()
}

/// One adjust value.
fn adj(name: &str, fmla: &str) -> Vec<Adjust> {
    vec![Adjust {
        name: name.into(),
        fmla: fmla.into(),
    }]
}
