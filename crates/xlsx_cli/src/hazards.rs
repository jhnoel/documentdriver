/// hazardsHelp is `xlsx help hazards`: the kinds an apply or create
/// result's hazards take. The integrity check's kinds are generated from
/// integrity.Kinds (ruling C13: one place lists them, never a
/// hand-kept list in the contract); TestHelpHazards checks that every
/// kind findings.go declares is there.
pub(crate) fn hazards_help() -> String {
    let mut b = String::from(
        r##"Hazards in an apply or create result: {"kind", "id", "detail", "new"}.
new is true when the plan made the hazard, false when the input had it.

The tool's own kinds:
  stale-values  id "workbook": the save asks Excel to recalculate on open, so
                stored values of formula cells may be out of date until then.
  ref-error     id the cell or name: a delete turned a reference in its
                formula into #REF!.

The integrity check runs on the parts the plan changed. A fault the plan
would introduce refuses the plan (invalid_output); a fault the input
already had in a changed part is a hazard of the check's kind, id the
part. The check's kinds:
"##,
    );
    let kinds = xlsx_integrity::kinds();
    let width = kinds.iter().map(|k| k.kind.len()).max().unwrap_or(0);
    for k in &kinds {
        b += &format!("  {:<width$}  {}\n", k.kind, k.doc);
    }
    b
}
