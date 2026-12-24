use crate::*;
use ooxml_tree::Kind;
use ooxml_tree::Node;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::rc::Rc;

/// JoinFn is called before a join moves the content of the third argument,
/// the absorbed paragraph, into the second, the survivor. The last says that
/// the join rejects an inserted mark (docx_edit::identity_moves' restored).
pub type JoinFn =
    Rc<dyn Fn(&ooxml_edit::Handle, Node, Node, bool) -> std::result::Result<(), gostd::Error>>;

/// Options say what Settle settles and how.
#[derive(Clone, Default)]
pub struct Options {
    /// Accept accepts the selected revisions; otherwise they are rejected.
    pub accept: bool,
    /// Select picks the revision elements to settle; nil selects all. It
    /// is asked about content wrappers (w:ins, w:del, w:moveTo,
    /// w:moveFrom), paragraph-mark and row markers, cell markers
    /// (w:cellIns, w:cellDel) and property-change records.
    pub select: Option<Rc<dyn Fn(Node) -> bool>>,
    /// Join, when set, is called before a paragraph mark's join moves
    /// absorbed's content into survivor: the workspace records the join
    /// and moves the identity (docx edit's JoinParagraphs).
    pub join: Option<JoinFn>,
    /// Moved, when set, is called when a join moves a paragraph's identity
    /// to the next paragraph (docxedit.IdentityMoves): for a private copy,
    /// whose views key paragraphs by identity.
    pub moved: Option<Rc<dyn Fn(Node, Node)>>,
    /// DropEmptiedLinks removes a w:hyperlink that settling a content
    /// wrapper inside it leaves without content (its range markers stay,
    /// in its place), and the w:rPr of a paragraph mark that settling the
    /// mark's revision or its w:rPrChange leaves empty, with its w:pPr
    /// when that is left empty too: revision.accept and revision.reject,
    /// and the views that show what they leave (docxdriver leaves the
    /// empty link and the empty mark properties). A tracked
    /// paragraph.insert creates them to hold its mark's w:ins, a tracked
    /// paragraph.delete its mark's w:del and w:rPrChange, and direct mode
    /// drops them (R9); rejecting restores the input's bytes (R2).
    pub drop_emptied_links: bool,
    /// DropEmptiedRecordProps removes, without DropEmptiedLinks, only the
    /// w:rPr of a paragraph mark that settling its w:rPrChange leaves
    /// empty, with its w:pPr when that is left empty too: the Reviser's
    /// direct mode, where an operation that swaps a mark's formatting
    /// (paragraph.delete's adopted mark, ruling B37) can empty properties
    /// the input held, which direct mode never writes (R9).
    pub drop_emptied_record_props: bool,
    /// among, when set, are nodes that include every revision select picks:
    /// settling then visits only the children of the scope that hold one,
    /// so an operation costs what it changed and not the document.
    pub among: Option<Rc<[Node]>>,
}

/// Scope is what Settle settles in a part: its w:body, or its root element
/// (a header, footer or note part).
pub fn scope(x: &docx_model::XML) -> Option<Node> {
    x.body().or_else(|| x.root())
}

gostd::sentinel! {
    /// ErrSettle wraps a tree operation that failed while settling.
    pub fn err_settle = "settle"
}

/// wrap wraps r's error with the settle error.
pub(crate) fn wrap<T>(
    r: std::result::Result<T, gostd::Error>,
) -> std::result::Result<T, gostd::Error> {
    r.map_err(|err| {
        let e = err_settle();
        gostd::errorf!(wrap e, err; "{e}: {err}")
    })
}

/// settler is one Settle run over one part.
#[derive(Clone)]
pub(crate) struct Settler {
    pub(crate) h: Rc<ooxml_edit::Handle>,
    pub(crate) scope: Node,
    /// unedited are the branches of mc:AlternateContent settled in scope
    /// that no operation changes (docx_model::unedited_branches), found when
    /// first asked for: before the first change.
    unedited: OnceCell<HashSet<Node>>,
    pub(crate) accept: bool,
    pub(crate) sel: Option<Rc<dyn Fn(Node) -> bool>>,
    /// among is Options.among.
    pub(crate) among: Option<Rc<[Node]>>,
    pub(crate) moved: Option<Rc<dyn Fn(Node, Node)>>,
    pub(crate) join: Option<JoinFn>,
    pub(crate) count: i64,
    /// moves are the ids of settled move revisions, whose range markers
    /// go with them.
    pub(crate) moves: BTreeSet<String>,
    /// short are rows that lost a cell, padded at the end.
    pub(crate) short: Vec<Node>,
    /// dropLinks is Options.DropEmptiedLinks; links are the hyperlinks
    /// that held a settled content wrapper.
    pub(crate) drop_links: bool,
    pub(crate) links: Vec<Node>,
    /// markProps are the paragraph mark w:rPr elements that held a
    /// settled mark revision (kept when dropLinks) or w:rPrChange (kept
    /// when dropRecordProps).
    pub(crate) mark_props: Vec<Node>,
    /// paraProps are the paragraph w:pPr elements that held a settled
    /// w:pPrChange (kept when dropRecordProps).
    pub(crate) para_props: Vec<Node>,
    /// dropRecordProps is Options.DropEmptiedLinks or
    /// Options.DropEmptiedRecordProps.
    pub(crate) drop_record_props: bool,
    /// maths are the equations (m:oMath) that held a settled revision
    /// whose content went.
    pub(crate) maths: Vec<Node>,
}

impl Settler {
    /// new returns a settler of o's revisions under scope through h.
    pub(crate) fn new(h: &Rc<ooxml_edit::Handle>, scope: Node, o: &Options) -> Settler {
        Settler {
            h: h.clone(),
            scope,
            unedited: OnceCell::new(),
            accept: o.accept,
            sel: o.select.clone(),
            among: o.among.clone(),
            moved: o.moved.clone(),
            join: o.join.clone(),
            count: 0,
            moves: BTreeSet::new(),
            short: Vec::new(),
            drop_links: o.drop_emptied_links,
            links: Vec::new(),
            mark_props: Vec::new(),
            para_props: Vec::new(),
            drop_record_props: o.drop_emptied_links || o.drop_emptied_record_props,
            maths: Vec::new(),
        }
    }

    /// picked reports whether this settler selects node n.
    pub(crate) fn picked(&self, n: Node) -> bool {
        self.sel.as_ref().is_none_or(|sel| sel(n)) && !self.left(n)
    }

    /// left reports whether n lies in a branch no operation changes.
    fn left(&self, n: Node) -> bool {
        let branches = self
            .unedited
            .get_or_init(|| docx_model::unedited_branches(&self.regions(self.scope)));
        !branches.is_empty()
            && std::iter::successors(Some(n), |a| a.parent())
                .take_while(|&a| a != self.scope)
                .any(|a| branches.contains(&a))
    }

    /// regions are the subtrees of scope a pass visits, in document order:
    /// scope itself, or its children that hold a node of among. A join
    /// moves content between them, so each pass asks again.
    pub(crate) fn regions(&self, scope: Node) -> Vec<Node> {
        let Some(among) = &self.among else {
            return vec![scope];
        };
        let child_of_scope = |&n: &Node| {
            std::iter::successors(Some(n), |n| n.parent()).find(|n| n.parent() == Some(scope))
        };
        let held: HashSet<Node> = among.iter().filter_map(child_of_scope).collect();
        match held.len() {
            0 | 1 => held.into_iter().collect(),
            _ => scope.children_seq().filter(|c| held.contains(c)).collect(),
        }
    }

    /// paragraphs are the story paragraphs of the regions of scope.
    fn paragraphs(&self, scope: Node) -> Vec<Node> {
        let mut out = Vec::new();
        for region in self.regions(scope) {
            if region != scope && docx_model::is_w(region, "p") {
                out.push(region);
                continue;
            }
            let container = if region != scope && docx_model::is_local(region, "AlternateContent") {
                docx_model::alternate_content_branch(region)
            } else {
                Some(region)
            };
            out.extend(
                container
                    .into_iter()
                    .flat_map(docx_model::paragraphs_in)
                    .map(|p| p.node),
            );
        }
        out
    }

    /// remove removes element n; whitespace text is left where it is.
    pub(crate) fn remove(&self, n: Node) -> std::result::Result<(), gostd::Error> {
        if n.parent().is_none() || n.kind() != Kind::ElementNode {
            return Ok(());
        }
        wrap(self.h.remove_node(n))
    }
}

