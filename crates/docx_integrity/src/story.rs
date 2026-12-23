use crate::*;
use gostd::{strconv, strings};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::slice::from_ref;

/// ElementsBy holds elements in document order under a key.
type ElementsBy = BTreeMap<String, Vec<Rc<Element>>>;

/// group adds n to the elements of key.
fn group(by: &mut ElementsBy, key: &str, n: &Rc<Element>) {
    match by.get_mut(key) {
        Some(els) => els.push(n.clone()),
        None => {
            by.insert(key.to_string(), vec![n.clone()]);
        }
    }
}

/// pairing collects the starts and ends of one kind of range by id.
#[derive(Clone, Default)]
pub(crate) struct Pairing {
    pub(crate) starts: ElementsBy,
    pub(crate) ends: ElementsBy,
}

/// newPairing returns an empty start and end pairing.
pub(crate) fn new_pairing() -> Pairing {
    Pairing::default()
}

impl Pairing {
    /// ids returns the ids seen as a start or an end, sorted.
    pub(crate) fn ids(&self) -> Vec<&str> {
        let ends = self.ends.keys().filter(|id| !self.starts.contains_key(*id));
        let mut ids: Vec<&str> = self.starts.keys().chain(ends).map(String::as_str).collect();
        ids.sort_unstable();
        ids
    }

    /// report adds a fault for each id with more than one start (located at
    /// the starts) or a start or end without its counterpart (at those).
    pub(crate) fn report(&self, faults: &mut Vec<Fault>, start: &str, end: &str) {
        for id in self.ids() {
            let s = self.starts.get(id).map_or(&[][..], Vec::as_slice);
            let e = self.ends.get(id).map_or(&[][..], Vec::as_slice);
            if s.len() > 1 {
                faults.push(at(format!("duplicate {start} id"), s));
            }
            if !s.is_empty() && e.is_empty() {
                faults.push(at(format!("{start} without a {end}"), s));
            }
            if !e.is_empty() && s.is_empty() {
                faults.push(at(format!("{end} without a {start}"), e));
            }
        }
    }
}

impl Pkg {
    /// checkStory checks the pairing of ranges, fields and bookmarks within one
    /// story.
    pub(crate) fn check_story(
        &self,
        part: &str,
        root: &Element,
        comment_ids: &BTreeMap<String, bool>,
    ) {
        let mut faults = Vec::new();
        let mut bookmarks = new_pairing();
        let mut comments = new_pairing();
        let mut move_from = new_pairing();
        let mut move_to = new_pairing();
        // Open fields, by their begin; true once the field reached its
        // separator.
        let mut fields: Vec<(Rc<Element>, bool)> = Vec::new();
        for n in visible(root) {
            if !n.w {
                continue;
            }
            let id = n.attr_or(W_NS, "id");
            match n.local.as_str() {
                "bookmarkStart" => group(&mut bookmarks.starts, id, &n),
                "bookmarkEnd" => group(&mut bookmarks.ends, id, &n),
                "commentRangeStart" => group(&mut comments.starts, id, &n),
                "commentRangeEnd" => group(&mut comments.ends, id, &n),
                "moveFromRangeStart" => group(&mut move_from.starts, id, &n),
                "moveFromRangeEnd" => group(&mut move_from.ends, id, &n),
                "moveToRangeStart" => group(&mut move_to.starts, id, &n),
                "moveToRangeEnd" => group(&mut move_to.ends, id, &n),
                "fldChar" => match n.attr_or(W_NS, "fldCharType") {
                    "begin" => fields.push((n.clone(), false)),
                    "separate" => match fields.last_mut() {
                        None => faults.push(at("fldChar separate outside a field", from_ref(&n))),
                        Some((_, true)) => faults
                            .push(at("field has more than one fldChar separate", from_ref(&n))),
                        Some((_, separated)) => *separated = true,
                    },
                    "end" if fields.pop().is_none() => {
                        faults.push(at("fldChar end without a begin", from_ref(&n)));
                    }
                    _ => {}
                },
                "instrText" | "delInstrText"
                    if fields.last().is_none_or(|(_, separated)| *separated) =>
                {
                    faults.push(at(
                        format!("{} outside a field code", n.local),
                        from_ref(&n),
                    ));
                }
                _ => {}
            }
        }
        if !fields.is_empty() {
            let open: Vec<_> = fields.into_iter().map(|(begin, _)| begin).collect();
            faults.push(at("fldChar begin without an end", &open));
        }
        bookmarks.report(&mut faults, "bookmarkStart", "bookmarkEnd");
        comments.report(&mut faults, "commentRangeStart", "commentRangeEnd");
        move_from.report(&mut faults, "moveFromRangeStart", "moveFromRangeEnd");
        move_to.report(&mut faults, "moveToRangeStart", "moveToRangeEnd");
        for id in comments.ids() {
            if !comment_ids.get(id).copied().unwrap_or(false) {
                let ranges = [comments.starts.get(id), comments.ends.get(id)];
                let els: Vec<_> = ranges.into_iter().flatten().flatten().cloned().collect();
                faults.push(at("comment range names no w:comment", &els));
            }
        }
        self.add_faults(part, &faults);
    }
}

