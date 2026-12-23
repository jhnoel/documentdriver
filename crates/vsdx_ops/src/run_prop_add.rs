use crate::*;
use gostd::json::Value;
use std::rc::Rc;

impl PropAddSpec {
    /// Run adds a shape data row to the shape at At: it encodes Value by
    /// Type, asks the edit layer for the row's effective state (a row
    /// already there, by name, is refused), and writes a full Property
    /// row. Changed: the new row's address.
    pub fn run(
        &self,
        ws: &Rc<vsdx_edit::Workspace>,
        aliases: &std::collections::BTreeMap<String, String>,
        _arg2: &str,
        _arg3: Rc<dyn ids::Source>,
    ) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        let shape_addr = resolve_shape(&self.at, aliases)?;
        target_refusal(ws, &shape_addr, "at", false)?;
        let Some(type_code) = vsdx_edit::prop_type_code(&self.type_) else {
            return Err(cli::err!(
                cli::CODE_OPERATION_FAILED,
                "type",
                "unknown type {}",
                gostd::fmt::q(&self.type_)
            )
            .into());
        };
        let (v, u) = encode_add_value(&self.type_, &self.value)
            .map_err(|e| cli::err!(cli::CODE_OPERATION_FAILED, "value", "{e}"))?;
        let state = ws
            .prop_state(&shape_addr, &self.name)
            .map_err(prop_edit_err)?;
        if state.exists {
            let name = gostd::fmt::q(&self.name);
            return Err(cli::err!(
                cli::CODE_OPERATION_FAILED,
                "name",
                "a row named {name} already exists on {shape_addr}"
            )
            .into());
        }
        let mut add = vsdx_edit::PropAdd::default();
        add.name = self.name.clone();
        add.label = if self.label.is_empty() {
            self.name.clone()
        } else {
            self.label.clone()
        };
        add.format = self.format.clone();
        add.type_code = type_code;
        (add.v, add.u) = (v, u);
        ws.add_prop(&shape_addr, &add).map_err(prop_edit_err)?;
        Ok((
            String::new(),
            vec![vsdx_vsd::prop_id(&shape_addr, &self.name)],
            Vec::new(),
            String::new(),
        ))
    }
}

/// propEditErr returns err of an edit-layer call of a prop operation in
/// the contract's terms: a missing shape is not_found at at, an
/// unreadable part stays unreadable_target, anything else is internal.
pub(crate) fn prop_edit_err(err: gostd::Error) -> gostd::Error {
    if err.is(&vsdx_edit::err_not_found()) {
        return cli::err!(cli::CODE_NOT_FOUND, "at", "{err}").into();
    }
    if err.find::<vsdx_edit::Unreadable>().is_some() {
        return err;
    }
    cli::err!(cli::CODE_INTERNAL, "", "{err}").into()
}

/// resolveShape resolves At to a canonical page shape address, through
/// a $name alias (with what may follow it, $p/s5) when At is one.
pub(crate) fn resolve_shape(
    at: &str,
    aliases: &std::collections::BTreeMap<String, String>,
) -> std::result::Result<String, gostd::Error> {
    let rc = resolve_alias(at, aliases, "at")?;
    let a = vsdx_vsd::parse(&rc).map_err(|e| cli::err!(cli::CODE_NOT_FOUND, "at", "{e}"))?;
    if a.kind != vsdx_vsd::KIND_SHAPE || a.in_master {
        return Err(cli::err!(cli::CODE_OPERATION_FAILED, "at", "{at} is not a page shape").into());
    }
    Ok(canonical_shape(&a))
}

