//! Text boxes. A text box is a w:txbxContent somewhere inside a run of a
//! paragraph, with paragraphs and tables of its own. Word stores most boxes
//! twice: in the mc:Choice of an mc:AlternateContent inside the run
//! (DrawingML) and again in its mc:Fallback (VML) for older programs. The
//! first branch that holds a box is the copy read shows and plans address;
//! the boxes of the other branches are its stored copies.

use crate::*;
use ooxml_tree::Node;
use std::collections::{HashMap, HashSet};

/// TextBox is a text box read shows: its content and the paragraph
/// holding it (a box's paragraph, for a box inside a box).
#[derive(Copy, Clone, Debug)]
pub struct TextBox {
    pub content: Node,
    pub host: Option<Node>,
}

/// BoxCopy pairs the text boxes of the shown branch of one
/// mc:AlternateContent with those of another of its branches: the
/// outermost w:txbxContent elements of each, in document order.
#[derive(Clone, Debug)]
pub struct BoxCopy {
    pub host: Node,
    pub shown: Vec<Node>,
    pub other: Vec<Node>,
    /// the branch of other
    branch: Node,
}

/// LeftBranch is a branch read leaves out and the paragraph around it
/// (None for one between paragraphs).
#[derive(Copy, Clone, Debug)]
pub struct LeftBranch {
    pub branch: Node,
    pub host: Option<Node>,
}

/// TextBoxes are the text boxes under one element.
#[derive(Clone, Debug, Default)]
pub struct TextBoxes {
    /// the boxes read shows, in document order, a box inside a box after
    /// the one holding it
    pub list: Vec<TextBox>,
    /// shown boxes paired with their stored copies, in document order,
    /// those inside a shown box included
    pub copies: Vec<BoxCopy>,
    /// the branches with content that read leaves out of an
    /// mc:AlternateContent outside a run, where its effective branch is
    /// content of the story (alternate_content_branch)
    pub left: Vec<LeftBranch>,
    /// the branches holding stored copies, and those of left
    hidden: HashSet<Node>,
}

/// FindTextBoxes returns the text boxes under root, in one walk. It
/// recurses only over a tree the tokenizer built.
pub fn find_text_boxes(root: impl Into<Option<Node>>) -> TextBoxes {
    let mut b = TextBoxes::default();
    if let Some(root) = root.into() {
        b.collect(root, None, false);
    }
    b
}

/// unedited_branches returns the branches of mc:AlternateContent in regions
/// (subtrees of one story, outside any paragraph) that no operation changes:
/// those read leaves out (TextBoxes.left), and those whose stored copies
/// read differently from the boxes shown.
pub fn unedited_branches(regions: &[Node]) -> HashSet<Node> {
    let mut b = TextBoxes::default();
    for &r in regions {
        b.visit(r, None, false);
    }
    let differs = b.copies.iter().filter(|c| !c.same()).map(|c| c.branch);
    b.left.iter().map(|l| l.branch).chain(differs).collect()
}

/// is_branch reports whether n is a branch of an mc:AlternateContent.
fn is_branch(n: Node) -> bool {
    is_element(n) && (is_local(n, "Choice") || is_local(n, "Fallback"))
}

/// outer_boxes returns the outermost w:txbxContent elements under n.
fn outer_boxes(n: Node) -> Vec<Node> {
    let mut out = Vec::new();
    n.walk(&mut |c| {
        let found = is_w(c, "txbxContent");
        if found {
            out.push(c);
        }
        !found
    });
    out
}

impl TextBoxes {
    /// collect adds the text boxes under n, whose nearest paragraph is host;
    /// in_run is set inside a run of it.
    fn collect(&mut self, n: Node, host: Option<Node>, in_run: bool) {
        for c in n.elements_seq() {
            self.visit(c, host, in_run);
        }
    }

    /// visit adds the text boxes of c, a child of what collect walks.
    fn visit(&mut self, c: Node, host: Option<Node>, in_run: bool) {
        if c.first_child().is_none() {
            return;
        }
        if is_w(c, "p") {
            self.collect(c, Some(c), false);
        } else if is_w(c, "r") {
            self.collect(c, host, host.is_some());
        } else if is_w(c, "txbxContent") {
            self.list.push(TextBox { content: c, host });
            self.collect(c, None, false);
        } else if !is_local(c, "AlternateContent") {
            self.collect(c, host, in_run);
        } else if let (true, Some(host)) = (in_run, host) {
            self.alternate(c, host);
        } else {
            let shown = alternate_content_branch(c);
            for branch in c.children_seq().filter(|&b| is_branch(b)) {
                if Some(branch) == shown {
                    self.collect(branch, host, false);
                } else if holds(branch, &["p", "r"]) {
                    self.left.push(LeftBranch { branch, host });
                    self.hidden.insert(branch);
                }
            }
        }
    }

