use std::collections::HashSet;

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