/// resolveProp resolves At to the shape address and row name of a shape
/// data row, through a $name alias (bare, or with what may follow it:
/// $r/prop:Cost, $p/s5/prop:Cost) when At is one.
pub(crate) fn resolve_prop(
    at: &str,
    aliases: &std::collections::BTreeMap<String, String>,
) -> std::result::Result<(String, String), gostd::Error> {
    let not_a_row = || {
        cli::err!(
            cli::CODE_OPERATION_FAILED,
            "at",
            "at must name a shape data row or $name"
        )
    };
    let resolved = resolve_alias(at, aliases, "at")?;
    let a = match vsdx_vsd::parse(&resolved) {
        Ok(a) => a,
        Err(_) if split_alias(at).is_some_and(|(_, suffix)| !suffix.is_empty()) => {
            return Err(not_a_row().into());
        }
        Err(e) => return Err(cli::err!(cli::CODE_NOT_FOUND, "at", "{e}").into()),
    };
    if a.kind != vsdx_vsd::KIND_PROP || a.in_master || a.name.is_empty() {
        return Err(not_a_row().into());
    }
    Ok((canonical_shape(&a), a.name))
}

/// canonicalShape returns the canonical address of the shape a names.
pub(crate) fn canonical_shape(a: &vsdx_vsd::Address) -> String {
    vsdx_vsd::shape_id(&vsdx_vsd::page_id(a.container, a.page_dup), a.shape, a.dup)
}

/// propValueRefusal reports whether f is a formula the writes allow:
/// absent, Inh, No Formula, THEMEVAL() or THEMEGUARD(...), or a
/// constant number with an optional unit. Anything else is refused
/// in the formula refusal form at value, with the cell and formula
/// in the detail.
pub(crate) fn prop_value_refusal(
    row: &str,
    f: &str,
    has_f: bool,
) -> std::result::Result<(), gostd::Error> {
    if !has_f || f.is_empty() || f == vsdx_vsd::FORMULA_INHERITED || f == vsdx_vsd::FORMULA_NONE {
        return Ok(());
    }
    if f == "THEMEVAL()" || f.starts_with("THEMEGUARD(") || is_number_constant(f) {
        return Ok(());
    }
    Err(cli::err!(
        cli::CODE_OPERATION_FAILED,
        "value",
        "Prop.{row}.Value is bound to a formula vsdx does not evaluate"
    )
    .with_detail(format!("Value F={f}"))
    .into())
}

/// isNumberConstant reports whether f is a constant number with an
/// optional unit ("20", "-1.5", "1 MM").
pub(crate) fn is_number_constant(f: &str) -> bool {
    let t = gostd::strings::trim_space(f);
    if vsdx_vsd::number(t).is_some() {
        return true;
    }
    let Some((head, unit)) = t.split_once(' ') else {
        return false;
    };
    vsdx_vsd::number(gostd::strings::trim_space(head)).is_some()
        && !gostd::strings::trim_space(unit).is_empty()
}

/// encodeAddValue encodes a plan value for prop.add by its type: the
/// stored V and U. An absent value (nil) gives the type's empty
/// value.
pub(crate) fn encode_add_value(
    type_name: &str,
    value: &Value,
) -> std::result::Result<(String, String), gostd::Error> {
    if matches!(value, Value::Null) {
        return default_add_value(type_name);
    }
    encode_prop_value(type_name, value)
}

/// defaultAddValue returns the stored V and U of an absent prop.add
/// value for its type.
pub(crate) fn default_add_value(
    type_name: &str,
) -> std::result::Result<(String, String), gostd::Error> {
    let (v, u) = match type_name {
        "string" | "fixed_list" | "variable_list" => ("", "STR"),
        "duration" => ("", ""),
        "number" => ("0", ""),
        "currency" => ("0", "CY"),
        "boolean" => ("0", "BOOL"),
        "date" => ("", "DATE"),
        _ => gostd::bail!("unknown type {}", gostd::fmt::q(type_name)),
    };
    Ok((v.to_string(), u.to_string()))
}

