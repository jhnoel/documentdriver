use crate::*;
use gostd::fmt::{q, v_f64};
use std::collections::HashSet;
use std::rc::Rc;
use vsdx_vsd as vsd;

/// LayerSpec is one layer of page.set's layers, in read's form
/// (docs/contract.md §3, Layers): id as read shows it (taken and not
/// used: a layer is matched by index), the index of an existing layer
/// (absent for a new layer), and the members to set (nil keeps the
/// stored value on an existing layer; on a new one Visible and Print
/// default to true and Lock to false, as Visio adds a layer), and the
/// layer's colour (nil keeps it; a new layer has none).
#[derive(Clone, Default, godrive::Plan)]
pub struct LayerSpec {
    #[tag(go = "ID")]
    pub id: String,
    #[tag(go = "Index")]
    pub index: Option<i64>,
    #[tag(go = "Name")]
    pub name: Option<String>,
    #[tag(go = "Visible")]
    pub visible: Option<bool>,
    #[tag(go = "Print")]
    pub print: Option<bool>,
    #[tag(go = "Lock")]
    pub lock: Option<bool>,
    #[tag(go = "Color")]
    pub color: Option<Rc<LayerColorSpec>>,
}

impl LayerSpec {
    /// Its fields in help.
    pub fn help_object(&self) -> cli::ObjectHelp {
        cli::ObjectHelp {
            name: "Layer",
            fields: vec![
                cli::field_doc("id", "string", "As read shows it; not used."),
                cli::field_doc("name", "string", "The layer's name; needed for a new one."),
                cli::field_doc(
                    "index",
                    "integer",
                    "The existing layer; left out: a new one.",
                ),
                cli::field_doc("visible", "boolean", "Its shapes are shown."),
                cli::field_doc("print", "boolean", "Its shapes are printed."),
                cli::field_doc("lock", "boolean", "Its shapes cannot be changed in Visio."),
                cli::field_doc(
                    "color",
                    "string or object",
                    "\"none\", #RRGGBB, or an object.",
                )
                .holding(
                    "Background",
                    vec![
                        cli::field_doc("hex", "!string", "#RRGGBB."),
                        cli::field_doc("transparency", "number", "0 to 100 percent."),
                    ],
                ),
            ],
            forms: &[],
        }
    }

    /// HelpType names LayerSpec's plan type in help.
    pub fn help_type(&self) -> String {
        "object".into()
    }
}

/// LayerColorSpec is a layer's colour in page.set's layers: None
/// ("none") stores Color 255, a layer with no colour, whose shapes keep
/// their own; otherwise Hex (#RRGGBB, upper case) with Transparency in
/// percent, 0 to 100 (0 when not given).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LayerColorSpec {
    pub none: bool,
    pub hex: String,
    pub transparency: f64,
}

/// layerFields are the members a layer object takes, for the
/// unknown-field hint.
pub(crate) static LAYER_FIELDS: &[&str] =
    &["id", "name", "index", "visible", "print", "lock", "color"];

/// decodeLayers decodes page.set's layers: an array (possibly empty)
/// of layer objects. A value of another form, an item that is not an
/// object, an unknown member and a member of the wrong type are
/// invalid_plan faults; an empty name or one with a control
/// character, a negative index, an index given twice and a new layer
/// (no index) without a name are invalid_operation faults at the
/// member, all reported together.
pub(crate) fn decode_layers(
    v: Option<&cli::Value>,
    path: &str,
    d: &mut cli::Decoder,
) -> Option<Vec<LayerSpec>> {
    let v = v?;
    if v.kind != cli::Kind::Array {
        d.fail(
            cli::CODE_INVALID_PLAN,
            path,
            v,
            format!("expected an array of layer objects, found {}", v.kind),
        );
        return None;
    }
    let mut out = vec![LayerSpec::default(); v.items.len()];
    let mut seen: HashSet<i64> = HashSet::new();
    for (i, (item, l)) in v.items.iter().zip(&mut out).enumerate() {
        let item = &**item;
        let ip = cli::index(path, i as i64);
        if item.kind != cli::Kind::Object {
            d.fail(
                cli::CODE_INVALID_PLAN,
                &ip,
                item,
                format!("expected a layer object, found {}", item.kind),
            );
            continue;
        }
        for m in &item.members {
            let value = &*m.value;
            let fp = cli::join(&ip, &m.key);
            let n = d.errs().len();
            match m.key.as_str() {
                "id" => d.value(value, &fp, &mut l.id),
                "name" => {
                    d.value(value, &fp, &mut l.name);
                    if d.errs().len() == n && d.xml_text(value, &fp, &m.key) {
                        let name = l.name.as_deref().unwrap_or("");
                        if !name.is_empty() && !layer_name_ok(name) {
                            d.add(cli::err!(cli::CODE_INVALID_OPERATION, fp, "layer name {}: want a non-empty name with no control character", q(name)), value);
                        }
                    }
                }
                "index" => {
                    d.value(value, &fp, &mut l.index);
                    if d.errs().len() > n {
                        continue;
                    }
                    let Some(index) = l.index else { continue };
                    if index < 0 {
                        d.add(
                            cli::err!(
                                cli::CODE_INVALID_OPERATION,
                                fp,
                                "index {index}: a layer index is 0 or more"
                            ),
                            value,
                        );
                    } else if seen.contains(&index) {
                        d.add(
                            cli::err!(
                                cli::CODE_INVALID_OPERATION,
                                fp,
                                "layer index {index} is given twice"
                            ),
                            value,
                        );
                    }
                    seen.insert(index);
                }
                "visible" => d.value(value, &fp, &mut l.visible),
                "print" => d.value(value, &fp, &mut l.print),
                "lock" => d.value(value, &fp, &mut l.lock),
                "color" => l.color = decode_layer_color(Some(value), &fp, d),
                _ => d.add(
                    cli::err!(cli::CODE_INVALID_PLAN, fp, "unknown field {}", q(&m.key))
                        .with_hint(d.fields_hint(&m.key, &LAYER_FIELDS)),
                    value,
                ),
            }
        }
        if l.index.is_some() {
            continue;
        }
        match l.name.as_deref() {
            None => d.add(
                cli::err!(
                    cli::CODE_INVALID_OPERATION,
                    ip,
                    "a new layer (no index) needs a name"
                ),
                item,
            ),
            // An existing layer may keep an empty stored name (read
            // shows it); set_page_layers refuses giving one.
            Some("") => d.add(
                cli::err!(
                    cli::CODE_INVALID_OPERATION,
                    cli::join(&ip, "name"),
                    "layer name \"\": want a non-empty name with no control character"
                ),
                item,
            ),
            Some(_) => {}
        }
    }
    Some(out)
}