/// Settle accepts or rejects the selected revisions under scope (a part's
/// w:body, or its root element for a header, footer or note part), the one
/// engine behind the projection's final and original views, revision_settle
/// and the direct mode of tracked operations (docxdriver 0.5.2's
/// accept_reject_all, accept_reject_one and accept_new_revisions, which
/// differ from each other; see docs/design.md). It returns how many
/// revisions it settled, as docxdriver counts them.
///
/// The order is docxdriver's: table rows (a row that goes takes its
/// revisions with it), content wrappers first first (then the equations
/// they left empty and, when asked, the hyperlinks they left empty), paragraph marks last
/// first (a join consumes the next paragraph), cells, property records, the
/// marks of inserted numbering;
/// then rows that lost a cell are padded with w:gridAfter and the range
/// markers of settled moves go. Every change goes through h, a region (a
/// story, a range, or a private copy) whose write set covers the scope.
pub fn settle(
    h: &Rc<ooxml_edit::Handle>,
    scope: impl Into<Option<Node>>,
    o: &Options,
) -> std::result::Result<i64, gostd::Error> {
    let Some(scope) = scope.into() else {
        return Ok(0);
    };
    let mut s = Settler::new(h, scope, o);
    s.rows(scope)?;
    s.content(scope)?;
    s.emptied_math()?;
    s.emptied_links()?;
    s.marks(scope)?;
    s.cells(scope)?;
    s.properties(scope)?;
    s.merges(scope)?;
    s.numbering(scope)?;
    s.emptied_mark_props()?;
    s.pad()?;
    s.move_markers(scope)?;
    Ok(s.count)
}

impl Settler {
    /// noteMove records a settled move revision's id.
    pub(crate) fn note_move(&mut self, rev: Node) {
        if (docx_model::is_local(rev, "moveFrom") || docx_model::is_local(rev, "moveTo"))
            && let Some(id) = docx_model::attr(rev, "id")
        {
            self.moves.insert(id.into());
        }
    }
}

/// ancestor returns the nearest ancestor of n (excluding n) that is IsW
/// local, or nil.
pub(crate) fn ancestor(n: Node, local: &str) -> Option<Node> {
    ancestor_where(n, &mut |p| docx_model::is_w(p, local))
}

/// firstDescendant returns scope's first descendant satisfying keep, or nil.
pub(crate) fn first_descendant(scope: Node, keep: &mut dyn FnMut(Node) -> bool) -> Option<Node> {
    let mut found = None;
    scope.walk(&mut |n| {
        if found.is_some() {
            return false;
        }
        if n != scope && keep(n) {
            found = Some(n);
            return false;
        }
        true
    });
    found
}

impl Settler {
    /// each calls settle for the nodes of region (one of regions(scope); scope
    /// itself excluded) that keep picks, in document order: for those still
    /// under scope when their turn comes, as settling one can take others with
    /// it. Settling never adds one, so one walk finds them all.
    pub(crate) fn each(
        &mut self,
        region: Node,
        scope: Node,
        keep: &dyn Fn(&Self, Node) -> bool,
        settle: &mut dyn FnMut(&mut Self, Node) -> std::result::Result<(), gostd::Error>,
    ) -> std::result::Result<(), gostd::Error> {
        let mut found = Vec::new();
        region.walk(&mut |n| {
            if n != scope && keep(self, n) {
                found.push(n);
            }
            true
        });
        for n in found {
            if docx_model::within(n, scope) {
                settle(self, n)?;
            }
        }
        Ok(())
    }

    /// rows settles table row insertions and deletions: the row goes on a
    /// rejected insertion or an accepted deletion (and its table with its last
    /// row), otherwise only the marker does; a row can hold both markers.
    pub(crate) fn rows(&mut self, scope: Node) -> std::result::Result<(), gostd::Error> {
        let marked = |s: &Self, n: Node| {
            docx_model::is_w(n, "tr") && docx_model::row_revisions(n).any(|m| s.picked(m))
        };
        for region in self.regions(scope) {
            self.each(region, scope, &marked, &mut |s, row| {
                let markers: Vec<Node> = docx_model::row_revisions(row).collect();
                for m in markers {
                    if row.parent().is_some() && s.picked(m) {
                        s.count += 1;
                        s.resolve_row(row, m)?;
                    }
                }
                Ok(())
            })?;
        }
        Ok(())
    }

    /// resolveRow settles marker, a revision of row, removing the row or the marker.
    pub(crate) fn resolve_row(
        &self,
        row: Node,
        marker: Node,
    ) -> std::result::Result<(), gostd::Error> {
        if docx_model::is_w(marker, "del") == self.accept {
            let table = ancestor(row, "tbl");
            self.remove(row)?;
            return match table.filter(|&t| !has_row(t)) {
                Some(table) => self.remove(table),
                None => Ok(()),
            };
        }
        let trpr = marker.parent();
        self.remove(marker)?;
        match trpr.filter(|t| !t.has_elements() && !t.has_attrs()) {
            Some(trpr) => self.remove(trpr),
            None => Ok(()),
        }
    }

    /// content settles the content wrappers (not the paragraph-mark markers) of
    /// the story paragraphs, first first: an accepted insertion or rejected
    /// deletion is unwrapped, the others go with their content.
    pub(crate) fn content(&mut self, scope: Node) -> std::result::Result<(), gostd::Error> {
        for p in self.paragraphs(scope) {
            let wrapper = |s: &Self, n: Node| {
                (docx_model::is_rev_ins(n) || docx_model::is_rev_del(n))
                    && !docx_model::inside_p_pr(n, p)
                    && s.picked(n)
            };
            self.each(p, p, &wrapper, &mut |s, w| {
                s.count += 1;
                s.note_move(w);
                s.resolve_content(w)
            })?;
        }
        Ok(())
    }

    /// resolveContent settles one content wrapper under accept or reject.
    pub(crate) fn resolve_content(&mut self, w: Node) -> std::result::Result<(), gostd::Error> {
        self.note_emptied(w);
        if docx_model::is_rev_ins(w) != self.accept {
            self.note_math(w);
            return match math_control(w) {
                Some(st) => self.remove_control(st),
                None => self.remove_content(w),
            };
        }
        if !self.accept {
            // A rejected deletion: its deleted text and field code are live
            // again.
            for c in w.children() {
                self.undelete_leaves(c)?;
            }
        }
        wrap(self.h.unwrap(w))
    }

    /// marks settles the selected paragraph-mark revisions, a text box's
    /// included, the last
    /// paragraph's first: a joined mark moves the paragraph's content to the
    /// front of the next paragraph, whose mark and identity win; a rejected
    /// inserted paragraph with nothing to join goes.
    pub(crate) fn marks(&mut self, scope: Node) -> std::result::Result<(), gostd::Error> {
        let mut paras = self.paragraphs(scope);
        for region in self.regions(scope) {
            paras.extend(box_paragraphs(region));
        }
        for p in paras.into_iter().rev() {
            while p.parent().is_some() {
                let mark = docx_model::paragraph_mark_del(p)
                    .filter(|&m| self.picked(m))
                    .or_else(|| docx_model::paragraph_mark_ins(p).filter(|&m| self.picked(m)));
                let Some(m) = mark else {
                    break;
                };
                self.count += 1;
                self.note_move(m);
                self.resolve_mark(p, m)?;
            }
        }
        Ok(())
    }
}

/// box_paragraphs returns the paragraphs of every text box under n, stored
/// copies included.
pub(crate) fn box_paragraphs(n: Node) -> Vec<Node> {
    docx_model::descendants(n, &mut |c| docx_model::is_w(c, "txbxContent"))
        .into_iter()
        .flat_map(docx_model::paragraphs_in)
        .map(|p| p.node)
        .collect()
}

/// every_paragraph returns the story paragraphs under scope, then those of
/// every text box there, stored copies included.
pub(crate) fn every_paragraph(scope: Node) -> Vec<Node> {
    let mut out: Vec<Node> = docx_model::paragraphs_in(scope)
        .iter()
        .map(|p| p.node)
        .collect();
    out.extend(box_paragraphs(scope));
    out
}

/// onlyProperties reports whether paragraph p holds only paragraph properties.
pub(crate) fn only_properties(p: Node) -> bool {
    p.elements_seq().all(|c| docx_model::is_w(c, "pPr"))
}

