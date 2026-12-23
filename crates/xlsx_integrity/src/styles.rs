use crate::*;
use ooxml_tree::Node;
use std::collections::BTreeSet;

/// styleCounts is what styles.xml says the sheets may index.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct StyleCounts {
    /// -1 unknown
    pub(crate) cell_xfs: i64,
    /// dxfs is the number of dxfs entries (sml.Entries; 0 when the list
    /// is absent), -1 when it is unknown: the part cannot be read, or the
    /// list holds an mc:AlternateContent whose branches differ.
    pub(crate) dxfs: i64,
}

/// nonEmpty are the style lists Excel needs at least one entry in (dxfs may
/// be empty: Excel writes it so).
pub(crate) const NON_EMPTY: [&str; 6] = [
    "fonts",
    "fills",
    "borders",
    "cellStyleXfs",
    "cellXfs",
    "numFmts",
];

impl Checker {
    /// checkStyles reads styles.xml (a small part, as a tree) and checks the
    /// lists the gate cares about: the cellXfs count, the ids each xf holds
    /// against the lists they index, and the counts and emptiness of lists.
    pub(crate) fn check_styles(&self, name: &str) -> StyleCounts {
        let mut out = StyleCounts {
            cell_xfs: -1,
            dxfs: -1,
        };
        let Some(doc) = self.tree(name) else {
            return out;
        };
        let Some(root) = doc.root().filter(|r| r.is(xlsx_sml::NS_MAIN, "styleSheet")) else {
            self.f
                .add(STYLES_MISSING, name, "root", "root is not styleSheet");
            return out;
        };
        // list returns the entries of the list element local
        // (sml.Entries of members named member: an mc:AlternateContent is
        // its Fallback's members; None when the list is absent) and their
        // number, checking its count and emptiness. When its entries
        // cannot be indexed, k is -1 and neither is checked.
        let list = |local: &str, member: &str| -> (Option<Vec<Node>>, i64) {
            let Some(n) = root.child(xlsx_sml::NS_MAIN, local) else {
                return (None, -1);
            };
            let (entries, ok) = xlsx_sml::entries(n, member);
            if !ok {
                return (Some(entries), -1);
            }
            let k = entries.len() as i64;
            if let Some(v) = n.attr("count")
                && xlsx_sml::parse_index(&v) != Some(k)
            {
                self.f.add(
                    STYLES_COUNT,
                    name,
                    local,
                    &format!("{local} count {v}, {k} entries"),
                );
            }
            if k == 0 && NON_EMPTY.contains(&local) {
                self.f.add(
                    STYLES_EMPTY,
                    name,
                    local,
                    &format!("{local} has no entries"),
                );
            }
            (Some(entries), k)
        };
        let (_, n_fonts) = list("fonts", "font");
        let (_, n_fills) = list("fills", "fill");
        let (_, n_borders) = list("borders", "border");
        let (_, n_style_xfs) = list("cellStyleXfs", "xf");
        let (xfs, n_xfs) = list("cellXfs", "xf");
        let (num_fmts, _) = list("numFmts", "numFmt");
        list("cellStyles", "cellStyle");
        out.dxfs = match list("dxfs", "dxf") {
            (None, _) => 0,
            (Some(_), k) => k,
        };
        let Some(xfs) = xfs else {
            self.f.add(STYLES_MISSING, name, "cellXfs", "no cellXfs");
            return out;
        };
        out.cell_xfs = n_xfs;
        let custom: BTreeSet<i64> = num_fmts
            .unwrap_or_default()
            .into_iter()
            .filter_map(|e| xlsx_sml::parse_index(&attr(e, "numFmtId")))
            .collect();
        for xf in xfs {
            for (key, limit) in [
                ("fontId", n_fonts),
                ("fillId", n_fills),
                ("borderId", n_borders),
                ("xfId", n_style_xfs),
            ] {
                let Some(v) = xf.attr(key) else {
                    continue;
                };
                if xlsx_sml::parse_index(&v).is_none_or(|id| limit >= 0 && id >= limit) {
                    self.f.add(
                        STYLES_RANGE,
                        name,
                        key,
                        &format!("cellXfs xf has {key}={v}, the list has {limit}"),
                    );
                }
            }
            if let Some(v) = xf.attr("numFmtId")
                && xlsx_sml::parse_index(&v).is_none_or(|id| id >= 164 && !custom.contains(&id))
            {
                self.f.add(
                    STYLES_RANGE,
                    name,
                    "numFmtId",
                    &format!("cellXfs xf has numFmtId={v} with no numFmt"),
                );
            }
        }
        out
    }
}