/// encodePropValue encodes a present plan value by its type: the
/// stored V and U, with a refusal when the value is not the type's
/// form.
pub(crate) fn encode_prop_value(
    type_name: &str,
    value: &Value,
) -> std::result::Result<(String, String), gostd::Error> {
    let must_be = |form: &str| gostd::errorf!("value for type {type_name} must be a {form}");
    let (v, u) = match type_name {
        "string" | "fixed_list" | "variable_list" | "duration" => {
            let s = value.as_str().ok_or_else(|| must_be("string"))?;
            (
                s.to_string(),
                if type_name == "duration" { "" } else { "STR" },
            )
        }
        "number" | "currency" => {
            let f = prop_number(value).ok_or_else(|| must_be("number"))?;
            (
                vsdx_vsd::format_inches(f),
                if type_name == "currency" { "CY" } else { "" },
            )
        }
        "boolean" => (
            link_bool(value.as_bool().ok_or_else(|| must_be("boolean"))?),
            "BOOL",
        ),
        "date" => (prop_date(value)?, "DATE"),
        _ => gostd::bail!("unknown type {}", gostd::fmt::q(type_name)),
    };
    Ok((v, u.to_string()))
}

/// propNumber returns a plan value as a number.
pub(crate) fn prop_number(value: &Value) -> Option<f64> {
    match value {
        Value::Float(f) => Some(*f),
        Value::Int(i) => Some(*i as f64),
        _ => None,
    }
}

/// propDate returns the date text of a plan date value, which read
/// shows as {"date": "2024-03-01T00:00:00"}: the string must be
/// YYYY-MM-DDThh:mm:ss (chunk CC8, checked before open in rules, and
/// again here for a caller that builds the spec directly).
pub(crate) fn prop_date(value: &Value) -> std::result::Result<String, gostd::Error> {
    let date = value
        .as_object()
        .filter(|m| m.len() == 1)
        .and_then(|m| m.get("date")?.as_str());
    let Some(s) = date else {
        gostd::bail!("value for type date must be {{\"date\": \"YYYY-MM-DDThh:mm:ss\"}}");
    };
    if !valid_prop_date_text(s) {
        gostd::bail!("date value {} is not YYYY-MM-DDThh:mm:ss", gostd::fmt::q(s));
    }
    Ok(s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prop_value_formula() {
        for (f, has_f, ok) in [
            ("", false, true),
            ("Inh", true, true),
            ("No Formula", true, true),
            ("THEMEVAL()", true, true),
            ("THEMEGUARD(1)", true, true),
            ("20", true, true),
            ("1 MM", true, true),
            ("Width*0.5", true, false),
            ("GUARD(1)", true, false),
            ("PAR(PNT(1,2))", true, false),
        ] {
            let got = prop_value_refusal("Cost", f, has_f);
            assert_eq!(got.is_ok(), ok, "{f}");
            if let Err(e) = got {
                let e = e.find::<cli::Error>().unwrap();
                let e = e.downcast_ref::<cli::Error>().unwrap();
                assert_eq!(
                    (e.code.as_str(), e.path.as_str()),
                    (cli::CODE_OPERATION_FAILED, "value")
                );
                assert_eq!(e.detail, format!("Value F={f}"));
            }
        }
    }

    #[test]
    fn prop_values_encode_by_type() {
        let enc = |t: &str, v: Value| encode_add_value(t, &v).map_err(|e| e.to_string());
        let pair = |v: &str, u: &str| Ok((v.to_string(), u.to_string()));
        let date = |s: &str| {
            Value::Object(std::collections::BTreeMap::from([(
                "date".to_string(),
                Value::String(s.to_string()),
            )]))
        };
        assert_eq!(enc("string", Value::Null), pair("", "STR"));
        assert_eq!(enc("currency", Value::Null), pair("0", "CY"));
        assert_eq!(enc("number", Value::Float(1.5)), pair("1.5", ""));
        assert_eq!(
            enc("duration", Value::String("2 eh".into())),
            pair("2 eh", "")
        );
        assert_eq!(enc("boolean", Value::Bool(true)), pair("1", "BOOL"));
        assert_eq!(
            enc("date", date("2024-03-01T00:00:00")),
            pair("2024-03-01T00:00:00", "DATE")
        );
        assert_eq!(
            enc("date", date("2024")),
            Err("date value \"2024\" is not YYYY-MM-DDThh:mm:ss".to_string())
        );
        assert_eq!(
            enc("boolean", Value::Float(1.0)),
            Err("value for type boolean must be a boolean".to_string())
        );
        assert_eq!(
            enc("nope", Value::Null),
            Err("unknown type \"nope\"".to_string())
        );
    }
}
