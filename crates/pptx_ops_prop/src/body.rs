use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::LazyLock;

use gostd::Result;
use gostd::fmt::q;
use pptx_derive::Val;
use pptx_ops_edit as edit;
use pptx_ops_edit::Handle;
use pptx_show as show;

use crate::*;

/// BodyVal is a text body's properties as the views show them (`text_block`
/// in --detail full): the stored value of each attribute of derive.BodyAttrs
/// ("" where not derived) and the autofit choice (mode, and for shrink the
/// stored fontScale and lnSpcReduction).
pub type BodyVal = show::Body;

pub(crate) static PATH_BODY_PR: LazyLock<edit::Path> =
    LazyLock::new(|| ooxml_edit::Path(vec![edit::p("txBody"), edit::a("bodyPr")]));

gostd::sentinel! {
    /// ErrNoTextBody is returned when body properties are written to a shape
    /// without a text body.
    pub fn err_no_text_body = "the shape has no text body"
}

/// Body returns the codec of a shape's text body properties, shown in
/// units u. Its read half is derive.ReadBodyAttr and derive.ReadAutofit
/// over the placeholder chain, as in the read model (a value found
/// nowhere is the one the specification implies, origin spec), and it
/// shows through show.BodyJSON, as the views do. A write compares
/// property by property in the shown form and sets only those that
/// differ, on the shape's own a:bodyPr: attributes, and the autofit choice
/// through Ensure (which replaces the choice's other element). The rest of
/// a:bodyPr keeps its bytes. An inherited value cannot be unset.
pub fn body(u: &Units) -> Codec<BodyVal> {
    let (wu, su) = (u.clone(), u.clone());
    Codec {
        name: "text_block".into(),
        read: Rc::new(read_body),
        write: Rc::new(move |h: &Handle, b: &BodyVal| write_body(h, b, &mut |emu| wu.length(emu))),
        show: Rc::new(move |b: &BodyVal| {
            show::body_json(b, &mut |emu| su.length(emu))
                .as_str()
                .to_string()
        }),
    }
}

/// ReadBodyChain reads a text body's properties through an object's
/// placeholder chain, with each value's origin: the read half the read
/// model shares.
pub fn read_body_chain(
    chain: &[pptx_derive::Link],
) -> (BodyVal, BTreeMap<String, pptx_derive::Origin>) {
    let mut b = BodyVal::default();
    let mut org = BTreeMap::new();
    for a in pptx_derive::BODY_ATTRS {
        if let Some((v, o)) = pptx_derive::read_body_attr(chain, a) {
            b.attrs.insert(a.to_string(), v);
            org.insert(a.to_string(), o);
        }
    }
    b.autofit = pptx_derive::read_autofit(chain);
    org.insert("autofit".to_string(), b.autofit.origin.clone());
    (b, org)
}

/// readBody reads branch i's text body properties through its placeholder chain.
pub(crate) fn read_body(h: &Handle, i: i64) -> Val<BodyVal> {
    let k = h.elem(i).local();
    if k != "sp" {
        return pptx_derive::missing(&format!("a {} holds no text", edit::kind_name(k)));
    }
    if h.find_in(i, &ooxml_edit::Path(vec![edit::p("txBody")]))
        .is_none()
    {
        return pptx_derive::missing("no text body");
    }
    let chain = match h.chain(i) {
        Ok(chain) => chain,
        Err(err) => return pptx_derive::missing(&err.to_string()),
    };
    let (b, org) = read_body_chain(&chain);
    pptx_derive::got(&b, org.get("anchor").map_or("", |o| o))
}

/// shownBody is one value as shown, "" when not shown.
pub(crate) fn shown_body(key: &str, v: &str, num: &mut dyn FnMut(f64) -> String) -> String {
    show::body_value(key, v, num).map_or_else(String::new, |s| s.as_str().to_string())
}

/// writeBody writes the wanted text body properties and autofit choice onto the shape.
pub(crate) fn write_body(
    h: &Handle,
    want: &BodyVal,
    num: &mut dyn FnMut(f64) -> String,
) -> Result<()> {
    if h.kind() != "sp" {
        let e = err_no_property();
        gostd::bail!(wrap e; "{e}: a {} holds no text", edit::kind_name(&h.kind()));
    }
    for i in 0..h.branches() {
        if h.find_in(i, &PATH_BODY_PR).is_none() {
            let e = err_no_text_body();
            gostd::bail!(wrap e; "{e}; give html to create one");
        }
    }
    let cur = read_body(h, 0).get().unwrap_or_default();
    let mut sets: Vec<(&str, &str)> = Vec::new();
    for &a in pptx_derive::BODY_ATTRS {
        let w = want.attrs.get(a).map_or("", |v| v);
        let c = cur.attrs.get(a).map_or("", |v| v);
        if shown_body(a, w, num) == shown_body(a, c, num) {
            continue;
        }
        if w.is_empty() {
            gostd::bail!(
                "text_block.{}: cannot unset an inherited value",
                show::body_key(a)
            );
        }
        sets.push((a, w));
    }
    // Every value in its schema type before anything is written.
    for &(attr, v) in &sets {
        edit::check_attr("a:CT_TextBodyProperties", attr, v).map_err(
            |err| gostd::errorf!(wrap err; "text_block.{}: {err}", show::body_key(attr)),
        )?;
    }
    let (wa, ca) = (&want.autofit, &cur.autofit);
    let Some(&elem) = pptx_derive::AUTOFIT_ELEMS.get(wa.mode.as_str()) else {
        gostd::bail!(
            "text_block.autofit: {} is not one of none, shape, shrink",
            q(&wa.mode)
        );
    };
    // Each scale attribute with its value wanted and its current one.
    let scales = [
        ("fontScale", &wa.font_scale, &ca.font_scale),
        ("lnSpcReduction", &wa.ln_spc_reduction, &ca.ln_spc_reduction),
    ];
    if wa.mode != "shrink" {
        for (attr, want, _) in scales {
            if !want.is_empty() {
                gostd::bail!(
                    "text_block.{}: only with autofit shrink",
                    show::body_key(attr)
                );
            }
        }
    }
    for (attr, want, _) in scales {
        if !want.is_empty() {
            edit::check_attr("a:CT_TextNormalAutofit", attr, want).map_err(
                |err| gostd::errorf!(wrap err; "text_block.{}: {err}", show::body_key(attr)),
            )?;
        }
    }
    for &(attr, v) in &sets {
        h.set_attr(&PATH_BODY_PR, attr, v)?;
    }
    let mode_changed = wa.mode != ca.mode;
    let mut scale_changed = false;
    for (attr, want, cur) in scales {
        if shown_body(attr, want, num) != shown_body(attr, cur, num) {
            scale_changed = true;
        }
    }
    if !mode_changed && !scale_changed {
        return Ok(());
    }
    // The choice on the shape's own a:bodyPr: Ensure keeps an element of
    // the mode wanted and replaces another of the choice with an empty
    // one, so a new a:normAutofit holds no scale unless one is given.
    h.ensure(&PATH_BODY_PR, &edit::a(elem))?;
    if wa.mode != "shrink" {
        return Ok(());
    }
    let el = sub(&PATH_BODY_PR, edit::a(elem));
    for (attr, want, _) in scales {
        if want.is_empty() {
            h.remove_attr(&el, attr)?;
            continue;
        }
        h.set_attr(&el, attr, want)?;
    }
    Ok(())
}