/// decodeLayerColor decodes a layer's color at path: "none", a string
/// "#RRGGBB", or {"hex": "#RRGGBB", "transparency": percent}. Another
/// JSON kind, an unknown member or a missing hex is an invalid_plan
/// fault; a hex that is not #RRGGBB, another string, and a
/// transparency that is not from 0 to 100 are invalid_operation faults
/// at the member. It returns nil after a fault.
pub(crate) fn decode_layer_color(
    v: Option<&cli::Value>,
    path: &str,
    d: &mut cli::Decoder,
) -> Option<Rc<LayerColorSpec>> {
    let v = v?;
    match v.kind {
        cli::Kind::String => {
            if v.str == "none" {
                return Some(Rc::new(LayerColorSpec {
                    none: true,
                    ..Default::default()
                }));
            }
            let hex = check_fill_hex(&v.str, path, v, d)?;
            return Some(Rc::new(LayerColorSpec {
                hex,
                ..Default::default()
            }));
        }
        cli::Kind::Object => {}
        _ => {
            d.fail(
                cli::CODE_INVALID_PLAN,
                path,
                v,
                format!(
                    "expected \"none\", a string #RRGGBB or an object, found {}",
                    v.kind
                ),
            );
            return None;
        }
    }
    let mut out = LayerColorSpec::default();
    let mut seen_hex = false;
    let n = d.errs().len();
    for m in &v.members {
        let value = &*m.value;
        let mp = cli::join(path, &m.key);
        let k = d.errs().len();
        match m.key.as_str() {
            "hex" => {
                seen_hex = true;
                let mut hex = String::new();
                d.value(value, &mp, &mut hex);
                if d.errs().len() == k {
                    out.hex = check_fill_hex(&hex, &mp, value, d).unwrap_or_default();
                }
            }
            "transparency" => {
                d.value(value, &mp, &mut out.transparency);
                if d.errs().len() == k && !(out.transparency >= 0.0 && out.transparency <= 100.0) {
                    d.add(
                        cli::err!(
                            cli::CODE_INVALID_OPERATION,
                            mp,
                            "transparency {}: want a percent from 0 to 100",
                            v_f64(out.transparency)
                        ),
                        value,
                    );
                }
            }
            _ => d.add(
                cli::err!(cli::CODE_INVALID_PLAN, mp, "unknown field {}", q(&m.key))
                    .with_hint(d.fields_hint(&m.key, &["hex", "transparency"])),
                value,
            ),
        }
    }
    if !seen_hex {
        d.fail(
            cli::CODE_INVALID_PLAN,
            &cli::join(path, "hex"),
            v,
            "missing field \"hex\"",
        );
    }
    if d.errs().len() > n {
        return None;
    }
    Some(Rc::new(out))
}

/// layerNameOK reports whether s may be stored as a layer's Name: not
/// empty, and no control character (XML cannot store most of them, and
/// a layer address must not hide them).
pub(crate) fn layer_name_ok(s: &str) -> bool {
    !s.is_empty() && !gostd::strings::contains_func(s, gostd::unicode::is_control)
}