/// inDeletion returns the deletion n is in ("del" or "moveFrom"), looking
/// no further out than a text box.
pub(crate) fn in_deletion(n: &Element) -> &'static str {
    let mut up = n.up();
    while let Some(a) = up {
        if a.w {
            match a.local.as_str() {
                "del" => return "del",
                "moveFrom" => return "moveFrom",
                "txbxContent" => return "",
                _ => {}
            }
        }
        up = a.up();
    }
    ""
}

/// preserved reports whether the nearest xml:space on n or an ancestor is
/// "preserve".
pub(crate) fn preserved(n: &Element) -> bool {
    if let Some(v) = n.attr(XML_NS, "space") {
        return v == "preserve";
    }
    let mut up = n.up();
    while let Some(a) = up {
        if let Some(v) = a.attr(XML_NS, "space") {
            return v == "preserve";
        }
        up = a.up();
    }
    false
}

/// hasParagraph reports whether e or its visible descendants include a paragraph.
pub(crate) fn has_paragraph(e: &Element, self_: bool) -> bool {
    visible(e).any(|d| (self_ || d.index != e.index) && d.is(W_NS, "p"))
}

impl Pkg {
    /// checkStoryContent checks text markup and story shape: deleted text,
    /// significant white space, paragraphs Word requires, drawing ids, bookmark
    /// names, move range names.
    pub(crate) fn check_story_content(&self, part: &str, kind: &str, d: &Document) {
        let Some(root) = d.root() else {
            return;
        };
        let mut faults = Vec::new();
        let (mut doc_pr_ids, mut bookmark_names) = (ElementsBy::new(), ElementsBy::new());
        let (mut move_from_names, mut move_to_names) = (ElementsBy::new(), ElementsBy::new());
        for n in visible(&root) {
            if n.is(WP_NS, "docPr") {
                if let Some(id) = n.attr("", "id") {
                    group(&mut doc_pr_ids, id, &n);
                }
                continue;
            }
            if !n.w {
                continue;
            }
            match n.local.as_str() {
                local @ ("t" | "delText" | "instrText" | "delInstrText") => {
                    let text = n.text();
                    let edge = |c: Option<&u8>| c.is_some_and(|&c| is_space_byte(c));
                    if (edge(text.as_bytes().first()) || edge(text.as_bytes().last()))
                        && !preserved(&n)
                    {
                        // Named per pair: deleting or restoring converts t and
                        // delText (instrText and delInstrText) faithfully.
                        let what = if local.contains("nstr") {
                            "field code"
                        } else {
                            "run text"
                        };
                        let message = format!(
                            "{what} has leading or trailing space without xml:space=\"preserve\""
                        );
                        faults.push(at(message, from_ref(&n)));
                    }
                    let message = match (local, in_deletion(&n)) {
                        ("delText", "") => "w:delText outside a deletion",
                        ("delInstrText", "") => "w:delInstrText outside a deletion",
                        ("t", "del") => "w:t inside a deletion",
                        ("instrText", "del") => "w:instrText inside a deletion",
                        _ => continue,
                    };
                    faults.push(at(message, from_ref(&n)));
                }
                "bookmarkStart" => {
                    if let Some(name) = n.attr(W_NS, "name") {
                        group(&mut bookmark_names, name, &n);
                    }
                }
                "moveFromRangeStart" => group(&mut move_from_names, n.attr_or(W_NS, "name"), &n),
                "moveToRangeStart" => group(&mut move_to_names, n.attr_or(W_NS, "name"), &n),
                "txbxContent" if !has_paragraph(&n, false) => {
                    faults.push(at("w:txbxContent has no paragraph", from_ref(&n)));
                }
                "footnote" | "endnote" | "comment"
                    if n.parent == root.index && !has_paragraph(&n, true) =>
                {
                    faults.push(at(format!("w:{} has no paragraph", n.local), from_ref(&n)));
                }
                _ => {}
            }
        }
        if (kind == "header" || kind == "footer") && !has_paragraph(&root, true) {
            faults.push(at(format!("{kind} has no paragraph"), from_ref(&root)));
        }
        for (message, els) in [
            ("duplicate wp:docPr id", repeated(&doc_pr_ids)),
            ("duplicate bookmark name", repeated(&bookmark_names)),
            (
                "move range name has no counterpart",
                unmatched(&move_from_names, &move_to_names),
            ),
        ] {
            if !els.is_empty() {
                faults.push(at(message, &els));
            }
        }
        self.add_faults(part, &faults);
    }
}

