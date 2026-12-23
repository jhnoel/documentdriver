/// hazardsHelp is `xlsx help hazards`: the hazards an apply or create
/// result lists. What the integrity check finds is generated from
/// xlsx_integrity::kinds, by the reason a hazard gives, so that one place
/// lists it.
pub(crate) fn hazards_help() -> String {
    let mut b = plan::hazards_help("xlsx");
    b += "\nWhat the integrity check finds under each reason of a defect; its detail\nstarts with the name.\n";
    let kinds = xlsx_integrity::kinds();
    let width = kinds.iter().map(|k| k.kind.len()).max().unwrap_or(0);
    for (reason, _) in plan::DEFECT_REASONS {
        b += &format!("\n{reason}:\n");
        for k in kinds
            .iter()
            .filter(|k| xlsx_integrity::reason(&k.kind) == reason)
        {
            b += &format!("  {:<width$}  {}\n", k.kind, k.doc);
        }
    }
    b
}