impl Settler {
    /// resolveMark settles one paragraph mark revision, joining paragraphs when needed.
    pub(crate) fn resolve_mark(
        &mut self,
        p: Node,
        m: Node,
    ) -> std::result::Result<(), gostd::Error> {
        let ins = docx_model::is_local(m, "ins") || docx_model::is_local(m, "moveTo");
        let join = self.accept != ins;
        let vanishes =
            !self.accept && docx_model::rejected_insertion_vanishes(p) && only_properties(p);
        if self.drop_links {
            self.mark_props.extend(m.parent());
        }
        self.remove(m)?;
        if vanishes {
            return self.remove(p);
        }
        if !join {
            return Ok(());
        }
        let Some(next) = docx_model::paragraph_join_target(p) else {
            return Ok(());
        };
        let restored = ins && !self.accept;
        if let Some(join) = &self.join {
            wrap(join(&self.h, next, p, restored))?;
        }
        if let Some(moved) = &self.moved
            && docx_edit::identity_moves(p, next, restored)
        {
            moved(p, next);
        }
        let anchor = next.elements_seq().find(|&c| !docx_model::is_w(c, "pPr"));
        let content = p.elements_seq().filter(|&c| !docx_model::is_w(c, "pPr"));
        let mut content: Vec<Node> = content.collect();
        if !content.is_empty() {
            // The range markers between the two go where the texts meet, or a
            // range that ends or starts there would cover other text.
            let after = std::iter::successors(p.next_sibling(), |&n| n.next_sibling());
            let between = after.take_while(|&n| n != next);
            content.extend(between.filter(|&n| docx_model::is_element(n)));
        }
        for c in content {
            wrap(match anchor {
                Some(anchor) => self.h.put_before(c, anchor),
                None => self.h.append(next, c),
            })?;
        }
        self.remove(p)
    }

    /// emptiedMarkProps removes each paragraph mark w:rPr that held a settled
    /// mark revision or w:rPrChange and is still in its document with no
    /// attributes and no child elements, then its w:pPr when that is left the
    /// same way, and each paragraph w:pPr that held a settled w:pPrChange
    /// and is left empty (Options.DropEmptiedLinks, DropEmptiedRecordProps). They
    /// held the revision before settling, so an empty w:rPr or w:pPr the
    /// input had is never one of them (R4).
    pub(crate) fn emptied_mark_props(&self) -> std::result::Result<(), gostd::Error> {
        let emptied = |n: Node| attached(n) && !n.has_attrs() && !n.has_elements();
        for &rpr in &self.mark_props {
            if !emptied(rpr) {
                continue;
            }
            let ppr = rpr.parent();
            self.remove(rpr)?;
            if let Some(ppr) = ppr.filter(|&p| docx_model::is_w(p, "pPr") && emptied(p)) {
                self.remove(ppr)?;
            }
        }
        for &ppr in &self.para_props {
            if emptied(ppr) {
                self.remove(ppr)?;
            }
        }
        Ok(())
    }

    /// cells settles the selected tracked cell insertions and deletions: the
    /// marker sits in the cell's w:tcPr, and the cell goes on a rejected
    /// insertion or an accepted deletion.
    pub(crate) fn cells(&mut self, scope: Node) -> std::result::Result<(), gostd::Error> {
        let marker =
            |s: &Self, n: Node| is_cell_mark(n) && !docx_model::is_w(n, "cellMerge") && s.picked(n);
        for region in self.regions(scope) {
            self.each(region, scope, &marker, &mut |s, m| {
                s.count += 1;
                match m.parent().and_then(|tcpr| tcpr.parent()) {
                    Some(cell) if s.accept == docx_model::is_w(m, "cellDel") => s.remove_cell(cell),
                    _ => s.remove(m),
                }
            })?;
        }
        Ok(())
    }

    /// merges settles the selected tracked vertical merges and splits: a
    /// w:cellMerge in a cell's w:tcPr gives the cell's state after the change
    /// (w:vMerge) and before it (w:vMergeOrig), none when the attribute is
    /// absent; accept writes the first as the cell's own w:vMerge, reject the
    /// second. A record that gives neither only goes. It runs after the
    /// property records, whose snapshots replace the cell's properties.
    fn merges(&mut self, scope: Node) -> std::result::Result<(), gostd::Error> {
        let marker =
            |s: &Self, n: Node| docx_model::is_w(n, "cellMerge") && is_cell_mark(n) && s.picked(n);
        for region in self.regions(scope) {
            self.each(region, scope, &marker, &mut |s, m| {
                s.count += 1;
                s.resolve_merge(m)
            })?;
        }
        Ok(())
    }

    /// resolveMerge settles one w:cellMerge, dropping cell properties it
    /// leaves empty.
    pub(crate) fn resolve_merge(&self, m: Node) -> std::result::Result<(), gostd::Error> {
        let Some(tcpr) = m.parent() else {
            return Ok(());
        };
        let mut state = docx_model::attr_or(m, "vMerge").into_owned();
        let mut other = docx_model::attr_or(m, "vMergeOrig").into_owned();
        if !self.accept {
            std::mem::swap(&mut state, &mut other);
        }
        self.remove(m)?;
        let value = match &*state {
            "rest" => Some("restart"),
            "cont" => Some("continue"),
            _ => None,
        };
        if let Some(value) = value {
            let own = wrap(self.h.ensure_in(tcpr, &docx_edit::w("vMerge")))?;
            return wrap(self.h.set_node_attr(own, &w_name(own, "val"), value));
        }
        if state.is_empty()
            && !other.is_empty()
            && let Some(own) = docx_model::child_w(tcpr, "vMerge")
        {
            self.remove(own)?;
        }
        if tcpr.elements().is_empty() && tcpr.attrs().is_empty() {
            self.remove(tcpr)?;
        }
        Ok(())
    }
}

/// rowCells returns row's cells, through content controls, but not those
/// of tables nested in them.
pub(crate) fn row_cells(row: Node) -> Vec<Node> {
    docx_model::descendants(row, &mut |n| {
        docx_model::is_w(n, "tc") && ancestor(n, "tr") == Some(row)
    })
}

impl Settler {
    /// removeCell removes a cell (and a content control holding only it); a row
    /// left without cells goes, and a table left without rows becomes an empty
    /// paragraph. A row that remains is padded at the end.
    pub(crate) fn remove_cell(&mut self, cell: Node) -> std::result::Result<(), gostd::Error> {
        let row = ancestor(cell, "tr");
        let mut target = cell;
        while let Some(p) = target
            .parent()
            .filter(|&p| docx_model::is_w(p, "sdtContent") && p.elements().len() == 1)
        {
            let Some(sdt) = p.parent() else {
                target = p;
                break;
            };
            target = sdt;
        }
        self.remove(target)?;
        let Some(row) = row else {
            return Ok(());
        };
        if !row_cells(row).is_empty() {
            self.short.push(row);
            return Ok(());
        }
        let table = ancestor(row, "tbl");
        self.remove(row)?;
        let Some(table) = table.filter(|t| t.parent().is_some()) else {
            return Ok(());
        };
        if has_row(table) {
            return Ok(());
        }
        // The table becomes an empty paragraph in its place.
        wrap(self.h.replace_with_new(table, &docx_edit::w("p")))?;
        Ok(())
    }

    /// pad raises the w:gridAfter of each row that lost a cell so that its
    /// cells and padding cover the table grid, the way Word writes a short row
    /// (revisions.rs pad_short_row).
    pub(crate) fn pad(&self) -> std::result::Result<(), gostd::Error> {
        self.short.iter().try_for_each(|&row| self.pad_row(row))
    }
}

/// hasRow reports whether table has a row of its own, directly or in a
/// content control; the rows of tables nested in it do not count.
fn has_row(table: Node) -> bool {
    docx_model::child_w(table, "tr").is_some()
        || first_descendant(table, &mut |n| {
            docx_model::is_w(n, "tr") && ancestor(n, "tbl") == Some(table)
        })
        .is_some()
}

/// gridValue returns child name's value, or def when it cannot be read.
pub(crate) fn grid_value(parent: Option<Node>, name: &str, def: i64) -> i64 {
    parent
        .and_then(|p| docx_model::child_w(p, name))
        .and_then(|n| docx_model::attr(n, "val"))
        .and_then(|v| gostd::strconv::parse_int(gostd::strings::trim_space(&v), 10, 64).ok())
        .unwrap_or(def)
}

/// attached reports whether node n is attached to a document.
pub(crate) fn attached(n: Node) -> bool {
    std::iter::successors(Some(n), |p| p.parent()).any(|p| p.kind() == Kind::DocumentNode)
}

impl Settler {
    /// padRow pads a short row's grid coverage with w:gridAfter.
    pub(crate) fn pad_row(&self, row: Node) -> std::result::Result<(), gostd::Error> {
        let Some(table) = ancestor(row, "tbl").filter(|_| attached(row)) else {
            return Ok(());
        };
        let columns = docx_model::child_w(table, "tblGrid").map_or(0, |grid| {
            grid.elements_seq()
                .filter(|&c| docx_model::is_w(c, "gridCol"))
                .count() as i64
        });
        let trpr = docx_model::child_w(row, "trPr");
        let after = grid_value(trpr, "gridAfter", 0);
        let mut position = grid_value(trpr, "gridBefore", 0).wrapping_add(after);
        for cell in row_cells(row) {
            position =
                position.wrapping_add(grid_value(docx_model::child_w(cell, "tcPr"), "gridSpan", 1));
        }
        if columns == 0 || position >= columns {
            return Ok(());
        }
        wrap(self.set_grid_after(
            row,
            trpr,
            after.wrapping_add(columns).wrapping_sub(position),
        ))
    }