    /// alternate adds the text boxes of the mc:AlternateContent ac inside a
    /// run of host: those of its first branch that holds any, and the pairs
    /// with the later branches that do.
    fn alternate(&mut self, ac: Node, host: Node) {
        let mut branches = ac.children_seq().filter(|&b| is_branch(b));
        let pair = self.copies.len();
        let from = self.list.len();
        for br in branches.by_ref() {
            self.collect(br, Some(host), true);
            if self.list.len() > from {
                break;
            }
        }
        let shown: Vec<Node> = self.list[from..]
            .iter()
            .filter(|x| x.host == Some(host)) // not a box inside one of them
            .map(|x| x.content)
            .collect();
        let mut pairs = Vec::new();
        for br in branches {
            let other = outer_boxes(br);
            if other.is_empty() {
                continue;
            }
            self.hidden.insert(br);
            pairs.push(BoxCopy {
                host,
                shown: shown.clone(),
                other,
                branch: br,
            });
        }
        // The first pair stands before those inside its boxes.
        let mut pairs = pairs.into_iter();
        if let Some(first) = pairs.next() {
            self.copies.insert(pair, first);
        }
        self.copies.extend(pairs);
    }

    /// IsCopy reports whether n is a branch of an mc:AlternateContent that
    /// read does not show: its text boxes are stored copies of those read
    /// shows, or it is one of left.
    pub fn is_copy(&self, n: Node) -> bool {
        self.hidden.contains(&n)
    }

    /// ByHost maps each paragraph to the text boxes it holds, in order.
    pub fn by_host(&self) -> HashMap<Node, Vec<Node>> {
        let mut out: HashMap<Node, Vec<Node>> = HashMap::new();
        for x in &self.list {
            if let Some(host) = x.host {
                out.entry(host).or_default().push(x.content);
            }
        }
        out
    }

    /// Paragraphs returns the paragraphs of the boxes read shows, box by box:
    /// one story of its own beside the document's others.
    pub fn paragraphs(&self) -> Vec<Paragraph> {
        self.list
            .iter()
            .flat_map(|x| paragraphs_in(x.content))
            .collect()
    }
}

impl XML {
    /// ShownParagraphs returns every w:p of the part in document order, nested
    /// ones included, but for those of the branches read does not show
    /// (TextBoxes.is_copy).
    pub fn shown_paragraphs(&self) -> Vec<Node> {
        let Some(r) = self.root() else {
            return Vec::new();
        };
        let b = find_text_boxes(r);
        let mut out = Vec::new();
        r.walk(&mut |n| {
            if b.is_copy(n) {
                return false;
            }
            if is_w(n, "p") {
                out.push(n);
            }
            true
        });
        out
    }
}

/// ShownBoxBranch returns the branch of the mc:AlternateContent ac whose
/// text boxes read shows: its first branch that holds one. It is None when
/// none does or ac is not inside a run (its effective branch is then
/// content of the story around it, alternate_content_branch).
pub fn shown_box_branch(ac: Node) -> Option<Node> {
    if !is_local(ac, "AlternateContent") {
        return None;
    }
    let mut in_run = false;
    let mut a = ac.parent()?;
    while !is_w(a, "p") {
        if is_w(a, "txbxContent") {
            return None;
        }
        in_run = in_run || is_w(a, "r");
        a = a.parent()?;
    }
    if !in_run {
        return None;
    }
    ac.children_seq()
        .find(|&br| is_branch(br) && holds(br, &["txbxContent"]))
}

/// holds reports whether an element of the w namespace named one of locals
/// lies under n.
fn holds(n: Node, locals: &[&str]) -> bool {
    let mut found = false;
    n.walk(&mut |c| {
        found = found || locals.iter().any(|l| is_w(c, l));
        !found
    });
    found
}

/// NestedBranch returns the branch of the mc:AlternateContent ac whose
/// nested story a walk of the document enters: the one whose text boxes
/// read shows, else the effective branch.
pub fn nested_branch(ac: Node) -> Option<Node> {
    shown_box_branch(ac).or_else(|| alternate_content_branch(ac))
}

impl BoxCopy {
    /// Same reports whether the stored copy reads as the shown boxes do: as
    /// many boxes, with the same text in each paragraph and the same of it
    /// deleted.
    pub fn same(&self) -> bool {
        self.shown.len() == self.other.len() && box_reads(&self.shown) == box_reads(&self.other)
    }
}

/// box_reads returns, box by box, the text of each paragraph of boxes and
/// of the boxes inside them, its deleted text marked.
fn box_reads(boxes: &[Node]) -> Vec<String> {
    let mut out = Vec::new();
    for &x in boxes {
        let inside = find_text_boxes(x).list;
        for content in std::iter::once(x).chain(inside.iter().map(|b| b.content)) {
            for p in paragraphs_in(content) {
                let mut text = String::new();
                for s in build_segments(p.node) {
                    if s.wrap == RevWrap::WrapDel {
                        text.push('\0');
                    }
                    text.push_str(&s.text);
                }
                out.push(text);
            }
            out.push("\0box".to_string());
        }
    }
    out
}