/// repeated returns the elements of every key that more than one element
/// has, in document order.
pub(crate) fn repeated(by: &BTreeMap<String, Vec<Rc<Element>>>) -> Vec<Rc<Element>> {
    let mut out: Vec<_> = by
        .values()
        .filter(|els| els.len() > 1)
        .flatten()
        .cloned()
        .collect();
    out.sort_by_key(|e| e.index);
    out
}

/// unmatched returns the elements whose key the other map lacks, in
/// document order.
pub(crate) fn unmatched(
    a: &BTreeMap<String, Vec<Rc<Element>>>,
    b: &BTreeMap<String, Vec<Rc<Element>>>,
) -> Vec<Rc<Element>> {
    let mut out = Vec::new();
    for (from, other) in [(a, b), (b, a)] {
        out.extend(
            from.iter()
                .filter(|(k, _)| !other.contains_key(*k))
                .flat_map(|(_, els)| els)
                .cloned(),
        );
    }
    out.sort_by_key(|e| e.index);
    out
}

/// wrapped appends to out the children of parent named name, looking through
/// content-control and custom XML wrappers (depth bounded by the tree).
pub(crate) fn wrapped(parent: &Element, name: &str, out: &mut Vec<Rc<Element>>) {
    let mut next = parent.first_el();
    while let Some(c) = next {
        next = c.next_el();
        if c.is(W_NS, name) {
            out.push(c);
        } else if c.is(W_NS, "sdt") || c.is(W_NS, "sdtContent") || c.is(W_NS, "customXml") {
            wrapped(&c, name, out);
        }
    }
}

/// intVal returns the integer w:val of n, or def when n is nil or its value
/// is not an integer.
pub(crate) fn int_val(n: Option<&Element>, def: i64) -> i64 {
    n.and_then(|n| n.attr(W_NS, "val"))
        .and_then(|v| strconv::parse_int(strings::trim_space(v), 10, 64).ok())
        .unwrap_or(def)
}

/// childOf returns the child of n (which may be nil) named name in w:.
pub(crate) fn child_of(n: Option<&Element>, name: &str) -> Option<Rc<Element>> {
    n?.first_child(W_NS, name)
}

/// mergeState is the vertical merge state of a grid column in a row.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub(crate) enum MergeState {
    #[default]
    None = 0,
    Restart = 1,
    Continue = 2,
}

impl Pkg {
    /// checkTables validates table grids, rows and cells in document d.
    pub(crate) fn check_tables(&self, part: &str, d: &Document) {
        let Some(root) = d.root() else {
            return;
        };
        let mut faults = Vec::new();
        for table in visible(&root) {
            if table.is(W_NS, "tbl") {
                check_table(&table, &mut faults);
            }
        }
        self.add_faults(part, &faults);
    }
}

