use std::rc::Rc;

use gostd::Result;
use gostd::math::to_int;
use pptx_derive::Val;
use pptx_ops_edit as edit;
use pptx_ops_edit::Handle;
use pptx_show as show;

use crate::*;

/// CustomVal is the non-path part of a custom geometry as --detail full
/// shows it ("custom"): adjust values, guides and handles as written,
/// connection sites and the text rectangle with literal coordinates in
/// EMU relative to the box (scaled like the path) and literal angles in
/// degrees.
pub type CustomVal = pptx_derive::ShownCustom;

/// Custom returns the codec of a custom geometry's lists, shown in units
/// u. Adjust values, guides and handles are formulas and references the
/// tool does not evaluate for writing: they are read-only, writable back
/// as shown (an empty list may be added or removed). Connection sites
/// (a:cxnLst) and the text rectangle (a:rect) are writable: names are
/// written as given (guide references), numbers become whole EMU of the
/// shape's own coordinates and whole 60000ths of a degree.
pub fn custom(u: &Units) -> Codec<CustomVal> {
    let u = u.clone();
    Codec {
        name: "custom".into(),
        read: Rc::new(read_custom),
        write: Rc::new(write_custom),
        show: Rc::new(move |v: &CustomVal| {
            show::custom(v, &mut |emu| u.length(emu))
                .as_str()
                .to_string()
        }),
    }
}

/// readCustom reads branch i's custom geometry lists as shown.
pub(crate) fn read_custom(h: &Handle, i: i64) -> Val<CustomVal> {
    match read_cust_frame(h, i).and_then(|f| pptx_derive::show_custom(&f.cg, f.kx, f.ky)) {
        Ok(sc) => pptx_derive::got(&sc, pptx_derive::FROM_SLIDE),
        Err(err) => pptx_derive::missing(&err.to_string()),
    }
}

/// formulas shows the read-only part of a custom geometry: adjust values,
/// guides and handles, with their presence.
pub(crate) fn formulas(c: &CustomVal) -> String {
    let r = CustomVal {
        av: c.av.clone(),
        gd: c.gd.clone(),
        ah: c.ah.clone(),
        has_av: c.has_av,
        has_gd: c.has_gd,
        has_ah: c.has_ah,
        ..Default::default()
    };
    show::custom(&r, &mut pptx_derive::format_num)
        .as_str()
        .to_string()
}

/// emptyLists returns c with formula-list presence kept only for nonempty lists.
pub(crate) fn empty_lists(c: &CustomVal) -> CustomVal {
    CustomVal {
        has_av: c.has_av && !c.av.is_empty(),
        has_gd: c.has_gd && !c.gd.is_empty(),
        has_ah: c.has_ah && !c.ah.is_empty(),
        av: c.av.clone(),
        gd: c.gd.clone(),
        ah: c.ah.clone(),
        ..Default::default()
    }
}

