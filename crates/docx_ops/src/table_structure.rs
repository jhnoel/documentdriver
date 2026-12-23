use crate::*;
use docx_model as model;
use ooxml_tree::Node;
use std::rc::Rc;

/// structuralLimit is the most rows or grid columns an edit may leave a
/// table with.
pub(crate) const STRUCTURAL_LIMIT: i64 = 1000;

/// wrappedBy are the containers a table must not sit in: a structural edit
/// inside a revision, a content control, custom XML or an mc branch would
/// edit one copy of content that has several.
pub(crate) static WRAPPED_BY: &[&str] = &[
    "ins",
    "del",
    "moveFrom",
    "moveTo",
    "sdt",
    "sdtContent",
    "customXml",
    "AlternateContent",
];

/// heldMarkup are the elements a table must not hold for a structural edit:
/// ranges, fields and controls whose ends a moved or removed cell would
/// separate, and pending property, move and cell revisions whose snapshot
/// no longer matches what the edit leaves.
pub(crate) static HELD_MARKUP: &[&str] = &[
    "moveFrom",
    "moveTo",
    "bookmarkStart",
    "bookmarkEnd",
    "commentRangeStart",
    "commentRangeEnd",
    "commentReference",
    "fldChar",
    "fldSimple",
    "sdt",
    "customXml",
    "tblPrChange",
    "tblGridChange",
    "trPrChange",
    "tcPrChange",
    "pPrChange",
    "rPrChange",
    "cellIns",
    "cellDel",
    "cellMerge",
    "AlternateContent",
];

/// CELL_MARKS are the property change and cell revisions a new cell does
/// not take from the one it is made like.
const CELL_MARKS: &[&str] = &["tcPrChange", "cellIns", "cellDel", "cellMerge"];

impl Env {
    /// guardTable refuses a structural edit of table t, the same way in both
    /// change modes: a table inside a revision or control wrapper, one that
    /// holds range markup, fields, controls or pending property, move or cell
    /// revisions, and one that holds another author's pending insertion or
    /// deletion. The author's own pending insertions and deletions are allowed
    /// (a plan may insert rows and then edit them). docxdriver refuses every
    /// pending insertion or deletion in direct mode and only other authors' in
    /// track mode.
    pub(crate) fn guard_table(&self, t: Node, at: &str) -> gostd::Result<()> {
        let mut a = t.parent();
        while let Some(n) = a {
            if WRAPPED_BY.iter().any(|l| model::is_local(n, l)) {
                return Err(reject(
                    "operation_failed",
                    "at",
                    format!(
                        "{at} is inside a w:{}: structural table edits inside revision or content-control wrappers are not supported",
                        n.local()
                    ),
                ));
            }
            a = n.parent();
        }
        let (mut held, mut foreign) = (None, None);
        t.walk(&mut |n| {
            if held.is_some() || n == t || !model::is_element(n) {
                return held.is_none();
            }
            if HELD_MARKUP.iter().any(|l| model::is_local(n, l)) {
                held = Some(n);
                return false;
            }
            if foreign.is_none()
                && (model::is_w(n, "ins") || model::is_w(n, "del"))
                && model::attr_or(n, "author") != self.author
            {
                foreign = Some(n);
            }
            true
        });
        if let Some(held) = held {
            return Err(reject(
                "operation_failed",
                "at",
                format!(
                    "{at} holds a {}: structural table edits need settled revisions and no bookmarks, comments, fields or content controls in the table",
                    held.name()
                ),
            ));
        }
        if let Some(foreign) = foreign {
            return Err(reject_pending(
                "at",
                format!(
                    "{at} holds another author's pending {}: accept or reject it before a structural edit",
                    foreign.name()
                ),
            ));
        }
        Ok(())
    }
}

/// regularTable lays t on its grid and requires a plain rectangle (no
/// merged cells, no skipped grid columns, the same cells in every row).
pub(crate) fn regular_table(t: Node, at: &str) -> gostd::Result<(TableGrid, i64)> {
    let g = read_grid(t);
    let Some(width) = g.regular() else {
        return Err(reject(
            "operation_failed",
            "at",
            format!(
                "{at} is not a plain grid: this edit needs a rectangular table without merged cells or omitted cells (split merged cells first)"
            ),
        ));
    };
    Ok((g, width))
}

/// prefixOf is the prefix element n is written with, with its colon ("w:"),
/// or "".
pub(crate) fn prefix_of(n: Node) -> &'static str {
    let name = n.name();
    name.find(':').map_or("", |i| &name[..=i])
}

/// fragment parses markup to place under or beside element at (prefixes
/// resolve as at has them).
pub(crate) fn fragment(env: &Env, at: Node, markup: &str) -> gostd::Result<Node> {
    let nodes = env
        .work()
        .core()
        .parse(at, markup.as_bytes(), &Default::default())
        .map_err(|err| gostd::errorf!(wrap err; "docx: new table markup does not parse: {err}"))?;
    if nodes.len() != 1 {
        return Err(gostd::errorf!(
            "docx: new table markup parsed as {} elements",
            nodes.len()
        ));
    }
    Ok(nodes[0])
}

