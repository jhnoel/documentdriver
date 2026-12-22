use std::rc::Rc;
use std::sync::LazyLock;

use ooxml_tree::Node;
use pptx_derive::Val;
use pptx_ops_edit as edit;
use pptx_ops_edit::Handle;

use crate::*;

/// CNvPrText returns the codec of a cNvPr text attribute shown when not
/// empty: "descr" (alternative text) or "title". Its read half is the
/// attribute as written, as in the read model; "" is no text, and writing
/// "" removes the attribute.
pub fn c_nv_pr_text(attr: &str) -> Codec<String> {
    let (ra, wa) = (attr.to_string(), attr.to_string());
    Codec {
        name: attr.into(),
        read: Rc::new(move |h: &Handle, i| match h.c_nv_pr(i) {
            Some(n) => pptx_derive::got(
                &n.attr(&ra).unwrap_or_default().into_owned(),
                pptx_derive::FROM_SLIDE,
            ),
            None => pptx_derive::missing("no cNvPr"),
        }),
        write: Rc::new(move |h: &Handle, v: &String| {
            if v.is_empty() {
                return h.remove_c_nv_pr_attr(&wa);
            }
            edit::check_attr("a:CT_NonVisualDrawingProps", &wa, v)?;
            h.set_c_nv_pr_attr(&wa, v)
        }),
        show: Rc::new(String::clone),
    }
}

/// Hidden returns the codec of cNvPr hidden, shown as the views show it
/// (true, or nothing for false). Its read half is derive.AttrBool with the
/// schema default false, as in the read model; true is written "1", and
/// false removes the attribute.
pub fn hidden() -> Codec<bool> {
    Codec {
        name: "hidden".into(),
        read: Rc::new(|h: &Handle, i| match h.c_nv_pr(i) {
            Some(n) => read_flag(n, "hidden"),
            None => pptx_derive::missing("no cNvPr"),
        }),
        write: Rc::new(|h: &Handle, v: &bool| {
            if *v {
                h.set_c_nv_pr_attr("hidden", "1")
            } else {
                h.remove_c_nv_pr_attr("hidden")
            }
        }),
        show: Rc::new(bool::to_string),
    }
}

pub(crate) static PATH_C_NV_SP_PR: LazyLock<edit::Path> =
    LazyLock::new(|| ooxml_edit::Path(vec![edit::p("nvSpPr"), edit::p("cNvSpPr")]));

/// TxBox returns the codec of a shape's cNvSpPr txBox (PowerPoint's text
/// box), read and written as Hidden is.
pub fn tx_box() -> Codec<bool> {
    Codec {
        name: "tx_box".into(),
        read: Rc::new(|h: &Handle, i| {
            let k = h.elem(i).local();
            if k != "sp" {
                return pptx_derive::missing(&format!("a {} is not a shape", edit::kind_name(k)));
            }
            match h.find_in(i, &PATH_C_NV_SP_PR) {
                Some(n) => read_flag(n, "txBox"),
                None => pptx_derive::missing("no cNvSpPr"),
            }
        }),
        write: Rc::new(|h: &Handle, v: &bool| {
            if h.kind() != "sp" {
                let e = err_no_property();
                gostd::bail!(wrap e; "{e}: only shapes are text boxes, not a {}", edit::kind_name(&h.kind()));
            }
            if *v {
                h.set_attr(&PATH_C_NV_SP_PR, "txBox", "1")
            } else {
                h.remove_attr(&PATH_C_NV_SP_PR, "txBox")
            }
        }),
        show: Rc::new(bool::to_string),
    }
}

/// readFlag reads a boolean attribute with the schema default false, as
/// the read model does (derive.AttrBool, derive.OrDefault).
pub(crate) fn read_flag(n: Node, attr: &str) -> Val<bool> {
    let (b, err) = match pptx_derive::attr_bool(n, attr) {
        Ok(b) => (b, None),
        Err(err) => (false, Some(err)),
    };
    match pptx_derive::or_default(&b, err.as_ref(), &false) {
        Err(err) => pptx_derive::missing(&err.to_string()),
        Ok((v, true)) => pptx_derive::got(&v, pptx_derive::FROM_SPEC_DFLT),
        Ok((v, false)) => pptx_derive::got(&v, pptx_derive::FROM_SLIDE),
    }
}
