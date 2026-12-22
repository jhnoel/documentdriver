/// formulaCell is one cell a write refuses because vsdx does not
/// evaluate its formula: the cell's stored name and formula.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct FormulaCell {
    pub(crate) name: String,
    pub(crate) formula: String,
}

/// formulaRefusal reports the refusal of a write to the address
/// whose cells are bound to formulas vsdx does not evaluate:
/// operation_failed at field (the field written, at for
/// object.move), message "<address> <cell> is bound to a formula
/// vsdx does not evaluate", and detail each cell as
/// "<cell> F=<formula>", "; "-separated, at most ten.
pub(crate) fn formula_refusal(
    address: &str,
    field: &str,
    cells: &[FormulaCell],
) -> std::result::Result<(), gostd::Error> {
    if cells.is_empty() {
        return Ok(());
    }
    let names: Vec<&str> = cells.iter().map(|c| c.name.as_str()).collect();
    let parts: Vec<String> = cells
        .iter()
        .take(10)
        .map(|c| format!("{} F={}", c.name, c.formula))
        .collect();
    let e = cli::err!(
        cli::CODE_OPERATION_FAILED,
        field,
        "{address} {} is bound to a formula vsdx does not evaluate",
        names.join(", ")
    );
    Err(e.with_detail(parts.join("; ")).into())
}
