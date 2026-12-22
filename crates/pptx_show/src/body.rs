use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Body is a text body's a:bodyPr properties as derived: the stored value
/// of each attribute in derive.BodyAttrs ("" where not derived) and the
/// autofit choice.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Body {
    pub attrs: std::collections::BTreeMap<String, String>,
    pub autofit: pptx_derive::Autofit,
}

/// bodyLen are the attributes shown as lengths in the view's units.
pub(crate) static BODY_LEN: LazyLock<std::collections::BTreeMap<&'static str, bool>> = LazyLock::new(|| std::collections::BTreeMap::from([("spcCol", true)]));

/// bodyBool are the boolean attributes.
pub(crate) static BODY_BOOL: LazyLock<std::collections::BTreeMap<&'static str, bool>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("anchorCtr", true),
    ("compatLnSpc", true),
    ("forceAA", true),
    ("fromWordArt", true),
    ("rtlCol", true),
    ("spcFirstLastPara", true),
    ("upright", true),
]));

/// BodyValue shows one stored body value as the views show it under key
/// (an attribute of derive.BodyAttrs, "fontScale" or "lnSpcReduction"),
/// num formatting EMU lengths in the view's units; false when the stored
/// value is not readable, so the key is left out.
pub fn body_value(key: &str, v: &str, num: &mut dyn FnMut(f64) -> String) -> Option<gostd::json::RawMessage> {
    todo!()
}

/// BodyJSON shows a text body's properties: the "text" object of --detail
/// full. Keys are derive.BodyAttrs in the contract's spelling (cli.Snake), with the four insets as one array
/// shown only when all are derived, and autofit (with fontScale and
/// lnSpcReduction when a:normAutofit stores them) after the insets.
pub fn body_json(b: &Body, num: &mut dyn FnMut(f64) -> String) -> gostd::json::RawMessage {
    todo!()
}