/// check_table validates the grid, rows and cells of one table.
fn check_table(table: &Rc<Element>, faults: &mut Vec<Fault>) {
    let mut columns = 0i64;
    if let Some(grid) = table.first_child(W_NS, "tblGrid") {
        let mut next = grid.first_el();
        while let Some(c) = next {
            columns += i64::from(c.is(W_NS, "gridCol"));
            next = c.next_el();
        }
    }
    let mut rows = Vec::new();
    wrapped(table, "tr", &mut rows);
    if rows.is_empty() {
        faults.push(at("table has no rows", from_ref(table)));
    }
    let mut above = BTreeMap::new();
    for row in &rows {
        let mut here = BTreeMap::new();
        let tr_pr = row.first_child(W_NS, "trPr");
        let mut position = int_val(child_of(tr_pr.as_deref(), "gridBefore").as_deref(), 0);
        let mut cells = Vec::new();
        wrapped(row, "tc", &mut cells);
        if cells.is_empty() {
            faults.push(at("table row has no cells", from_ref(row)));
        }
        for cell in &cells {
            let mut last = None;
            let mut next = cell.first_el();
            while let Some(c) = next {
                next = c.next_el();
                if ["p", "tbl", "sdt", "customXml"]
                    .iter()
                    .any(|name| c.is(W_NS, name))
                {
                    last = Some(c);
                }
            }
            match last {
                None => faults.push(at("table cell has no paragraph", from_ref(cell))),
                Some(last) if last.is(W_NS, "tbl") => {
                    faults.push(at(
                        "table cell does not end with a paragraph",
                        from_ref(cell),
                    ));
                }
                Some(_) => {}
            }
            let tc_pr = cell.first_child(W_NS, "tcPr");
            let span = int_val(child_of(tc_pr.as_deref(), "gridSpan").as_deref(), 1);
            let state = match child_of(tc_pr.as_deref(), "vMerge") {
                None => MergeState::None,
                Some(vm) if vm.attr(W_NS, "val") == Some("restart") => MergeState::Restart,
                Some(_) => MergeState::Continue,
            };
            let merged_above = above.get(&position).is_some_and(|&s| s != MergeState::None);
            if state == MergeState::Continue && !merged_above {
                faults.push(at(
                    "vMerge continue cell has no merged cell above it",
                    from_ref(cell),
                ));
            }
            here.insert(position, state);
            position = position.wrapping_add(span);
        }
        position = position.wrapping_add(int_val(
            child_of(tr_pr.as_deref(), "gridAfter").as_deref(),
            0,
        ));
        if columns != 0 && position != columns {
            let message = "row spans a different number of grid columns than tblGrid declares";
            faults.push(at(message, from_ref(row)));
        }
        above = here;
    }
}

/// isHex8Below reports whether v is eight hex digits whose value is below
/// limit.
pub(crate) fn is_hex8_below(v: &str, limit: u64) -> bool {
    v.len() == 8 && is_hex_string(v) && u64::from_str_radix(v, 16).is_ok_and(|n| n < limit)
}

impl Pkg {
    /// checkIDs validates paragraph and revision ids in document d.
    pub(crate) fn check_ids(&self, part: &str, d: &Document) {
        let Some(root) = d.root() else {
            return;
        };
        let mut faults = Vec::new();
        let (mut para_ids, mut revision_ids) = (ElementsBy::new(), ElementsBy::new());
        for n in visible(&root) {
            for attr in ["paraId", "textId"] {
                let Some(v) = n.attr(W14_NS, attr) else {
                    continue;
                };
                if !is_hex8_below(v, 0x8000_0000) {
                    let message = format!("w14:{attr} is not eight hex digits below 80000000");
                    faults.push(at(message, from_ref(&n)));
                } else if attr == "paraId" {
                    group(&mut para_ids, &strings::to_upper(v), &n);
                }
            }
            if n.w
                && let Some(id) = n.attr(W_NS, "id")
                && REVISION_ELEMENTS.contains(n.local.as_str())
            {
                group(&mut revision_ids, id, &n);
            }
        }
        for (message, ids) in [
            ("duplicate w14:paraId", &para_ids),
            ("duplicate revision w:id", &revision_ids),
        ] {
            let dup = repeated(ids);
            if !dup.is_empty() {
                faults.push(at(message, &dup));
            }
        }
        self.add_faults(part, &faults);
    }

