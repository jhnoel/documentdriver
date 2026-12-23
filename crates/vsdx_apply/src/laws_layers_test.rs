//! The law suites of a page's layers and of the layers an object is on.
use crate::laws_page_test::page_suite;
use crate::laws_test::*;
use crate::testdrawing::patched;
use gostd::rand::Rand;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use vsdx_ops::{ClearColorSpec, LayerSpec, PageSetSpec};

/// layers_of are the page's layers in page.set's form, as read shows them.
pub(crate) fn layers_of(p: &vsdx_model::Page) -> Vec<LayerSpec> {
    let color = |l: &vsdx_model::Layer| ClearColorSpec {
        none: false,
        hex: l.color.clone(),
        transparency: l.has_transparency.then_some(l.transparency),
    };
    let spec = |l: &vsdx_model::Layer| LayerSpec {
        id: l.id.clone(),
        index: Some(l.index),
        name: Some(l.name.clone()),
        visible: Some(l.visible),
        print: Some(l.print),
        lock: Some(l.lock),
        color: (!l.color.is_empty()).then(|| Rc::new(color(l))),
    };
    p.layers.borrow().iter().map(spec).collect()
}

/// show_color is a layer colour for the laws; read shows no colour for
/// none and for "none" alike.
fn show_color(c: Option<&ClearColorSpec>) -> String {
    c.filter(|c| !c.none).map_or("none".into(), |c| {
        format!(
            "{}/{}",
            c.hex,
            geom::format_num(c.transparency.unwrap_or_default())
        )
    })
}

/// show_layers is each layer's name, booleans and colour in order. The
/// index is left out: a layer the inverse law adds has none in the plan.
#[allow(clippy::ptr_arg)] // the suite shows its value type, a Vec
fn show_layers(v: &Vec<LayerSpec>) -> String {
    let one = |l: &LayerSpec| {
        let flags = (
            l.visible.unwrap_or(true),
            l.print.unwrap_or(true),
            l.lock.unwrap_or(false),
        );
        format!(
            "[{:?} {flags:?} {}]",
            l.name.as_deref().unwrap_or_default(),
            show_color(l.color.as_deref())
        )
    };
    v.iter().map(one).collect()
}

/// layers_suite is a suite of page.set layers named name, whose vary
/// changes the first layer or fills in a new one.
fn layers_suite(
    name: &str,
    vary: impl Fn(&mut Rand, &mut LayerSpec) + 'static,
) -> LawSuite<Vec<LayerSpec>> {
    page_suite(
        name,
        |lp| Some(layers_of(&lp.page)),
        show_layers,
        |_, v| PageSetSpec {
            layers: Some(v.clone()),
            ..Default::default()
        },
        move |rng, _, cur| {
            let mut out = cur.clone();
            if out.is_empty() {
                out.push(LayerSpec {
                    name: Some(format!("Law {}", rng.int_n(10000))),
                    ..Default::default()
                });
            }
            vary(rng, &mut out[0]);
            out
        },
    )
}

/// page_layers_suite toggles the first layer's visible.
pub(crate) fn page_layers_suite() -> LawSuite<Vec<LayerSpec>> {
    layers_suite("page-layers", |_, l| l.visible = l.visible.map(|v| !v))
}

/// page_layer_color_suite gives the first layer another colour.
pub(crate) fn page_layer_color_suite() -> LawSuite<Vec<LayerSpec>> {
    layers_suite("page-layer-color", |rng, l| {
        let mut c = ClearColorSpec {
            none: false,
            hex: format!("#{:06X}", rng.int_n(1 << 24)),
            transparency: Some(rng.int_n(101) as f64),
        };
        if show_color(l.color.as_deref()) == show_color(Some(&c)) {
            c.transparency = c.transparency.map(|t| (t + 50.0) % 101.0);
        }
        l.color = Some(Rc::new(c));
    })
}

/// object_layers_suite: object.set layers on every object of a page that
/// has layers, varied by taking the object off the page's first layer or
/// putting it on it. A container refuses.
pub(crate) fn object_layers_suite() -> LawSuite<Vec<String>> {
    let first: Rc<RefCell<HashMap<String, String>>> = Rc::default();
    let seen = first.clone();
    let read = move |lp: &LawPage| {
        let layers = lp.page.layers.borrow();
        let Some(layer) = layers.first() else {
            return Vec::new();
        };
        seen.borrow_mut().insert(lp.id(), layer.id.clone());
        lp.objects()
            .iter()
            .map(|o| (lp.target(o), o.layers.clone()))
            .collect()
    };
    let show = |v: &Vec<String>| {
        let mut v = v.clone();
        v.sort();
        v.join(";")
    };
    suite(
        "object-layers",
        read,
        show,
        |t, v| set_op(&t.addr, |s| s.layers = Some(v.clone())),
        move |_, t, cur| {
            let page = t.addr.split('/').next().unwrap_or_default();
            let layer = first.borrow()[page].clone();
            let mut out = cur.clone();
            match out.iter().position(|l| *l == layer) {
                Some(i) => drop(out.remove(i)),
                None => out.push(layer),
            }
            out
        },
    )
}

/// layer_row is a Layer row as Visio stores it.
pub(crate) fn layer_row(ix: usize, name: &str) -> String {
    let cells = [
        ("Name", name),
        ("Color", "255"),
        ("Status", "0"),
        ("Visible", "1"),
        ("Print", "1"),
        ("Active", "0"),
        ("Lock", "0"),
        ("Snap", "1"),
        ("Glue", "1"),
        ("NameUniv", name),
        ("ColorTrans", "0"),
    ];
    let cells: String = cells
        .iter()
        .map(|(n, v)| format!("<Cell N='{n}' V='{v}'/>"))
        .collect();
    format!("<Row IX='{ix}'>{cells}</Row>")
}

#[test]
fn an_inherited_membership() {
    let scale = "<Cell N='DrawingScaleType' V='0'/>";
    let flip = "<Cell N='FlipY' V='0'/>";
    let layered = format!(
        "{scale}<Section N='Layer'>{}</Section></PageSheet>",
        layer_row(0, "Flowchart")
    );
    let d = patched(
        "v2-master",
        &[
            (
                "visio/pages/pages.xml",
                &format!("{scale}</PageSheet>"),
                &layered,
            ),
            (
                "visio/masters/master1.xml",
                flip,
                &format!("{flip}<Cell N='LayerMember' V='0'/>"),
            ),
        ],
    );
    exercised(object_layers_suite().check(&d.path, 29));
    exercised(page_layers_suite().check(&d.path, 30));
}
