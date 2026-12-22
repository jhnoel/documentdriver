use crate::*;
use xlsx_sheet::SheetBox;

impl Book {
    /// hyperlinks returns the entries of links (the sheet's, in document
    /// order) whose range intersects rows r1..r2, columns c1..c2, unclipped.
    /// A link's URL is the target of its r:id relationship in the sheet's
    /// relationships, which must be an external hyperlink relationship.
    /// Left out, each with a NoteHyperlink note at the link's range (or the
    /// sheet): a range that does not parse as a cell or area, an r:id whose
    /// relationship is missing, not of the hyperlink type or not external,
    /// or any r:id when the sheet's relationships cannot be read. The
    /// relationships are read only when a link in the rectangle has an r:id.
    /// The second result holds each entry's areas (one), for the read's cut.
    pub(crate) fn hyperlinks(
        &self,
        sh: &SheetInfo,
        links: &[xlsx_sheet::Hyperlink],
        r1: i64,
        c1: i64,
        r2: i64,
        c2: i64,
    ) -> (Vec<HyperlinkEntry>, Vec<Vec<SheetBox>>) {
        let mut out = Vec::new();
        let mut boxes = Vec::new();
        let mut rels = None;
        let mut rels_tried = false;
        for h in links {
            if !h.area_ok {
                self.notes.add(
                    xlsx_model::NOTE_HYPERLINK,
                    &xlsx_model::sheet_id(&sh.name),
                    "a hyperlink whose range does not parse is left out",
                );
                continue;
            }
            let (a, c, d, e) = h.area.bounds();
            if a > r2 || d < r1 || c > c2 || e < c1 {
                continue;
            }
            let at = xlsx_model::area(&sh.name, a, c, d, e);
            let mut entry = HyperlinkEntry {
                at: at.clone(),
                url: String::new(),
                location: h.location.clone(),
                display: h.display.clone(),
                tooltip: h.tooltip.clone(),
            };
            if !h.rid.is_empty() {
                if !rels_tried {
                    rels_tried = true;
                    match self.pkg.rels(&sh.part) {
                        Ok(r) => rels = Some(r),
                        Err(err) => {
                            self.record_limit(&err);
                            self.notes.add(xlsx_model::NOTE_PART, &sh.part, "the sheet's relationships cannot be read; hyperlinks to URLs are left out");
                        }
                    }
                }
                let Some(rels) = &rels else {
                    continue;
                };
                match rels.get(&h.rid).filter(|r| {
                    ooxml_ctypes::is(&r.type_, ooxml_ctypes::REL_HYPERLINK) && r.external()
                }) {
                    Some(r) => entry.url = r.target.clone(),
                    None => {
                        self.notes.add(xlsx_model::NOTE_HYPERLINK, &at, "the hyperlink's relationship is missing or is not an external hyperlink; it is left out");
                        continue;
                    }
                }
            }
            out.push(entry);
            boxes.push(vec![SheetBox {
                r1: a,
                c1: c,
                r2: d,
                c2: e,
            }]);
        }
        (out, boxes)
    }
}