/// decodeLayerMembers decodes object.set's and object.add's layers: an
/// array (possibly empty) of layer addresses as read shows them
/// (page0/layer:Connector, or $name/layer:Connector). A value of
/// another form and an item that is not a string are invalid_plan
/// faults; an item that is not a layer address and an address given
/// twice, and one holding a character XML cannot store, are
/// invalid_operation faults at the item.
pub(crate) fn decode_layer_members(
    v: Option<&cli::Value>,
    path: &str,
    d: &mut cli::Decoder,
) -> Option<Vec<String>> {
    let v = v?;
    if v.kind != cli::Kind::Array {
        d.fail(
            cli::CODE_INVALID_PLAN,
            path,
            v,
            format!("expected an array of layer addresses, found {}", v.kind),
        );
        return None;
    }
    let mut out = vec![String::new(); v.items.len()];
    let mut seen: HashSet<String> = HashSet::new();
    for (i, (item, addr)) in v.items.iter().zip(&mut out).enumerate() {
        let item = &**item;
        let ip = cli::index(path, i as i64);
        let n = d.errs().len();
        d.value(item, &ip, addr);
        if d.errs().len() > n {
            continue;
        }
        // A character XML cannot store names no layer of any
        // document: a malformed address, refused with the plan
        // (ruling D4), not a layer the run fails to find.
        if !d.xml_text(item, &ip, "layer address") {
            continue;
        }
        if !layer_address_ok(addr) {
            let hint = format!(
                "a layer as read shows it in layers: {}, or {}",
                vsd::layer_id("page0", "Connector"),
                vsd::layer_id("$name", "Connector")
            );
            d.add(
                cli::err!(
                    cli::CODE_INVALID_OPERATION,
                    ip,
                    "{} is not a layer address",
                    q(addr)
                )
                .with_hint(hint),
                item,
            );
            continue;
        }
        if !seen.insert(addr.clone()) {
            d.add(
                cli::err!(
                    cli::CODE_INVALID_OPERATION,
                    ip,
                    "layer {addr} is given twice"
                ),
                item,
            );
        }
    }
    Some(out)
}

/// layerAddressOK reports whether s has the form of a layer address: a
/// page layer (vsd.Parse gives KindLayer), or a $name alias followed by
/// /layer:<name>.
pub(crate) fn layer_address_ok(s: &str) -> bool {
    // What follows an alias is checked as it would follow a page.
    let s = match split_alias(s) {
        Some((_, suffix)) => format!("page0{suffix}"),
        None => s.to_string(),
    };
    vsd::parse(&s).is_ok_and(|a| a.kind == vsd::KIND_LAYER)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode<T>(
        text: &str,
        f: impl Fn(Option<&cli::Value>, &str, &mut cli::Decoder) -> Option<T>,
    ) -> (Option<T>, Vec<String>) {
        let v = cli::parse_json(text.as_bytes()).unwrap();
        let mut d = cli::Decoder::new(text.as_bytes());
        let out = f(Some(&v), "layers", &mut d);
        (out, d.errs().iter().map(|e| e.to_string()).collect())
    }

    #[test]
    fn layers_in_reads_form() {
        let (got, errs) = decode(
            r#"[{"id":"page0/layer:A","index":0,"visible":true,"print":false,"lock":true},{"index":2,"color":"none"}]"#,
            decode_layers,
        );
        assert!(errs.is_empty(), "{errs:?}");
        let got = got.unwrap();
        assert_eq!((got[0].index, got[0].name.as_deref()), (Some(0), None));
        assert_eq!(
            (got[0].visible, got[0].print, got[0].lock),
            (Some(true), Some(false), Some(true))
        );
        assert_eq!((got[1].index, got[1].visible), (Some(2), None));
        assert!(got[1].color.as_ref().unwrap().none);
        assert!(decode("[]", decode_layers).0.unwrap().is_empty());
    }

    #[test]
    fn layer_faults_are_reported_together() {
        let (_, errs) = decode(
            r#"[{"index":0},{"index":0},{"index":-1},{"visible":true},{"bogus":1,"index":4},"L"]"#,
            decode_layers,
        );
        let want = [
            "invalid_operation layers[1].index: layer index 0 is given twice",
            "invalid_operation layers[2].index: index -1: a layer index is 0 or more",
            "invalid_operation layers[3]: a new layer (no index) needs a name",
            "invalid_plan layers[4].bogus: unknown field \"bogus\"",
            "invalid_plan layers[5]: expected a layer object, found a string",
        ];
        assert_eq!(errs, want);
    }

    #[test]
    fn layer_names() {
        assert!(layer_name_ok("Two words"));
        assert!(!layer_name_ok("") && !layer_name_ok("a\u{7}") && !layer_name_ok("a\u{85}"));
    }

    #[test]
    fn layer_color_faults() {
        let (got, errs) = decode(r#"{"transparency":100.5,"alpha":1}"#, decode_layer_color);
        assert!(got.is_none());
        let want = [
            "invalid_operation layers.transparency: transparency 100.5: want a percent from 0 to 100",
            "invalid_plan layers.alpha: unknown field \"alpha\"",
            "invalid_plan layers.hex: missing field \"hex\"",
        ];
        assert_eq!(errs, want);
    }
}
