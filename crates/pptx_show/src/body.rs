use crate::*;
use gostd::json::RawMessage;
use gostd::strconv;

/// Body is a text body's a:bodyPr properties as derived: the stored value
/// of each attribute in derive.BodyAttrs ("" where not derived) and the
/// autofit choice.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Body {
    pub attrs: std::collections::BTreeMap<String, std::borrow::Cow<'static, str>>,
    pub autofit: pptx_derive::Autofit,
}

/// bodyLen are the attributes shown as lengths in the view's units.
const BODY_LEN: &[&str] = &["spcCol"];

/// bodyBool are the boolean attributes.
const BODY_BOOL: &[&str] = &[
    "rtlCol",
    "anchorCtr",
    "upright",
    "compatLnSpc",
    "spcFirstLastPara",
    "fromWordArt",
    "forceAA",
];

/// BodyValue shows one stored body value as the views show it under key
/// (an attribute of derive.BodyAttrs, "fontScale" or "lnSpcReduction"),
/// num formatting EMU lengths in the view's units; false when the stored
/// value is not readable, so the key is left out.
pub fn body_value(key: &str, v: &str, num: &mut dyn FnMut(f64) -> String) -> Option<RawMessage> {
    let int = |v: &str| strconv::parse_int(v, 10, 64).ok();
    match key {
        _ if v.is_empty() => None,
        _ if BODY_BOOL.contains(&key) => match v {
            "1" | "true" => Some("true".into()),
            "0" | "false" => Some("false".into()),
            _ => None,
        },
        _ if BODY_LEN.contains(&key) => Some(num(int(v)? as f64).into()),
        "numCol" => {
            int(v)?;
            is_number(v).then(|| v.into())
        }
        "rot" => Some(pptx_derive::format_num(int(v)? as f64 / 60000.0).into()),
        "fontScale" | "lnSpcReduction" => {
            // 1000ths of a percent, shown as a percentage number; the
            // percentage-string form ("62.5%") as its number.
            if let Some(s) = v.strip_suffix('%') {
                strconv::parse_float(s, 64).ok()?;
                let x = s.strip_prefix('+').unwrap_or(s);
                return is_number(x).then(|| x.into());
            }
            Some(pptx_derive::format_num(int(v)? as f64 / 1000.0).into())
        }
        _ => Some(str(v).into()),
    }
}

/// BodyJSON shows a text body's properties: the "text" object of --detail
/// full. Keys are derive.BodyAttrs in the contract's spelling (cli.Snake), with the four insets as one array
/// shown only when all are derived, and autofit (with fontScale and
/// lnSpcReduction when a:normAutofit stores them) after the insets.
pub fn body_json(b: &Body, num: &mut dyn FnMut(f64) -> String) -> RawMessage {
    let mut j = Obj::default();
    let attr = |k: &str| b.attrs.get(k).map_or("", |v| v);
    for k in ["anchor", "wrap"] {
        let v = attr(k);
        if !v.is_empty() {
            j.str(k, v);
        }
    }
    let mut ins = Vec::new();
    for k in ["lIns", "tIns", "rIns", "bIns"] {
        let Ok(n) = strconv::parse_int(attr(k), 10, 64) else {
            ins.clear();
            break;
        };
        ins.push(num(n as f64));
    }
    if ins.len() == 4 {
        j.raw("insets", format!("[{}]", ins.join(",")).as_bytes());
    }
    if !b.autofit.mode.is_empty() {
        j.str("autofit", &b.autofit.mode);
        for (k, v) in [
            ("fontScale", &b.autofit.font_scale),
            ("lnSpcReduction", &b.autofit.ln_spc_reduction),
        ] {
            if let Some(v) = body_value(k, v, num) {
                j.raw(&cli::snake(k), &v);
            }
        }
    }
    for k in &pptx_derive::BODY_ATTRS[6..] {
        if let Some(v) = body_value(k, attr(k), num) {
            j.raw(&cli::snake(k), &v);
        }
    }
    j.done()
}