    /// setGridAfter gives row the w:gridAfter value v, first in its w:trPr as
    /// Word writes a short row. CT_TrPrBase is a repeated choice the schema
    /// cannot place in, so the row's w:trPr is rebuilt (same name, same
    /// place) with the padding first and its other properties as they were.
    pub(crate) fn set_grid_after(
        &self,
        row: Node,
        trpr: Option<Node>,
        v: i64,
    ) -> std::result::Result<(), gostd::Error> {
        let trpr = match trpr {
            Some(trpr) => trpr,
            None => self.h.ensure_in(row, &docx_edit::w("trPr"))?,
        };
        let mut frag = format!("<w:trPr><w:gridAfter w:val=\"{v}\"/>").into_bytes();
        let mut kept = trpr.children();
        kept.retain(|&c| !docx_model::is_w(c, "gridAfter"));
        frag.extend_from_slice(&concat(&kept));
        frag.extend_from_slice(b"</w:trPr>");
        kept.retain(|c| c.kind() == Kind::ElementNode);
        let ws = self.h.workspace();
        let nodes = ws.parse(row, &frag, &word_ns())?;
        let [made] = nodes[..] else {
            return Err(gostd::errors::new(
                "revise: the rebuilt row properties did not parse as one element",
            ));
        };
        // The kept properties are copies (their faults stay theirs); the
        // padding is new.
        ws.record_copy(made, trpr);
        let els = made.elements();
        if els.len() == kept.len() + 1 {
            for (&el, c) in els[1..].iter().zip(kept) {
                ws.record_copy(el, c);
            }
        }
        self.h.replace_with(trpr, made)
    }
}

/// moveRangeMarkers are the milestones of a move's source and destination.
pub(crate) static MOVE_RANGE_MARKERS: &[&str] = &[
    "moveFromRangeStart",
    "moveFromRangeEnd",
    "moveToRangeStart",
    "moveToRangeEnd",
];

impl Settler {
    /// moveMarkers removes move range markers: all of them when everything is
    /// settled, else those of the settled moves.
    pub(crate) fn move_markers(&self, scope: Node) -> std::result::Result<(), gostd::Error> {
        if self.sel.is_some() && self.moves.is_empty() {
            return Ok(());
        }
        let markers = docx_model::descendants(scope, &mut |n| {
            is_any_w(n, MOVE_RANGE_MARKERS)
                && (self.sel.is_none()
                    || docx_model::attr(n, "id")
                        .is_some_and(|id| self.moves.contains::<str>(id.as_ref())))
                && !self.left(n)
        });
        markers.into_iter().try_for_each(|m| self.remove(m))
    }
}

/// wName is the qualified name of WordprocessingML attribute local on an
/// element at n: with the prefix bound to the main namespace there, or
/// unqualified when that namespace is the default one.
pub(crate) fn w_name(n: Node, local: &str) -> String {
    let prefix = [docx_model::NSW, docx_model::NS_STRICT_W]
        .into_iter()
        .find_map(|uri| n.lookup_namespace(uri).filter(|p| !p.is_empty()));
    format!("{}:{local}", prefix.unwrap_or("w"))
}

