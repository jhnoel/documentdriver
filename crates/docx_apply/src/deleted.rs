use std::collections::HashSet;

/// inputSections returns the handles of the sections of d that a body
/// paragraph ends ("section:<paraId>", as read shows them): the
/// boundaries the input had, before the plan.
pub(crate) fn input_sections(d: &docx_model::Document) -> HashSet<String> {
    let index = d.para_ids();
    let mut out = HashSet::new();
    for s in docx_view::sect_pr_nodes(&d.xml) {
        // The body's own sectPr is section:final.
        let Some(ppr) = s.parent().filter(|p| docx_model::is_w(*p, "pPr")) else {
            continue;
        };
        if let Some(id) = ppr.parent().and_then(|p| index.ids.get(&p)) {
            out.insert(format!("section:{}", id.id));
        }
    }
    out
}

/// inputRemoved returns the addresses the operations deleted through
/// their fields (removed, in operation order) as deleted lists them
/// (docs/contract.md §4: what the input had, each once): a section
/// boundary the input did not have (an earlier operation added it) is
/// left out, and one removed again after being added back is listed
/// once. Other addresses are kept as reported.
pub(crate) fn input_removed(removed: &[String], sections: &HashSet<String>) -> Vec<String> {
    let mut listed = HashSet::new();
    removed
        .iter()
        .filter(|a| !a.starts_with("section:") || sections.contains(*a) && listed.insert(*a))
        .cloned()
        .collect()
}

/// inputContent returns removed without the content of paragraphs the
/// input did not have ("<paraId>/equation:1" of a paragraph an earlier
/// operation inserted); has lists the paragraphs it had.
pub(crate) fn input_content(removed: &[String], has: &HashSet<String>) -> Vec<String> {
    removed
        .iter()
        .filter(|a| a.split_once('/').is_none_or(|(p, _)| has.contains(p)))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removed_sections_are_the_inputs_once() {
        let removed = [
            "section:A",
            "0A1B2C3D/equation:1",
            "section:B",
            "section:A",
            "0A1B2C3D/equation:1",
        ]
        .map(String::from);
        let got = input_removed(&removed, &["section:A".to_string()].into());
        assert_eq!(
            got,
            ["section:A", "0A1B2C3D/equation:1", "0A1B2C3D/equation:1"]
        );
    }
}
