//! The law suites of a page's name, size and orientation.
use crate::laws_test::*;
use crate::testdrawing::patched;
use crate::*;
use laws::Target;
use std::rc::Rc;
use vsdx_ops::{PageRenameSpec, PageSetSpec};

/// page_suite is a suite whose targets are pages: pages.xml has no units,
/// so the page owns all of it.
pub(crate) fn page_suite<V: 'static>(
    name: &str,
    read: impl Fn(&LawPage) -> Option<V> + 'static,
    show: impl Fn(&V) -> String + 'static,
    set: impl Fn(&Target, &V) -> PageSetSpec + 'static,
    vary: impl Fn(&mut gostd::rand::Rand, &Target, &V) -> V + 'static,
) -> LawSuite<V> {
    let set = move |t: &Target, v: &V| -> LawOp {
        Rc::new(PageSetSpec {
            at: t.addr.clone(),
            ..set(t, v)
        })
    };
    let mut s = suite(
        name,
        move |lp| read(lp).map(|v| (lp.own(), v)).into_iter().collect(),
        show,
        set,
        vary,
    );
    s.owns = Box::new(|_, _| true);
    s
}

/// page_name_suite: page.rename.
pub(crate) fn page_name_suite() -> LawSuite<String> {
    let mut s = page_suite(
        "page-name",
        |lp| Some(lp.page.name.borrow().clone()),
        String::clone,
        |_, _| PageSetSpec::default(),
        |rng, _, cur| format!("{cur} law {}", rng.int_n(10000)),
    );
    s.set = Box::new(|t, v| {
        Rc::new(PageRenameSpec {
            at: t.addr.clone(),
            name: v.clone(),
        })
    });
    s
}

/// page_size_suite: page.set size in units (pt or in), each value the
/// number read shows in them, so identity sends read's own rounded size.
pub(crate) fn page_size_suite(units: &'static str) -> LawSuite<[f64; 2]> {
    let inches = units == "in";
    let shown = move |v: f64| {
        vsdx_vsd::show_inches(v, inches)
            .parse::<f64>()
            .expect("a number")
    };
    let read = move |lp: &LawPage| {
        (lp.page.has_size.get() && !lp.size_named())
            .then(|| [&lp.page.w, &lp.page.h].map(|v| shown(v.get())))
    };
    let step = if inches { 0.5 } else { 36.0 };
    let mut s = page_suite(
        "page-size",
        read,
        move |v: &[f64; 2]| v.map(|x| vsdx_vsd::format_shown(x, inches)).join(" "),
        |_, v| PageSetSpec {
            size: Some(v.to_vec()),
            ..Default::default()
        },
        move |_, _, cur| [cur[0] + step, cur[1]],
    );
    s.apply = Box::new(move |src, dst, ops| {
        law_run(src, dst, ops, if inches { "in" } else { "" }).map(drop)
    });
    s
}

/// page_orientation_suite: page.set orientation, also on a page whose
/// print orientation differs from its size's.
pub(crate) fn page_orientation_suite() -> LawSuite<String> {
    page_suite(
        "page-orientation",
        |lp| {
            Some(lp.page.orientation.borrow().clone()).filter(|o| !o.is_empty() && !lp.size_named())
        },
        String::clone,
        |_, v| PageSetSpec {
            orientation: v.clone(),
            ..Default::default()
        },
        |_, _, cur| {
            if cur == "portrait" {
                "landscape".into()
            } else {
                "portrait".into()
            }
        },
    )
}

#[test]
fn a_localized_a4_page_sent_back_as_shown() {
    let head = " ViewScale='-1' ViewCenterX='4.25' ViewCenterY='5.5'><PageSheet LineStyle='0' FillStyle='0' TextStyle='0'>";
    let page = |name: &str, w: &str, h: &str| {
        format!(
            "NameU='Page-1' Name='{name}'{head}<Cell N='PageWidth' V='{w}'/><Cell N='PageHeight' V='{h}'/>"
        )
    };
    let a4 = page("ページ - 1", "8.26771653543307", "11.69291338582677");
    let d = patched(
        "v1-minimal",
        &[("visio/pages/pages.xml", &page("Page-1", "8.5", "11"), &a4)],
    );
    exercised(page_size_suite("pt").check(&d.path, 61));
    exercised(page_name_suite().check(&d.path, 63));
}

#[test]
fn a_size_sent_back_keeps_a_print_orientation_that_differs() {
    let height = "<Cell N='PageHeight' V='11'/>";
    let d = patched(
        "v1-minimal",
        &[(
            "visio/pages/pages.xml",
            height,
            &format!("{height}<Cell N='PrintPageOrientation' V='2'/>"),
        )],
    );
    let (plan, errs) =
        vsdx_ops::parse_plan(br#"{"ops":[{"op":"page.set","at":"page0","size":[612,792]}]}"#);
    assert!(errs.is_empty(), "{errs:?}");
    let res = run(
        &d.path,
        plan.as_ref(),
        &Options {
            dry_run: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(
        res.parts.is_empty() && res.changed.is_empty(),
        "{:?}",
        res.parts
    );
}
