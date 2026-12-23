use crate::*;
use ooxml_tree::Node;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// hiddenCells returns the cells (w:tc) of table t that read leaves out
/// in view v: the continuation cells a rowspan above covers, and, outside
/// markup, the cells of rows the view removes. It walks rows the way
/// renderTable does.
pub(crate) fn hidden_cells(t: Node, v: View) -> HashSet<Node> {
    let (row_nodes, rows) = shown_rows(t);
    let mut hidden = HashSet::new();
    // The rows still covered below, by grid column.
    let mut covered: HashMap<u32, u32> = HashMap::new();
    for (ri, row) in rows.iter().enumerate() {
        if v != View::Markup && docx_model::row_goes(row_nodes[ri], v == View::Final) {
            hidden.extend(row.iter().map(|cell| cell.node));
            continue;
        }
        let mut pending = Vec::new();
        for cell in row {
            if cell.cont && covered.contains_key(&cell.grid_start) {
                hidden.insert(cell.node);
            } else if cell.restart {
                let span = rowspan_of(&rows, ri, cell.grid_start);
                if span > 1 {
                    pending.push((cell.grid_start, span - 1));
                }
            }
        }
        covered.retain(|_, left| {
            *left -= 1;
            *left > 0
        });
        covered.extend(pending);
    }
    hidden
}

/// Visibility answers, for one view, whether read shows a paragraph with
/// its own address, and what read renders under that address. It caches
/// what it judges (each table's hidden cells, each block list's groups),
/// so one Visibility serves a whole listing; it must not outlive an edit
/// to what it has judged.
#[derive(Default)]
pub struct Visibility {
    pub(crate) view: View,
    pub(crate) tables: RefCell<HashMap<Node, HashSet<Node>>>,
    /// branches are the shown branches (docx_model::shown_box_branch) of
    /// the alternate content judged so far.
    pub(crate) branches: RefCell<HashMap<Node, Option<Node>>>,
    /// blocks are the block lists (keyed by their container) laid out for
    /// an unsettled render (blockStep).
    pub(crate) blocks: RefCell<HashMap<Node, BlockLayout>>,
    /// main is the root of the main document whose paragraphs kept
    /// judges; nil when read renders the view unsettled.
    pub(crate) main: Option<Node>,
    /// settled is the settled copy of the main document read renders the
    /// view from; nil when it renders unsettled.
    pub(crate) settled: Option<Rc<docx_model::XML>>,
    /// kept maps each main-document paragraph whose address the settled
    /// render of the view shows to what it renders there (ForDocument).
    pub(crate) kept: HashMap<Node, Rendering>,
}

/// Rendering is what read renders under one paragraph's address in a
/// view: Node is the paragraph whose text the render shows (a paragraph
/// of the settled copy in the final and original views, else the
/// addressed paragraph), and Parts are the paragraphs of the document, in
/// order, whose content the view shows there: the addressed paragraph
/// alone, unless the view joins others into it (their paragraph marks are
/// tracked deletions in the final view, insertions in the original view).
/// Joined is true when Node is the addressed paragraph's group (Parts
/// rendered one after the other) rather than one paragraph.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Rendering {
    pub node: Option<Node>,
    pub parts: Vec<Node>,
    pub joined: bool,
}

/// blockLayout is one block list laid out for an unsettled render: the
/// paragraphs it leaves out and the paragraph groups it shows, keyed by
/// their last paragraph (blockStep).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct BlockLayout {
    pub(crate) hidden: HashSet<Node>,
    pub(crate) groups: HashMap<Node, Vec<Node>>,
}

/// NewVisibility returns a Visibility for view v that judges a paragraph
/// by the unsettled rules alone: the tables (hiddenCells) and, outside
/// markup, the block lists (blockStep). In the markup view this is what
/// read shows; ForDocument is exact in every view.
pub fn new_visibility(v: View) -> Rc<Visibility> {
    Rc::new(Visibility {
        view: v,
        ..Default::default()
    })
}

/// ForDocument returns the Visibility of read's render of d in view v.
/// read renders the final and original views from a settled copy of the
/// main document (renderSettled); a main-document paragraph is then shown
/// when the copy keeps a paragraph carrying its address outside a cell
/// the copy's tables hide, and that copy paragraph is what read renders
/// under it. A paragraph a tracked change removes, or joins into the next
/// by removing its mark, is not shown under its own address. Other
/// stories, and every story when no copy can be settled, are judged by
/// NewVisibility's rules, which are how read renders them.
pub fn for_document(
    d: &docx_model::Document,
    v: View,
) -> std::result::Result<Rc<Visibility>, gostd::Error> {
    if v == View::Markup {
        return Ok(new_visibility(v));
    }
    let Some(mut sm) = settle_main(d, v)? else {
        return Ok(new_visibility(v));
    };
    let copy_shown = new_visibility(v);
    let mut kept = HashMap::new();
    for c in sm.cp.all_paragraphs() {
        if let Some(&o) = sm.orig.get(&c)
            && copy_shown.shown(c)
        {
            let parts = sm.parts.remove(&c).unwrap_or_default();
            kept.insert(
                o,
                Rendering {
                    node: Some(c),
                    parts,
                    joined: false,
                },
            );
        }
    }
    Ok(Rc::new(Visibility {
        view: v,
        main: d.xml.root(),
        settled: Some(sm.cp),
        kept,
        ..Default::default()
    }))
}

impl Visibility {
    /// Settled returns the settled copy of the main document that read renders
    /// the view from (ForDocument), or nil when read renders the view from the
    /// document itself. Its sections name the headers and footers the view
    /// shows, and its note references the notes.
    pub fn settled(&self) -> Option<Rc<docx_model::XML>> {
        self.settled.clone()
    }

