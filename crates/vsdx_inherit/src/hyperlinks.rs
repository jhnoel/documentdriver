use crate::*;

/// Hyperlink is one effective Hyperlink row of a shape in read's form
/// (docs/contract.md §8): the row name, the six text cells as stored
/// ("" when no sheet on the chain stores the cell), the three boolean
/// cells (false when absent), where the row is stored, and the cells
/// whose stored value is not a boolean (Bad), which read leaves out
/// and names in omitted. Read shows it and object.set compares a plan's
/// hyperlinks with it, so both use this one decoding.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Hyperlink {
    pub name: String,
    pub description: String,
    pub address: String,
    pub sub_address: String,
    pub extra_info: String,
    pub frame: String,
    pub sort_key: String,
    pub new_window: bool,
    pub default: bool,
    pub invisible: bool,
    pub origin: Origin,
    pub bad: Vec<String>,
}

impl Resolver {
    /// Hyperlinks returns the effective Hyperlink rows of s in Rows order
    /// (the master's rows, then the shape's own), each cell resolved
    /// through Cell (the shape's own, else its master's).
    pub fn hyperlinks(&self, s: Option<&Shape>) -> Vec<Hyperlink> {
        let mut out = Vec::new();
        for row in self.rows(s, vsdx_vsd::SECTION_HYPERLINK) {
            let cell =
                |name: &'static str| self.cell(s, &row.key.with_cell(name)).map(|(c, _)| c.v);
            let text = |name: &'static str| cell(name).unwrap_or_default().into_owned();
            let mut bad = Vec::new();
            let mut flag = |name: &'static str| {
                let Some(v) = cell(name) else { return false };
                vsdx_vsd::bool(&v).unwrap_or_else(|| {
                    bad.push(name.to_string());
                    false
                })
            };
            let new_window = flag(vsdx_vsd::CELL_LINK_NEW_WINDOW);
            let default = flag(vsdx_vsd::CELL_LINK_DEFAULT);
            let invisible = flag(vsdx_vsd::CELL_LINK_INVISIBLE);
            out.push(Hyperlink {
                name: row.key.row.to_string(),
                description: text(vsdx_vsd::CELL_LINK_DESCRIPTION),
                address: text(vsdx_vsd::CELL_LINK_ADDRESS),
                sub_address: text(vsdx_vsd::CELL_LINK_SUB_ADDRESS),
                extra_info: text(vsdx_vsd::CELL_LINK_EXTRA_INFO),
                frame: text(vsdx_vsd::CELL_LINK_FRAME),
                sort_key: text(vsdx_vsd::CELL_LINK_SORT_KEY),
                new_window,
                default,
                invisible,
                origin: row.origin,
                bad,
            });
        }
        out
    }
}