/// wordNS binds the prefix w of a fragment to parse to the main namespace,
/// whatever prefix the document has for it.
pub(crate) fn word_ns() -> BTreeMap<String, String> {
    BTreeMap::from([("w".to_string(), docx_model::NSW.to_string())])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reviser::tests::{body_of, parse, private};

    /// settled is body with every revision accepted or rejected.
    fn settled(body: &str, accept: bool, drop_emptied_links: bool) -> String {
        let x = parse(body);
        settle(
            &private(&x),
            scope(&x),
            &Options {
                accept,
                drop_emptied_links,
                ..Options::default()
            },
        )
        .unwrap();
        body_of(&x)
    }

    /// Settling only the blocks that hold the selected revisions gives what
    /// visiting the whole scope gives: joins across blocks, rows, cells,
    /// records, a cut field and a fallback branch.
    #[test]
    fn among_settles_as_the_whole_scope() {
        let mark =
            |tag: &str, id: u32| format!(r#"<w:pPr><w:rPr><w:{tag} w:id="{id}"/></w:rPr></w:pPr>"#);
        let cell = |pr: &str, text: &str| {
            format!("<w:tc><w:tcPr>{pr}</w:tcPr><w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:tc>")
        };
        let body = [
            format!(r#"<w:p>{}<w:ins w:id="2"><w:r><w:t>a</w:t></w:r></w:ins></w:p>"#, mark("del", 1)),
            format!(r#"<w:p>{}<w:r><w:rPr><w:b/><w:rPrChange w:id="4"><w:rPr/></w:rPrChange></w:rPr><w:t>b</w:t></w:r></w:p>"#, mark("ins", 3)),
            r#"<w:p><w:r><w:t>untouched</w:t></w:r></w:p>"#.into(),
            r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:del w:id="5"><w:r><w:instrText>PAGE</w:instrText><w:fldChar w:fldCharType="separate"/></w:r></w:del></w:p><w:p><w:r><w:t>1</w:t><w:fldChar w:fldCharType="end"/></w:r></w:p>"#.into(),
            format!(r#"<w:tbl><w:tblGrid><w:gridCol/><w:gridCol/></w:tblGrid><w:tr><w:trPr><w:del w:id="6"/></w:trPr>{0}{0}</w:tr><w:tr>{1}{0}</w:tr></w:tbl>"#, cell("", "c"), cell(r#"<w:cellDel w:id="7"/>"#, "d")),
            format!(r#"<w:tbl><w:tr><w:trPr><w:ins w:id="8"/></w:trPr>{}</w:tr></w:tbl>"#, cell(r#"<w:cellIns w:id="9"/>"#, "e")),
            r#"<mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"><mc:Fallback><w:p><w:del w:id="10"><w:r><w:t>f</w:t></w:r></w:del></w:p></mc:Fallback></mc:AlternateContent>"#.into(),
            r#"<w:p><w:moveTo w:id="11"><w:r><w:t>g</w:t></w:r></w:moveTo><w:moveToRangeEnd w:id="11"/></w:p>"#.into(),
            r#"<w:sectPr><w:pgSz w:w="2"/><w:sectPrChange w:id="12"><w:sectPr><w:pgSz w:w="1"/></w:sectPr></w:sectPrChange></w:sectPr>"#.into(),
        ]
        .concat();
        // Each subset of the twelve revisions, as a bit mask.
        for picks in 0..1u32 << 12 {
            let [whole, narrowed] = [false, true].map(|narrow| {
                let x = parse(&body);
                let id = |n: Node| docx_model::attr(n, "id").and_then(|v| v.parse::<u32>().ok());
                let picked = docx_model::descendants(x.body().unwrap(), &mut |n| {
                    !docx_model::is_w(n, "moveToRangeEnd")
                        && id(n).is_some_and(|id| picks >> (id - 1) & 1 == 1)
                });
                let sel: HashSet<Node> = picked.iter().copied().collect();
                let o = Options {
                    accept: picks % 3 != 0,
                    drop_emptied_record_props: true,
                    select: Some(Rc::new(move |n| sel.contains(&n))),
                    among: narrow.then(|| picked.into()),
                    ..Options::default()
                };
                let settled = settle(&private(&x), scope(&x), &o).map_err(|e| e.to_string());
                (settled, body_of(&x))
            });
            assert_eq!(whole, narrowed, "picks {picks:012b}");
        }
    }

    #[test]
    fn settle_accepts_and_rejects() {
        for (name, body, accept, want) in [
            (
                "accept insertion",
                r#"<w:p><w:ins w:id="1"><w:r><w:t>a</w:t></w:r></w:ins></w:p>"#,
                true,
                "<w:p><w:r><w:t>a</w:t></w:r></w:p>",
            ),
            (
                "reject deletion revives text and field code",
                r#"<w:p><w:del w:id="1"><w:r><w:delText>a</w:delText><w:delInstrText>REF</w:delInstrText></w:r></w:del></w:p>"#,
                false,
                "<w:p><w:r><w:t>a</w:t><w:instrText>REF</w:instrText></w:r></w:p>",
            ),
            (
                "accept deletion keeps markers and comment references",
                r#"<w:p><w:del w:id="1"><w:bookmarkStart w:id="0" w:name="b"/><w:r><w:commentReference w:id="4"/><w:delText>a</w:delText></w:r></w:del></w:p>"#,
                true,
                r#"<w:p><w:bookmarkStart w:id="0" w:name="b"/><w:r><w:commentReference w:id="4"/></w:r></w:p>"#,
            ),
            (
                "accept deletion cutting a field drops its other parts",
                r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText>PAGE</w:instrText></w:r><w:del w:id="1"><w:r><w:fldChar w:fldCharType="separate"/></w:r></w:del><w:r><w:t>1</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#,
                true,
                "<w:p><w:r><w:t>1</w:t></w:r></w:p>",
            ),
            (
                "deleted mark joins into the next paragraph",
                r#"<w:p><w:pPr><w:rPr><w:del w:id="1"/></w:rPr></w:pPr><w:r><w:t>a</w:t></w:r></w:p><w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:t>b</w:t></w:r></w:p>"#,
                true,
                r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:t>a</w:t></w:r><w:r><w:t>b</w:t></w:r></w:p>"#,
            ),
            (
                "rejected inserted row goes with its table",
                r#"<w:tbl><w:tr><w:trPr><w:ins w:id="1"/></w:trPr><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
                false,
                "<w:p/>",
            ),
            (
                "accepted deleted cell empties the table into a paragraph",
                r#"<w:tbl><w:tr><w:tc><w:tcPr><w:cellDel w:id="1"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
                true,
                "<w:p/><w:p/>",
            ),
            (
                "rejected cell change restores the snapshot",
                r#"<w:tbl><w:tr><w:tc><w:tcPr><w:tcW w:w="1"/><w:tcPrChange w:id="1"><w:tcPr><w:gridSpan w:val="2"/></w:tcPr></w:tcPrChange></w:tcPr><w:p/></w:tc></w:tr></w:tbl>"#,
                false,
                r#"<w:tbl><w:tr><w:tc><w:tcPr><w:gridSpan w:val="2"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl>"#,
            ),
            (
                "rejected paragraph change keeps the mark properties",
                r#"<w:p><w:pPr><w:jc w:val="left"/><w:rPr><w:b/></w:rPr><w:pPrChange w:id="1"><w:pPr><w:jc w:val="right"/></w:pPr></w:pPrChange></w:pPr></w:p>"#,
                false,
                r#"<w:p><w:pPr><w:jc w:val="right"/><w:rPr><w:b/></w:rPr></w:pPr></w:p>"#,
            ),
            (
                "rejected paragraph change made on no paragraph properties",
                r#"<w:p><w:pPr><w:jc w:val="left"/><w:pPrChange w:id="1"><w:pPr/></w:pPrChange></w:pPr><w:r><w:t>x</w:t></w:r></w:p><w:p><w:pPr></w:pPr></w:p><w:p><w:pPr/></w:p>"#,
                false,
                "<w:p><w:r><w:t>x</w:t></w:r></w:p><w:p><w:pPr></w:pPr></w:p><w:p><w:pPr/></w:p>",
            ),
            (
                "rejected paragraph change keeps its section properties",
                r#"<w:p><w:pPr><w:jc w:val="left"/><w:sectPr/><w:pPrChange w:id="1"><w:pPr/></w:pPrChange></w:pPr></w:p>"#,
                false,
                "<w:p><w:pPr><w:sectPr/></w:pPr></w:p>",
            ),
            (
                "rejected empty paragraph change restores no properties",
                r#"<w:p><w:pPr><w:pStyle w:val="H1"/><w:jc w:val="left"/><w:pPrChange w:id="1"></w:pPrChange><w:rPr><w:b/></w:rPr></w:pPr></w:p>"#,
                false,
                "<w:p><w:pPr><w:rPr><w:b/></w:rPr></w:pPr></w:p>",
            ),
            (
                "rejected empty run change restores no properties",
                r#"<w:p><w:r><w:rPr><w:b/><w:rPrChange w:id="1"/></w:rPr><w:t>a</w:t></w:r></w:p>"#,
                false,
                "<w:p><w:r><w:rPr></w:rPr><w:t>a</w:t></w:r></w:p>",
            ),
            (
                "accepted empty paragraph change keeps the properties",
                r#"<w:p><w:pPr><w:pStyle w:val="H1"/><w:pPrChange w:id="1"></w:pPrChange></w:pPr></w:p>"#,
                true,
                r#"<w:p><w:pPr><w:pStyle w:val="H1"/></w:pPr></w:p>"#,
            ),
            (
                "rejected empty table grid change only drops the record",
                r#"<w:tbl><w:tblGrid><w:gridCol w:w="5"/><w:tblGridChange w:id="1"/></w:tblGrid><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#,
                false,
                r#"<w:tbl><w:tblGrid><w:gridCol w:w="5"/></w:tblGrid><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#,
            ),
            (
                "rejected inserted row leaves the table its rows in a content control",
                r#"<w:tbl><w:tr><w:trPr><w:ins w:id="1"/></w:trPr><w:tc><w:p/></w:tc></w:tr><w:sdt><w:sdtContent><w:tr><w:tc><w:p/></w:tc></w:tr></w:sdtContent></w:sdt></w:tbl><w:p/>"#,
                false,
                "<w:tbl><w:sdt><w:sdtContent><w:tr><w:tc><w:p/></w:tc></w:tr></w:sdtContent></w:sdt></w:tbl><w:p/>",
            ),
            (
                "accepted deletion of a simple field's result takes the field",
                r#"<w:p><w:r><w:t>a</w:t></w:r><w:fldSimple w:instr=" DATE "><w:fldData>AA==</w:fldData><w:bookmarkStart w:id="0" w:name="b"/><w:del w:id="1"><w:r><w:delText>x</w:delText></w:r></w:del><w:bookmarkEnd w:id="0"/></w:fldSimple><w:fldSimple w:instr="PAGE"/></w:p>"#,
                true,
                r#"<w:p><w:r><w:t>a</w:t></w:r><w:bookmarkStart w:id="0" w:name="b"/><w:bookmarkEnd w:id="0"/><w:fldSimple w:instr="PAGE"/></w:p>"#,
            ),
            (
                "accepted deletions in two fields inside a simple field take all three",
                r#"<w:p><w:r><w:t>a</w:t></w:r><w:fldSimple w:instr="DATE"><w:fldSimple w:instr="A"><w:del w:id="1"><w:r><w:delText>x</w:delText></w:r></w:del></w:fldSimple><w:fldSimple w:instr="B"><w:bookmarkStart w:id="0" w:name="b"/><w:del w:id="2"><w:r><w:delText>y</w:delText></w:r></w:del><w:bookmarkEnd w:id="0"/></w:fldSimple></w:fldSimple></w:p>"#,
                true,
                r#"<w:p><w:r><w:t>a</w:t></w:r><w:bookmarkStart w:id="0" w:name="b"/><w:bookmarkEnd w:id="0"/></w:p>"#,
            ),
            (
                "rejected insertion of a simple field's result keeps the field",
                r#"<w:p><w:r><w:t>a</w:t></w:r><w:fldSimple w:instr=" DATE "><w:fldData>AA==</w:fldData><w:bookmarkStart w:id="0" w:name="b"/><w:ins w:id="1"><w:r><w:t>x</w:t></w:r></w:ins><w:bookmarkEnd w:id="0"/></w:fldSimple><w:fldSimple w:instr="PAGE"/></w:p>"#,
                false,
                r#"<w:p><w:r><w:t>a</w:t></w:r><w:fldSimple w:instr=" DATE "><w:fldData>AA==</w:fldData><w:bookmarkStart w:id="0" w:name="b"/><w:bookmarkEnd w:id="0"/></w:fldSimple><w:fldSimple w:instr="PAGE"/></w:p>"#,
            ),
            (
                "accepted deletion cutting the outer of two nested fields takes the inner one's code and characters",
                r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText>IF</w:instrText></w:r><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText>PAGE</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>1</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r><w:r><w:instrText>x</w:instrText></w:r><w:del w:id="1"><w:r><w:fldChar w:fldCharType="separate"/></w:r></w:del><w:r><w:t>2</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#,
                true,
                "<w:p><w:r><w:t>1</w:t></w:r><w:r><w:t>2</w:t></w:r></w:p>",
            ),
            (
                "rejected paragraph change with the mark's properties in its snapshot keeps the paragraph's own",
                r#"<w:p><w:pPr><w:jc w:val="left"/><w:rPr><w:b/></w:rPr><w:pPrChange w:id="1"><w:pPr><w:jc w:val="right"/><w:rPr><w:i/></w:rPr></w:pPr></w:pPrChange></w:pPr></w:p>"#,
                false,
                r#"<w:p><w:pPr><w:jc w:val="right"/><w:rPr><w:b/></w:rPr></w:pPr></w:p>"#,
            ),
            (
                "rejected paragraph change restores the mark's properties when there are none",
                r#"<w:p><w:pPr><w:jc w:val="left"/><w:pPrChange w:id="1"><w:pPr><w:rPr><w:i/></w:rPr></w:pPr></w:pPrChange></w:pPr></w:p>"#,
                false,
                "<w:p><w:pPr><w:rPr><w:i/></w:rPr></w:pPr></w:p>",
            ),
            (
                "accepted change of a row's table property exceptions",
                r#"<w:tbl><w:tr><w:tblPrEx><w:jc w:val="left"/><w:tblPrExChange w:id="1"><w:tblPrEx><w:jc w:val="right"/></w:tblPrEx></w:tblPrExChange></w:tblPrEx><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
                true,
                r#"<w:tbl><w:tr><w:tblPrEx><w:jc w:val="left"/></w:tblPrEx><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
            ),
            (
                "rejected change of a row's table property exceptions",
                r#"<w:tbl><w:tr><w:tblPrEx><w:jc w:val="left"/><w:tblPrExChange w:id="1"><w:tblPrEx><w:jc w:val="right"/></w:tblPrEx></w:tblPrExChange></w:tblPrEx><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
                false,
                r#"<w:tbl><w:tr><w:tblPrEx><w:jc w:val="right"/></w:tblPrEx><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
            ),
            (
                "rejected change that gave a row table property exceptions",
                r#"<w:tbl><w:tr><w:tblPrEx><w:jc w:val="left"/><w:tblPrExChange w:id="1"><w:tblPrEx/></w:tblPrExChange></w:tblPrEx><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
                false,
                "<w:tbl><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>",
            ),
            (
                "accepted numbering of a paragraph",
                r#"<w:p><w:pPr><w:numPr><w:numId w:val="1"/><w:ins w:id="1" w:author="A"/></w:numPr></w:pPr></w:p>"#,
                true,
                r#"<w:p><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr></w:pPr></w:p>"#,
            ),
            (
                "rejected numbering of a paragraph",
                r#"<w:p><w:pPr><w:numPr><w:numId w:val="1"/><w:ins w:id="1" w:author="A"/></w:numPr></w:pPr></w:p>"#,
                false,
                "<w:p></w:p>",
            ),
            (
                "rejected numbering keeps the other properties",
                r#"<w:p><w:pPr><w:keepNext/><w:numPr><w:numId w:val="1"/><w:ins w:id="1" w:author="A"/></w:numPr></w:pPr></w:p>"#,
                false,
                "<w:p><w:pPr><w:keepNext/></w:pPr></w:p>",
            ),
            (
                "rejected change brings back numbering that is rejected too",
                r#"<w:p><w:pPr><w:jc w:val="left"/><w:pPrChange w:id="2"><w:pPr><w:numPr><w:numId w:val="1"/><w:ins w:id="1" w:author="A"/></w:numPr></w:pPr></w:pPrChange></w:pPr></w:p>"#,
                false,
                "<w:p></w:p>",
            ),
            (
                "accepted cell merge",
                r#"<w:tbl><w:tr><w:tc><w:tcPr><w:tcW w:w="5" w:type="dxa"/><w:cellMerge w:id="1" w:vMerge="rest"/></w:tcPr><w:p/></w:tc></w:tr><w:tr><w:tc><w:tcPr><w:tcW w:w="5" w:type="dxa"/><w:cellMerge w:id="2" w:vMerge="cont"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
                true,
                r#"<w:tbl><w:tr><w:tc><w:tcPr><w:tcW w:w="5" w:type="dxa"/><w:vMerge w:val="restart"/></w:tcPr><w:p/></w:tc></w:tr><w:tr><w:tc><w:tcPr><w:tcW w:w="5" w:type="dxa"/><w:vMerge w:val="continue"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
            ),
            (
                "rejected cell merge",
                r#"<w:tbl><w:tr><w:tc><w:tcPr><w:tcW w:w="5" w:type="dxa"/><w:cellMerge w:id="1" w:vMerge="rest"/></w:tcPr><w:p/></w:tc></w:tr><w:tr><w:tc><w:tcPr><w:tcW w:w="5" w:type="dxa"/><w:cellMerge w:id="2" w:vMerge="cont"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
                false,
                r#"<w:tbl><w:tr><w:tc><w:tcPr><w:tcW w:w="5" w:type="dxa"/></w:tcPr><w:p/></w:tc></w:tr><w:tr><w:tc><w:tcPr><w:tcW w:w="5" w:type="dxa"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
            ),
            (
                "accepted cell split",
                r#"<w:tbl><w:tr><w:tc><w:tcPr><w:cellMerge w:id="1" w:vMergeOrig="rest"/></w:tcPr><w:p/></w:tc></w:tr><w:tr><w:tc><w:tcPr><w:cellMerge w:id="2" w:vMergeOrig="cont"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
                true,
                r#"<w:tbl><w:tr><w:tc><w:p/></w:tc></w:tr><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
            ),
            (
                "rejected cell split",
                r#"<w:tbl><w:tr><w:tc><w:tcPr><w:cellMerge w:id="1" w:vMergeOrig="rest"/></w:tcPr><w:p/></w:tc></w:tr><w:tr><w:tc><w:tcPr><w:cellMerge w:id="2" w:vMergeOrig="cont"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
                false,
                r#"<w:tbl><w:tr><w:tc><w:tcPr><w:vMerge w:val="restart"/></w:tcPr><w:p/></w:tc></w:tr><w:tr><w:tc><w:tcPr><w:vMerge w:val="continue"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
            ),
            (
                "accepted cell merge with a property change",
                r#"<w:tbl><w:tr><w:tc><w:tcPr><w:vMerge w:val="restart"/><w:cellMerge w:id="1" w:vMerge="rest"/><w:tcPrChange w:id="3"><w:tcPr><w:tcW w:w="5" w:type="dxa"/><w:cellMerge w:id="4" w:vMerge="cont"/></w:tcPr></w:tcPrChange></w:tcPr><w:p/></w:tc></w:tr><w:tr><w:tc><w:tcPr></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
                true,
                r#"<w:tbl><w:tr><w:tc><w:tcPr><w:vMerge w:val="restart"/></w:tcPr><w:p/></w:tc></w:tr><w:tr><w:tc><w:tcPr></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
            ),
            (
                "rejected cell merge with a property change",
                r#"<w:tbl><w:tr><w:tc><w:tcPr><w:vMerge w:val="restart"/><w:cellMerge w:id="1" w:vMerge="rest"/><w:tcPrChange w:id="3"><w:tcPr><w:tcW w:w="5" w:type="dxa"/><w:cellMerge w:id="4" w:vMerge="cont"/></w:tcPr></w:tcPrChange></w:tcPr><w:p/></w:tc></w:tr><w:tr><w:tc><w:tcPr></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
                false,
                r#"<w:tbl><w:tr><w:tc><w:tcPr><w:tcW w:w="5" w:type="dxa"/></w:tcPr><w:p/></w:tc></w:tr><w:tr><w:tc><w:tcPr></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
            ),
            (
                "cell merge giving no state",
                r#"<w:tbl><w:tr><w:tc><w:tcPr><w:vMerge w:val="restart"/><w:cellMerge w:id="1"/></w:tcPr><w:p/></w:tc></w:tr><w:tr><w:tc><w:tcPr></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
                true,
                r#"<w:tbl><w:tr><w:tc><w:tcPr><w:vMerge w:val="restart"/></w:tcPr><w:p/></w:tc></w:tr><w:tr><w:tc><w:tcPr></w:tcPr><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
            ),
            (
                "accepted row both inserted and deleted",
                r#"<w:tbl><w:tr><w:trPr><w:ins w:id="1"/><w:del w:id="2"/></w:trPr><w:tc><w:p/></w:tc></w:tr><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
                true,
                r#"<w:tbl><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
            ),
            (
                "rejected row both inserted and deleted",
                r#"<w:tbl><w:tr><w:trPr><w:ins w:id="1"/><w:del w:id="2"/></w:trPr><w:tc><w:p/></w:tc></w:tr><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
                false,
                r#"<w:tbl><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
            ),
        ] {
            assert_eq!(settled(body, accept, false), want, "{name}");
        }
    }

    // Revisions recorded inside an equation, the form CT_OMath and
    // CT_CtrlPr give them: w:ins and w:del around the math runs, and in a
    // structure's m:ctrlPr for the structure itself.
    #[test]
    fn settle_math() {
        for (name, body, accept, want) in [
            (
                "accepted deletion of a whole equation leaves no equation",
                r#"<w:p><w:r><w:t>a</w:t></w:r><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><w:del w:id="1"><m:r><m:t>E=m</m:t></m:r></w:del><m:sSup><m:sSupPr><m:ctrlPr><w:del w:id="2"><w:rPr><w:i/></w:rPr></w:del></m:ctrlPr></m:sSupPr><m:e><w:del w:id="3"><m:r><m:t>c</m:t></m:r></w:del></m:e><m:sup><w:del w:id="4"><m:r><m:t>2</m:t></m:r></w:del></m:sup></m:sSup></m:oMath></w:p>"#,
                true,
                "<w:p><w:r><w:t>a</w:t></w:r></w:p>",
            ),
            (
                "rejected insertion of a whole equation leaves no equation",
                r#"<w:p><w:r><w:t>a</w:t></w:r><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><w:ins w:id="1"><m:r><m:t>E=m</m:t></m:r></w:ins><m:sSup><m:sSupPr><m:ctrlPr><w:ins w:id="2"><w:rPr><w:i/></w:rPr></w:ins></m:ctrlPr></m:sSupPr><m:e><w:ins w:id="3"><m:r><m:t>c</m:t></m:r></w:ins></m:e><m:sup><w:ins w:id="4"><m:r><m:t>2</m:t></m:r></w:ins></m:sup></m:sSup></m:oMath></w:p>"#,
                false,
                "<w:p><w:r><w:t>a</w:t></w:r></w:p>",
            ),
            (
                "rejected deletion of a whole equation restores it",
                r#"<w:p><w:r><w:t>a</w:t></w:r><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><w:del w:id="1"><m:r><m:t>E=m</m:t></m:r></w:del><m:sSup><m:sSupPr><m:ctrlPr><w:del w:id="2"><w:rPr><w:i/></w:rPr></w:del></m:ctrlPr></m:sSupPr><m:e><w:del w:id="3"><m:r><m:t>c</m:t></m:r></w:del></m:e><m:sup><w:del w:id="4"><m:r><m:t>2</m:t></m:r></w:del></m:sup></m:sSup></m:oMath></w:p>"#,
                false,
                r#"<w:p><w:r><w:t>a</w:t></w:r><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>E=m</m:t></m:r><m:sSup><m:sSupPr><m:ctrlPr><w:rPr><w:i/></w:rPr></m:ctrlPr></m:sSupPr><m:e><m:r><m:t>c</m:t></m:r></m:e><m:sup><m:r><m:t>2</m:t></m:r></m:sup></m:sSup></m:oMath></w:p>"#,
            ),
            (
                "accepted insertion of a whole equation keeps it",
                r#"<w:p><w:r><w:t>a</w:t></w:r><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><w:ins w:id="1"><m:r><m:t>E=m</m:t></m:r></w:ins><m:sSup><m:sSupPr><m:ctrlPr><w:ins w:id="2"><w:rPr><w:i/></w:rPr></w:ins></m:ctrlPr></m:sSupPr><m:e><w:ins w:id="3"><m:r><m:t>c</m:t></m:r></w:ins></m:e><m:sup><w:ins w:id="4"><m:r><m:t>2</m:t></m:r></w:ins></m:sup></m:sSup></m:oMath></w:p>"#,
                true,
                r#"<w:p><w:r><w:t>a</w:t></w:r><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>E=m</m:t></m:r><m:sSup><m:sSupPr><m:ctrlPr><w:rPr><w:i/></w:rPr></m:ctrlPr></m:sSupPr><m:e><m:r><m:t>c</m:t></m:r></m:e><m:sup><m:r><m:t>2</m:t></m:r></m:sup></m:sSup></m:oMath></w:p>"#,
            ),
            (
                "accepted deletion of a display equation takes its m:oMathPara",
                r#"<w:p><m:oMathPara xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:oMath><w:del w:id="1"><m:r><m:t>x</m:t></m:r></w:del></m:oMath></m:oMathPara></w:p>"#,
                true,
                "<w:p></w:p>",
            ),
            (
                "a display equation keeps its other line",
                r#"<w:p><m:oMathPara xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:oMath><w:del w:id="1"><m:r><m:t>x</m:t></m:r></w:del></m:oMath><m:oMath><m:r><m:t>y</m:t></m:r></m:oMath></m:oMathPara></w:p>"#,
                true,
                r#"<w:p><m:oMathPara xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:oMath><m:r><m:t>y</m:t></m:r></m:oMath></m:oMathPara></w:p>"#,
            ),
            (
                "a deleted structure leaves its live content in its place",
                r#"<w:p><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>a</m:t></m:r><m:f><m:fPr><m:type m:val="bar"/><m:ctrlPr><w:del w:id="1"></w:del></m:ctrlPr></m:fPr><m:num><m:argPr/><m:r><m:t>b</m:t></m:r></m:num><m:den><m:r><m:t>c</m:t></m:r><m:ctrlPr/></m:den></m:f><m:r><m:t>d</m:t></m:r></m:oMath></w:p>"#,
                true,
                r#"<w:p><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>a</m:t></m:r><m:r><m:t>b</m:t></m:r><m:r><m:t>c</m:t></m:r><m:r><m:t>d</m:t></m:r></m:oMath></w:p>"#,
            ),
            (
                "a deleted matrix leaves the content of its rows",
                r#"<w:p><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:m><m:mPr><m:ctrlPr><w:del w:id="1"></w:del></m:ctrlPr></m:mPr><m:mr><m:e><m:r><m:t>a</m:t></m:r></m:e><m:e><m:r><m:t>b</m:t></m:r></m:e></m:mr><m:mr><m:e><m:r><m:t>c</m:t></m:r></m:e></m:mr></m:m></m:oMath></w:p>"#,
                true,
                r#"<w:p><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>a</m:t></m:r><m:r><m:t>b</m:t></m:r><m:r><m:t>c</m:t></m:r></m:oMath></w:p>"#,
            ),
            (
                "a deleted exponent leaves its empty argument and the equation",
                r#"<w:p><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:sSup><m:e><m:r><m:t>c</m:t></m:r></m:e><m:sup><w:del w:id="1"><m:r><m:t>2</m:t></m:r></w:del></m:sup></m:sSup></m:oMath></w:p>"#,
                true,
                r#"<w:p><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:sSup><m:e><m:r><m:t>c</m:t></m:r></m:e><m:sup></m:sup></m:sSup></m:oMath></w:p>"#,
            ),
            (
                "an empty equation the document had stays",
                r#"<w:p><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"></m:oMath><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>a</m:t></m:r><w:del w:id="1"><m:r><m:t>x</m:t></m:r></w:del></m:oMath></w:p>"#,
                true,
                r#"<w:p><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"></m:oMath><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>a</m:t></m:r></m:oMath></w:p>"#,
            ),
            (
                "a mark in an argument's own m:ctrlPr goes alone",
                r#"<w:p><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:sSup><m:e><m:r><m:t>c</m:t></m:r><m:ctrlPr><w:del w:id="1"></w:del></m:ctrlPr></m:e><m:sup><m:r><m:t>2</m:t></m:r></m:sup></m:sSup></m:oMath></w:p>"#,
                true,
                r#"<w:p><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:sSup><m:e><m:r><m:t>c</m:t></m:r><m:ctrlPr></m:ctrlPr></m:e><m:sup><m:r><m:t>2</m:t></m:r></m:sup></m:sSup></m:oMath></w:p>"#,
            ),
        ] {
            assert_eq!(settled(body, accept, false), want, "{name}");
        }
    }

    // A hyperlink that was empty before settling, or keeps content, stays;
    // without the option every hyperlink stays.
    #[test]
    fn settle_drops_emptied_links() {
        for (name, body, accept, want) in [
            (
                "accepted deletion empties the link",
                r#"<w:p><w:hyperlink w:anchor="a"><w:del w:id="1"><w:bookmarkStart w:id="0" w:name="b"/><w:r><w:delText>x</w:delText></w:r></w:del></w:hyperlink><w:hyperlink w:anchor="a"/></w:p>"#,
                true,
                r#"<w:p><w:bookmarkStart w:id="0" w:name="b"/><w:hyperlink w:anchor="a"/></w:p>"#,
            ),
            (
                "rejected insertion empties the link",
                r#"<w:p><w:r><w:t>a</w:t></w:r><w:hyperlink w:anchor="a"><w:ins w:id="1"><w:r><w:t>x</w:t></w:r></w:ins></w:hyperlink></w:p>"#,
                false,
                "<w:p><w:r><w:t>a</w:t></w:r></w:p>",
            ),
            (
                "a link with content left stays",
                r#"<w:p><w:hyperlink w:anchor="a"><w:del w:id="1"><w:r><w:delText>x</w:delText></w:r></w:del><w:ins w:id="2"><w:r><w:t>y</w:t></w:r></w:ins></w:hyperlink></w:p>"#,
                true,
                r#"<w:p><w:hyperlink w:anchor="a"><w:r><w:t>y</w:t></w:r></w:hyperlink></w:p>"#,
            ),
        ] {
            assert_eq!(settled(body, accept, true), want, "{name}");
            let plain = settled(body, accept, false);
            assert!(
                plain.contains("<w:hyperlink"),
                "{name}: without the option the link went: {plain}"
            );
        }
    }

    // Mark properties that keep something, and empty ones the input already
    // had, stay; without the option the emptied w:rPr stays.
    #[test]
    fn settle_drops_emptied_mark_properties() {
        const EMPTY: &str = "<w:rPr></w:rPr>";
        for (name, body, accept, want) in [
            (
                "accepted inserted mark",
                r#"<w:p><w:pPr><w:rPr><w:ins w:id="1"/></w:rPr></w:pPr><w:r><w:t>x</w:t></w:r></w:p><w:p><w:pPr><w:rPr></w:rPr></w:pPr></w:p><w:p><w:pPr/></w:p><w:p><w:pPr><w:rPr/></w:pPr></w:p>"#,
                true,
                "<w:p><w:r><w:t>x</w:t></w:r></w:p><w:p><w:pPr><w:rPr></w:rPr></w:pPr></w:p><w:p><w:pPr/></w:p><w:p><w:pPr><w:rPr/></w:pPr></w:p>",
            ),
            (
                "accepted inserted mark of a styled paragraph",
                r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/><w:rPr><w:ins w:id="1"/></w:rPr></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
                true,
                r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
            ),
            (
                "accepted inserted mark with run properties",
                r#"<w:p><w:pPr><w:rPr><w:ins w:id="1"/><w:b/></w:rPr></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
                true,
                "<w:p><w:pPr><w:rPr><w:b/></w:rPr></w:pPr><w:r><w:t>x</w:t></w:r></w:p>",
            ),
            (
                "rejected deleted mark",
                r#"<w:p><w:pPr><w:rPr><w:del w:id="1"/></w:rPr></w:pPr><w:r><w:t>x</w:t></w:r></w:p><w:p/><w:p><w:pPr><w:rPr></w:rPr></w:pPr></w:p><w:p><w:pPr/></w:p><w:p><w:pPr><w:rPr/></w:pPr></w:p>"#,
                false,
                "<w:p><w:r><w:t>x</w:t></w:r></w:p><w:p/><w:p><w:pPr><w:rPr></w:rPr></w:pPr></w:p><w:p><w:pPr/></w:p><w:p><w:pPr><w:rPr/></w:pPr></w:p>",
            ),
            (
                "rejected deleted mark of a styled paragraph",
                r#"<w:p><w:pPr><w:pStyle w:val="Quote"/><w:rPr><w:del w:id="1"/></w:rPr></w:pPr></w:p><w:p/>"#,
                false,
                r#"<w:p><w:pPr><w:pStyle w:val="Quote"/></w:pPr></w:p><w:p/>"#,
            ),
            (
                "rejected mark property change made on no mark properties",
                r#"<w:p><w:pPr><w:rPr><w:b/><w:rPrChange w:id="1"><w:rPr/></w:rPrChange></w:rPr></w:pPr><w:r><w:t>x</w:t></w:r></w:p><w:p><w:pPr><w:rPr></w:rPr></w:pPr></w:p><w:p><w:pPr/></w:p><w:p><w:pPr><w:rPr/></w:pPr></w:p>"#,
                false,
                "<w:p><w:r><w:t>x</w:t></w:r></w:p><w:p><w:pPr><w:rPr></w:rPr></w:pPr></w:p><w:p><w:pPr/></w:p><w:p><w:pPr><w:rPr/></w:pPr></w:p>",
            ),
            (
                "rejected mark property change of a styled paragraph",
                r#"<w:p><w:pPr><w:jc w:val="center"/><w:rPr><w:i/><w:rPrChange w:id="1"><w:rPr></w:rPr></w:rPrChange></w:rPr></w:pPr></w:p>"#,
                false,
                r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr></w:p>"#,
            ),
            (
                "rejected mark property change restoring properties",
                r#"<w:p><w:pPr><w:rPr><w:i/><w:rPrChange w:id="1"><w:rPr><w:b/></w:rPr></w:rPrChange></w:rPr></w:pPr></w:p>"#,
                false,
                "<w:p><w:pPr><w:rPr><w:b/></w:rPr></w:pPr></w:p>",
            ),
            (
                "accepted mark property change that removed every property",
                r#"<w:p><w:pPr><w:rPr><w:rPrChange w:id="1"><w:rPr><w:b/></w:rPr></w:rPrChange></w:rPr></w:pPr></w:p><w:p><w:pPr><w:rPr></w:rPr></w:pPr></w:p><w:p><w:pPr/></w:p><w:p><w:pPr><w:rPr/></w:pPr></w:p>"#,
                true,
                "<w:p></w:p><w:p><w:pPr><w:rPr></w:rPr></w:pPr></w:p><w:p><w:pPr/></w:p><w:p><w:pPr><w:rPr/></w:pPr></w:p>",
            ),
        ] {
            assert_eq!(settled(body, accept, true), want, "{name}");
            let plain = settled(body, accept, false);
            assert!(
                plain.matches(EMPTY).count() > want.matches(EMPTY).count()
                    || body.contains("<w:b/>"),
                "{name}: without the option the emptied mark properties went: {plain}"
            );
        }
    }

    // The w:rPr of a w:pPrChange's snapshot is not a paragraph's mark
    // properties, and the w:pPrChange needs its w:pPr.
    #[test]
    fn settle_keeps_snapshot_mark_properties() {
        let x = parse(
            r#"<w:p><w:pPr><w:jc w:val="center"/><w:pPrChange w:id="1"><w:pPr><w:rPr><w:i/><w:rPrChange w:id="2"><w:rPr/></w:rPrChange></w:rPr></w:pPr></w:pPrChange></w:pPr></w:p>"#,
        );
        let pick = |n: Node| docx_model::is_w(n, "rPrChange");
        settle(
            &private(&x),
            scope(&x),
            &Options {
                select: Some(Rc::new(pick)),
                drop_emptied_links: true,
                ..Options::default()
            },
        )
        .unwrap();
        assert_eq!(
            body_of(&x),
            r#"<w:p><w:pPr><w:jc w:val="center"/><w:pPrChange w:id="1"><w:pPr><w:rPr></w:rPr></w:pPr></w:pPrChange></w:pPr></w:p>"#
        );
    }

    /// Settling one author's rows, cells or wrappers among many of another's
    /// asks about each revision a few times, not again for each one settled:
    /// the cost is linear in their number.
    #[test]
    fn settle_asks_once() {
        const PAIRS: usize = 200;
        for (name, before, unit, after) in [
            (
                "rows",
                "<w:tbl>",
                r#"<w:tr><w:trPr><w:ins w:id="1" w:author="A"/></w:trPr><w:tc><w:p/></w:tc></w:tr>"#,
                "</w:tbl><w:p/>",
            ),
            (
                "cells",
                "<w:tbl>",
                r#"<w:tr><w:tc><w:tcPr><w:cellIns w:id="1" w:author="A"/></w:tcPr><w:p/></w:tc></w:tr>"#,
                "</w:tbl><w:p/>",
            ),
            (
                "wrappers",
                "<w:p>",
                r#"<w:ins w:id="1" w:author="A"><w:r><w:t>a</w:t></w:r></w:ins>"#,
                "</w:p>",
            ),
        ] {
            let pair = unit.to_string() + &unit.replacen(r#""A""#, r#""B""#, 1);
            let x = parse(&(before.to_string() + &pair.repeat(PAIRS) + after));
            let asked = Rc::new(std::cell::Cell::new(0));
            let count = asked.clone();
            let o = Options {
                accept: true,
                select: Some(Rc::new(move |n| {
                    count.set(count.get() + 1);
                    docx_model::attr_or(n, "author") == "B"
                })),
                ..Options::default()
            };
            assert_eq!(settle(&private(&x), scope(&x), &o).unwrap(), PAIRS as i64);
            assert!(
                asked.get() <= 20 * PAIRS,
                "{name}: asked {} times",
                asked.get()
            );
        }
    }
}