    /// Shown reports whether read shows paragraph p, with its own address,
    /// in the view (Rendered).
    pub fn shown(&self, p: Node) -> bool {
        self.rendered(p).is_some()
    }

    /// Rendered reports whether read shows paragraph p, with its own address,
    /// in the view, and what it renders there. For a main-document paragraph
    /// of a settled view, the settled copy decides (ForDocument). Otherwise p
    /// is not shown when it lies, at any depth, inside a cell hiddenCells
    /// leaves out of its table or in a branch read leaves out (LeftOut), or, outside markup, when its block list joins
    /// it into the next paragraph or drops it (blockStep); a shown paragraph
    /// renders as its group, the paragraphs joined into it and itself.
    pub fn rendered(&self, p: Node) -> Option<Rendering> {
        if self.in_main(p) {
            return self.kept.get(&p).cloned();
        }
        if self.left_out(p) {
            return None;
        }
        for n in std::iter::successors(p.parent(), |n| n.parent()) {
            if !docx_model::is_w(n, "tc") {
                continue;
            }
            let table = std::iter::successors(n.parent(), |t| t.parent())
                .find(|&t| docx_model::is_w(t, "tbl"));
            let Some(t) = table else { continue };
            let known = self
                .tables
                .borrow()
                .get(&t)
                .map(|hidden| hidden.contains(&n));
            let hides = known.unwrap_or_else(|| {
                let hidden = hidden_cells(t, self.view);
                let hides = hidden.contains(&n);
                self.tables.borrow_mut().insert(t, hidden);
                hides
            });
            if hides {
                return None;
            }
        }
        let own = Rendering {
            node: Some(p),
            parts: vec![p],
            joined: false,
        };
        if self.view == View::Markup {
            return Some(own);
        }
        let Some(c) = block_container(p) else {
            return Some(own);
        };
        let known = self.blocks.borrow().contains_key(&c);
        if !known {
            let mut layout = BlockLayout::default();
            if docx_model::is_w(c, "body") {
                for list in partition_sections(c) {
                    layout_blocks(&list, self.view, &mut layout);
                }
            } else {
                layout_blocks(&effective_block_children(c), self.view, &mut layout);
            }
            self.blocks.borrow_mut().insert(c, layout);
        }
        let blocks = self.blocks.borrow();
        let layout = &blocks[&c];
        if layout.hidden.contains(&p) {
            return None;
        }
        Some(match layout.groups.get(&p) {
            Some(g) => Rendering {
                node: Some(p),
                parts: g.clone(),
                joined: true,
            },
            None => own,
        })
    }

    /// Copy reports whether paragraph p is in a stored copy of a text box
    /// (docx_model::TextBoxes), which has no address of its own.
    pub fn copy(&self, p: Node) -> bool {
        let mut c = p;
        while let Some(n) = c.parent() {
            if docx_model::is_local(n, "AlternateContent") {
                let shown = *self
                    .branches
                    .borrow_mut()
                    .entry(n)
                    .or_insert_with(|| docx_model::shown_box_branch(n));
                if shown.is_some_and(|b| b != c) {
                    return true;
                }
            }
            c = n;
        }
        false
    }

    /// LeftOut reports whether paragraph p is in a branch of an
    /// mc:AlternateContent read leaves out: a stored copy of a text box
    /// (Copy), or, outside a run, a branch other than the effective one.
    pub fn left_out(&self, p: Node) -> bool {
        if self.copy(p) {
            return true;
        }
        let branches = self.branches.borrow();
        let mut c = p;
        while let Some(n) = c.parent() {
            if docx_model::is_local(n, "AlternateContent")
                && branches[&n].is_none()
                && docx_model::alternate_content_branch(n) != Some(c)
            {
                return true;
            }
            c = n;
        }
        false
    }

    /// inMain reports whether p lies in the main document s.kept judges.
    pub(crate) fn in_main(&self, p: Node) -> bool {
        self.main.is_some()
            && std::iter::successors(Some(p), |n| n.parent()).any(|n| Some(n) == self.main)
    }
}

/// blockContainer returns the element whose block list (effectiveStoryChildren)
/// holds paragraph p: its nearest ancestor that is not a content control,
/// custom XML or alternate content wrapper, or nil.
pub(crate) fn block_container(p: Node) -> Option<Node> {
    std::iter::successors(p.parent(), |n| n.parent()).find(|&n| {
        !["sdt", "sdtContent", "customXml"]
            .iter()
            .any(|l| docx_model::is_w(n, l))
            && !["AlternateContent", "Choice", "Fallback"]
                .iter()
                .any(|l| docx_model::is_local(n, l))
    })
}

/// layoutBlocks adds block list children, laid out for view v, to layout:
/// a paragraph the view drops and every paragraph of a group but the last
/// are hidden, and a group of more than one paragraph is recorded under
/// its last (blockStep).
pub(crate) fn layout_blocks(children: &[Node], v: View, layout: &mut BlockLayout) {
    let mut i = 0;
    while i < children.len() {
        let (kind, size) = block_step(children, i, v);
        match kind {
            BlockKind::Vanished => {
                layout.hidden.insert(children[i]);
            }
            BlockKind::Group => {
                let group = &children[i..i + size];
                if let [joined @ .., last] = group {
                    layout.hidden.extend(joined);
                    if !joined.is_empty() {
                        layout.groups.insert(*last, group.to_vec());
                    }
                }
            }
            _ => {}
        }
        i += size;
    }
}