/// stripped returns the children of property container c to copy into a
/// new row or cell: all but the revision marks and property changes
/// (leave), and their bytes.
pub(crate) fn stripped(c: impl Into<Option<Node>>, leave: &[&str]) -> (Vec<Node>, Vec<u8>) {
    let mut kept = Vec::new();
    let mut b = Vec::new();
    for k in c.into().iter().flat_map(|c| c.elements_seq()) {
        if leave.iter().any(|l| model::is_w(k, l)) {
            continue;
        }
        kept.push(k);
        b.extend(k.bytes());
    }
    (kept, b)
}

/// container writes property container c (whose kept children are given)
/// with its own name and namespace declarations, or nothing when it keeps
/// none.
pub(crate) fn container_markup(c: impl Into<Option<Node>>, kept: &[Node], inner: &[u8]) -> String {
    match c.into() {
        Some(c) if !kept.is_empty() => {
            let declared: String = c
                .attrs_seq()
                .filter(|(name, _)| *name == "xmlns" || name.starts_with("xmlns:"))
                .map(|(name, value)| {
                    format!(r#" {name}="{}""#, ooxml_xmlscan::escape_attr(&value, b'"'))
                })
                .collect();
            format!(
                "<{0}{declared}>{1}</{0}>",
                c.name(),
                String::from_utf8_lossy(inner)
            )
        }
        _ => String::new(),
    }
}

/// recordCopied marks the kept children of a copied property container as
/// copies of their originals, so that a fault one already had stays the
/// input's (the integrity gate).
pub(crate) fn record_copied(env: &Env, copied: impl Into<Option<Node>>, kept: &[Node]) {
    if let Some(copied) = copied.into().filter(|_| !kept.is_empty()) {
        env.work().core().record_copies(copied, kept);
    }
}

/// blankCell builds a new empty cell like cell src (docxdriver's
/// blank_like): src's properties, without their pending change and cell
/// revisions, and one empty paragraph. It is detached.
pub(crate) fn blank_cell(env: &Env, src: Node) -> gostd::Result<Node> {
    let p = prefix_of(src);
    let tc_pr = model::child_w(src, "tcPr");
    let (kept, inner) = stripped(tc_pr, CELL_MARKS);
    let c = fragment(
        env,
        src,
        &format!(
            "<{p}tc>{}<{p}p/></{p}tc>",
            container_markup(tc_pr, &kept, &inner)
        ),
    )?;
    record_copied(env, model::child_w(c, "tcPr"), &kept);
    Ok(c)
}

/// ROW_CELL_MARKS are what a cell of a new row does not take from the one it
/// is made like: CELL_MARKS, and a vertical merge, which stays in its rows.
const ROW_CELL_MARKS: &[&str] = &["tcPrChange", "cellIns", "cellDel", "cellMerge", "vMerge"];

/// blankRow builds a new row like row src: its properties, without its
/// revision marks and pending change, and a blank cell like each of its
/// cells, as many columns wide. It is detached; cells are its new cells.
pub(crate) fn blank_row(env: &Env, src: Node) -> gostd::Result<(Node, Vec<Node>)> {
    let p = prefix_of(src);
    let tr_pr = model::child_w(src, "trPr");
    let (kept_row, inner_row) = stripped(tr_pr, &["ins", "del", "trPrChange"]);
    let mut b = format!("<{p}tr>{}", container_markup(tr_pr, &kept_row, &inner_row));
    let mut cell_kept = Vec::new();
    for tc in row_cells(src) {
        let tc_pr = model::child_w(tc, "tcPr");
        let (kept, inner) = stripped(tc_pr, ROW_CELL_MARKS);
        b.push_str(&format!(
            "<{p}tc>{}<{p}p/></{p}tc>",
            container_markup(tc_pr, &kept, &inner)
        ));
        cell_kept.push(kept);
    }
    b.push_str(&format!("</{p}tr>"));
    let row = fragment(env, src, &b)?;
    record_copied(env, model::child_w(row, "trPr"), &kept_row);
    let cells = row_cells(row);
    for (c, kept) in cells.iter().zip(&cell_kept) {
        record_copied(env, model::child_w(*c, "tcPr"), kept);
    }
    Ok((row, cells))
}

/// emptyParagraph builds a new empty paragraph for cell tc.
pub(crate) fn empty_paragraph(env: &Env, tc: Node) -> gostd::Result<Node> {
    fragment(env, tc, &format!("<{}p/>", prefix_of(tc)))
}

/// setMerge gives cell tc the merge properties of one cell of a merged
/// block (table_structure.rs merge_props): w:gridSpan for a block wider
/// than one column, w:vMerge (restart for the top row, continue below) for
/// one taller than one row, neither for a single cell; and a preferred
/// width that no longer holds becomes auto, its w:w a zero length in the
/// form of the part's conformance class (model.NewTwips: "0pt" Strict).
pub(crate) fn set_merge(
    h: &Rc<ooxml_edit::Handle>,
    tc: Node,
    span: i64,
    vertical: Option<&bool>,
) -> gostd::Result<()> {
    let tc_pr = h.ensure_in(tc, &docx_edit::w("tcPr"))?;
    for l in ["gridSpan", "vMerge", "hMerge"] {
        for c in children_w(tc_pr, l) {
            h.remove_node(c)?;
        }
    }
    let w = PropWriter {
        h: h.clone(),
        bag: Some(tc_pr),
    };
    if span > 1 {
        w.val("gridSpan", &span.to_string())?;
    }
    if let Some(restart) = vertical {
        w.val("vMerge", if *restart { "restart" } else { "continue" })?;
    }
    if let Some(tc_w) = model::child_w(tc_pr, "tcW") {
        w.set(tc_w, "w", &model::new_twips(tc_w, 0))?;
        w.set(tc_w, "type", "auto")?;
    }
    if !tc_pr.has_elements() && !tc_pr.has_attrs() {
        return h.remove_node(tc_pr);
    }
    Ok(())
}

impl Env {
    /// tableRegion opens a region over table t: its rows, cells and
    /// properties may change, and t itself may go.
    /// A table in a story that is not itself a unit (a text box inside a
    /// paragraph) is part of that paragraph's own content, so the region is
    /// the nearest enclosing unit.
    pub(crate) fn table_region(
        &self,
        t: Node,
        label: &str,
    ) -> gostd::Result<(Rc<ooxml_edit::Handle>, String)> {
        let (main, _) = self.main()?;
        let mut u = t;
        if t.parent().is_some_and(|c| !docx_edit::is_unit(c)) {
            let mut a = t.parent();
            while let Some(n) = a {
                if docx_edit::is_unit(n) {
                    u = n;
                    break;
                }
                a = n.parent();
            }
        }
        match self.work().core().range(&main, label, u, u) {
            Ok(h) => Ok((h, main)),
            Err(_) => Err(reject(
                "unreadable_target",
                "at",
                format!("{label} cannot be edited as a block where it sits"),
            )),
        }
    }

    /// refreshTables recomputes every table address after a structural edit
    /// (the registry's positions, which the plan's aliases report).
    pub(crate) fn refresh_tables(&self) -> gostd::Result<()> {
        self.work().registry().refresh()
    }

    /// bindInserted binds the alias name of a row or column insertion: "$name"
    /// is claimed, and "$name/<suffix>" names each inserted row or cell.
    pub(crate) fn bind_inserted(
        &self,
        name: Option<&String>,
        nodes: &std::collections::BTreeMap<String, Node>,
    ) -> gostd::Result<()> {
        let Some(name) = name else { return Ok(()) };
        let reg = self.work().registry();
        if let Err(err) = reg.define_alias(name, &format!("${name}")) {
            return Err(reject("invalid_operation", "as", err.to_string()));
        }
        reg.bind_table_suffixes(name, nodes);
        Ok(())
    }

    /// deleteRowTracked records the deletion of row tr: the live content of
    /// each of its paragraphs goes into w:del and the row is marked deleted
    /// (w:trPr/w:del). A row the author inserted and has not settled is
    /// removed instead (Word's rule; the Reviser's MarkRow). A row already
    /// marked deleted keeps its mark, as DeleteParagraphs keeps a
    /// paragraph's.
    pub(crate) fn delete_row_tracked(
        &self,
        h: &Rc<ooxml_edit::Handle>,
        tr: Node,
    ) -> gostd::Result<()> {
        if model::row_revision(tr)
            .is_some_and(|m| model::is_w(m, "ins") && model::attr_or(m, "author") == self.author)
        {
            self.reviser().mark_row(h, tr, "del")?;
            return Ok(());
        }
        for p in model::descendants(tr, &mut |n| model::is_w(n, "p")) {
            if !model::within(p, tr) {
                // Its text box went with an insertion of the author's own.
                continue;
            }
            if let Err(err) = self.reviser().delete_content(h, p) {
                return Err(refuse_at(
                    "operation_failed",
                    "at",
                    "a paragraph of the row cannot be deleted as a tracked change",
                    deletion_fault(&err),
                ));
            }
        }
        if model::child_w(tr, "trPr").is_some_and(|pr| model::child_w(pr, "del").is_some()) {
            return Ok(());
        }
        self.reviser().mark_row(h, tr, "del")?;
        Ok(())
    }
}

/// appendParagraph ends cell tc with a new empty paragraph.
pub(crate) fn append_paragraph(env: &Env, h: &ooxml_edit::Handle, tc: Node) -> gostd::Result<()> {
    h.place_at(tc, empty_paragraph(env, tc)?, None)
}
