use crate::*;

/// checkPageAddTogether is the extra rule that to and position go
/// together on page.add: it applies to page.add, and reports the pair
/// as one fault at the operation when exactly one of them is set.
pub(crate) fn check_page_add_together(s: &dyn Spec) -> Option<(String, String)> {
    let v = spec_as::<PageAddSpec>(s)?;
    if v.to.is_empty() != v.position.is_empty() {
        return broken(
            "to and position go together: the page the new one goes next to, and before or after",
            "",
        );
    }
    None
}