/// writeCustom writes the wanted connection sites and text rectangle, keeping formulas as shown.
pub(crate) fn write_custom(h: &Handle, want: &CustomVal) -> Result<()> {
    let n = h.branches();
    for i in 0..n {
        if !own_geom(h, i).1 {
            let e = err_no_property();
            gostd::bail!(wrap e; "{e}: custom: the object has no custom geometry of its own; give path first");
        }
    }
    let read = read_custom(h, 0);
    let Some(cur) = read.get() else {
        let e = err_not_derived();
        gostd::bail!(wrap e; "{e}: {}", read.reason());
    };
    // Formulas: written back as shown; only empty lists may come or go.
    if formulas(&empty_lists(&cur)) != formulas(&empty_lists(want)) {
        let e = err_read_only();
        gostd::bail!(wrap e; "{e}: custom av, gd and ah (adjust values, guides and handles) are formulas; write them back as shown");
    }
    for (name, have, set) in [
        ("avLst", cur.has_av, want.has_av),
        ("gdLst", cur.has_gd, want.has_gd),
        ("ahLst", cur.has_ah, want.has_ah),
    ] {
        presence(h, name, have, set)?;
    }
    // Sites.
    if want.has_cxn {
        h.ensure(&PATH_CUST, &edit::a("cxnLst"))?;
        let mut frags = Vec::new();
        for i in 0..n {
            let f = read_cust_frame(h, i)?;
            let lst = h
                .find_in(i, &PATH_CXN_LST)
                .expect("the site list was ensured");
            let (cxn, pos) = (prefixed(lst.prefix(), "cxn"), prefixed(lst.prefix(), "pos"));
            let mut b = String::new();
            for (k, s) in want.cxn.iter().enumerate() {
                let ang = stored_angle(&s[0])
                    .map_err(|err| gostd::errorf!(wrap err; "custom cxn {k}: {err}"))?;
                let x = stored_coord(&s[1], f.kx)
                    .map_err(|err| gostd::errorf!(wrap err; "custom cxn {k} x: {err}"))?;
                let y = stored_coord(&s[2], f.ky)
                    .map_err(|err| gostd::errorf!(wrap err; "custom cxn {k} y: {err}"))?;
                b += &format!(
                    r#"<{cxn} ang="{}"><{pos} x="{}" y="{}"/></{cxn}>"#,
                    esc_attr(&ang),
                    esc_attr(&x),
                    esc_attr(&y)
                );
            }
            let old: Vec<u8> = lst.children().into_iter().flat_map(|c| c.bytes()).collect();
            frags.push((old != b.as_bytes()).then(|| b.into_bytes()));
        }
        h.replace_children(&PATH_CXN_LST, &frags)?;
    } else {
        h.remove(&PATH_CXN_LST)?;
    }
    // Text rectangle.
    let Some(rect) = &want.rect else {
        return h.remove(&PATH_RECT);
    };
    h.ensure(&PATH_CUST, &edit::a("rect"))?;
    let mut edits = Vec::new();
    for i in 0..n {
        let f = read_cust_frame(h, i)?;
        let r = h
            .find_in(i, &PATH_RECT)
            .expect("the text rectangle was ensured");
        let mut es = Vec::new();
        for (k, a) in ["l", "t", "r", "b"].into_iter().enumerate() {
            let kk = if k % 2 == 1 { f.ky } else { f.kx };
            let v = stored_coord(&rect[k], kk)
                .map_err(|err| gostd::errorf!(wrap err; "custom rect {a}: {err}"))?;
            if r.attr(a).as_deref() != Some(v.as_str()) {
                es.push(attr_edit(&PATH_RECT, a, v));
            }
        }
        edits.push(es);
    }
    h.apply_each(&edits)
}

/// presence adds an empty list or removes an empty one.
pub(crate) fn presence(h: &Handle, name: &str, have: bool, want: bool) -> Result<()> {
    match (have, want) {
        (false, true) => h.ensure(&PATH_CUST, &edit::a(name.to_string())),
        (true, false) => h.remove(&sub(&PATH_CUST, edit::a(name.to_string()))),
        _ => Ok(()),
    }
}

/// storedCoord turns a shown coordinate into its stored form: a guide name
/// as given, or EMU relative to the box divided by the display scale and
/// rounded to whole EMU.
pub(crate) fn stored_coord(r: &pptx_derive::ShownRef, k: f64) -> Result<String> {
    if !r.name.is_empty() {
        edit::check_attr("a:CT_GeomRect", "l", &r.name)?;
        return Ok(r.name.clone());
    }
    let e = err_inexpressible();
    if k == 0.0 {
        gostd::bail!(wrap e; "{e}: the shape's groups collapse an axis");
    }
    let v = to_int((r.v / k).round()).to_string();
    edit::check_attr("a:CT_GeomRect", "l", &v)
        .map_err(|err| gostd::errorf!(wrap e, err; "{e}: {err}"))?;
    Ok(v)
}

/// storedAngle turns a shown site angle into its stored form: a guide name
/// as given, or degrees as whole 60000ths.
pub(crate) fn stored_angle(r: &pptx_derive::ShownRef) -> Result<String> {
    let v = if r.name.is_empty() {
        pptx_derive::round_angle(r.v).0.to_string()
    } else {
        r.name.clone()
    };
    edit::check_attr("a:CT_ConnectionSite", "ang", &v)?;
    Ok(v)
}