    /// checkParagraphIDsAcrossParts checks that a w14:paraId identifies one
    /// paragraph across the whole document: comment extension parts address
    /// comment paragraphs by it.
    pub(crate) fn check_paragraph_ids_across_parts(&self, stories: &[Story]) {
        let mut owner: BTreeMap<String, &str> = BTreeMap::new();
        let mut parts: Vec<&str> = Vec::new();
        let mut shared: BTreeMap<&str, Vec<Rc<Element>>> = BTreeMap::new();
        for s in stories {
            let Some(root) = self.doc(&s.part).and_then(|d| d.root()) else {
                continue;
            };
            let mut own = ElementsBy::new();
            for n in visible(&root) {
                if let Some(v) = n.attr(W14_NS, "paraId") {
                    group(&mut own, &strings::to_upper(v), &n);
                }
            }
            for (v, els) in own {
                match owner.get(&v) {
                    None => {
                        owner.insert(v, &s.part);
                    }
                    Some(first) if *first != s.part => {
                        if !shared.contains_key(s.part.as_str()) {
                            parts.push(&s.part);
                        }
                        shared.entry(&s.part).or_default().extend(els);
                    }
                    Some(_) => {}
                }
            }
        }
        for part in parts {
            self.add(part, "w14:paraId also used in another part", &shared[part]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// parse returns the root of a w: document element holding inner.
    fn parse(inner: &str) -> Rc<Element> {
        let xml = format!(r#"<w:r xmlns:w="{W_NS}">{inner}</w:r>"#);
        let (d, msg) = parse_part(xml.leak().as_bytes());
        assert_eq!(msg, "");
        d.unwrap().root().unwrap()
    }

    #[test]
    fn hex8() {
        assert!(is_hex8_below("7FFFffff", 0x8000_0000));
        for v in [
            "80000000",
            "+1234567",
            "1234567",
            "123456789",
            "0000000g",
            "ééé0a",
        ] {
            assert!(!is_hex8_below(v, 0x8000_0000), "{v}");
        }
    }

    #[test]
    fn deletions_and_space() {
        let root = parse(
            r#"<w:del xml:space="preserve"><w:t/><w:txbxContent xml:space="default"><w:t/></w:txbxContent></w:del>"#,
        );
        let texts: Vec<_> = root.doc.elements().filter(|e| e.local == "t").collect();
        assert_eq!(
            (in_deletion(&texts[0]), in_deletion(&texts[1])),
            ("del", "")
        );
        assert_eq!((preserved(&texts[0]), preserved(&texts[1])), (true, false));
    }

    /// messages returns the faults of the one table in inner.
    fn messages(inner: &str) -> Vec<String> {
        let mut faults = Vec::new();
        check_table(&parse(inner).first_el().unwrap(), &mut faults);
        faults.into_iter().map(|f| f.message).collect()
    }

    #[test]
    fn tables() {
        let got = messages(
            r#"<w:tbl><w:tblGrid><w:gridCol/><w:gridCol/></w:tblGrid><w:tr><w:sdt><w:sdtContent><w:tc><w:tcPr><w:gridSpan w:val=" 2 "/><w:vMerge w:val="restart"/></w:tcPr><w:p/></w:tc></w:sdtContent></w:sdt></w:tr><w:tr><w:tc><w:tcPr><w:gridSpan w:val="2"/><w:vMerge/></w:tcPr><w:p/></w:tc></w:tr></w:tbl>"#,
        );
        assert!(got.is_empty(), "{got:?}");
        assert_eq!(messages("<w:tbl/>"), ["table has no rows"]);
        assert_eq!(
            messages(
                r#"<w:tbl><w:tblGrid><w:gridCol/></w:tblGrid><w:tr/><w:tr><w:tc><w:tcPr><w:vMerge/></w:tcPr><w:tbl/></w:tc></w:tr></w:tbl>"#
            ),
            [
                "table row has no cells",
                "row spans a different number of grid columns than tblGrid declares",
                "table cell does not end with a paragraph",
                "vMerge continue cell has no merged cell above it",
            ]
        );
    }
}
