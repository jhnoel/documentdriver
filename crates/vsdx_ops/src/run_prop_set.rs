use crate::*;
use gostd::json::Value;
use std::rc::Rc;

impl PropSetSpec {
    /// Run sets a shape data row's value: it checks the row exists and is
    /// not data-linked, encodes the plan value by the row's type, and
    /// writes it through the edit layer when its Value formula is a
    /// constant. A value equal to what read shows writes nothing, whether
    /// the row is local or inherited from the master (chunk CC8) and
    /// whatever its formula. Changed: the
    /// row's address, or nothing for such a no-op.
    pub fn run(
        &self,
        ws: &Rc<vsdx_edit::Workspace>,
        aliases: &std::collections::BTreeMap<String, String>,
        _arg2: &str,
        _arg3: Rc<dyn ids::Source>,
    ) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        let (shape_addr, row_name) = resolve_prop(&self.at, aliases)?;
        target_refusal(ws, &shape_addr, "at", false)?;
        let state = writable_prop(ws, &shape_addr, &row_name)?;
        let prop = vsdx_vsd::prop_id(&shape_addr, &row_name);
        if matches!(self.value, Value::Null) {
            return Err(cli::err!(cli::CODE_OPERATION_FAILED, "value", "value is required").into());
        }
        let (v, _) = encode_prop_value(&state.type_name, &self.value)
            .map_err(|e| cli::err!(cli::CODE_OPERATION_FAILED, "value", "{e}"))?;
        let stored = prop_effective_text(ws, &shape_addr, &row_name)?;
        if prop_value_equal(&state.type_name, &stored, &self.value) {
            return Ok(Default::default());
        }
        // Checked after equality: read's value sent back to a formula-bound
        // row writes nothing rather than refusing.
        if prop_value_refusal(&row_name, &state.formula, state.has_formula).is_err() {
            formula_refusal(
                &prop,
                "value",
                &[FormulaCell {
                    name: "Value".to_string(),
                    formula: state.formula,
                }],
            )?;
        }
        ws.set_prop(&shape_addr, &row_name, &v, &state.unit)
            .map_err(prop_edit_err)?;
        Ok((String::new(), vec![prop], Vec::new(), String::new()))
    }
}

/// writableProp returns the state of the row row_name on the shape at
/// shape_addr, refusing a row that does not exist (not_found at at) and
/// one that is data-linked (operation_failed at at).
pub(crate) fn writable_prop(
    ws: &vsdx_edit::Workspace,
    shape_addr: &str,
    row_name: &str,
) -> std::result::Result<vsdx_edit::PropState, gostd::Error> {
    let state = ws.prop_state(shape_addr, row_name).map_err(prop_edit_err)?;
    if !state.exists {
        return Err(cli::err!(
            cli::CODE_NOT_FOUND,
            "at",
            "no row named {} on {shape_addr}",
            gostd::fmt::q(row_name)
        )
        .into());
    }
    if state.linked {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "at",
            "{} is data-linked",
            vsdx_vsd::prop_id(shape_addr, row_name)
        )
        .into());
    }
    Ok(state)
}

/// propEffectiveText returns the effective stored Value text of the
/// row rowName on the shape at shapeAddr (the shape's own sheet from
/// the working tree, then its master), or "" when no sheet stores a
/// Value. Chunk CC8.
pub(crate) fn prop_effective_text(
    ws: &vsdx_edit::Workspace,
    shape_addr: &str,
    row_name: &str,
) -> std::result::Result<String, gostd::Error> {
    // The workspace's document has the pages earlier operations added; a
    // document opened from the package does not (hunt7 #1).
    let d = ws.doc();
    if d.kind.get() == vsdx_doc::STENCIL {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "at",
            "{shape_addr} is in a stencil: stencils cannot be edited"
        )
        .into());
    }
    let a = vsdx_vsd::parse(shape_addr).map_err(|e| cli::err!(cli::CODE_NOT_FOUND, "at", "{e}"))?;
    let (part, root) = page_contents(ws, &a)?;
    let Some(node) = ws.shape_in(&part, root, a.shape, a.dup) else {
        return Err(cli::err!(cli::CODE_NOT_FOUND, "at", "no {shape_addr}: not found").into());
    };
    let key = vsdx_sheet::named_row_cell(vsdx_vsd::SECTION_PROPERTY, row_name.to_string(), "Value");
    let cell = vsdx_inherit::new(&d).cell(Some(&text_shape_of(node)), &key);
    Ok(cell.map(|(c, _)| c.v).unwrap_or_default().into_owned())
}

/// propValueEqual reports whether the plan value value equals the
/// stored text stored as read shows it for a row of typeName: a
/// string by text, a number by value, a boolean by value and a date
/// by its stored text. A stored value that does not parse as its
/// type is never equal. Chunk CC8.
pub(crate) fn prop_value_equal(type_name: &str, stored: &str, value: &Value) -> bool {
    match type_name {
        "number" | "currency" => {
            prop_number(value).is_some_and(|want| vsdx_vsd::number(stored) == Some(want))
        }
        "boolean" => value
            .as_bool()
            .is_some_and(|want| vsdx_vsd::bool(stored) == Some(want)),
        "date" => prop_date(value).is_ok_and(|want| want == stored),
        _ => value.as_str() == Some(stored),
    }
}
