//! The stored copies of text boxes (docx_model::BoxCopy). Operations edit
//! the copy read shows. When they are done, BoxCopies::sync writes what
//! changed there into the other copies that read the same before the plan,
//! so both keep one text; a copy that read differently is left as it was,
//! and the result says so (a text_box_copy hazard).

use crate::*;
use docx_model::BoxCopy;
use gostd::{Result, errorf};
use ooxml_tree::{Kind, Node};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// The kind of the hazard of a changed text box whose stored copy reads
/// differently.
const HAZARD_BOX_COPY: &str = "text_box_copy";

/// BoxCopies are the stored copies of a package's text boxes before a
/// plan.
#[derive(Default)]
pub(crate) struct BoxCopies {
    list: Vec<CopyBefore>,
    /// the parts that hold none
    skipped: HashSet<String>,
    /// finds a copy an operation wrote again as new nodes, by the bytes it
    /// had: the index in list
    by_bytes: HashMap<Sum, usize>,
}

/// CopyBefore is one BoxCopy before a plan.
struct CopyBefore {
    pair: BoxCopy,
    /// the copy read as the shown boxes do
    same: bool,
    /// the shown boxes, and the hash of the copy's
    shown: Vec<BoxState>,
    other: Sum,
}

/// BoxState is a text box before a plan: its paragraphs with the hash of
/// each, and the hash of what lies around them.
struct BoxState {
    paras: Vec<Node>,
    sums: Vec<Sum>,
    frame: Sum,
}

/// box_stories returns the parts that hold ws's stories; the main document
/// alone when its relationships cannot be read, which an operation that
/// needs them reports.
fn box_stories(ws: &docx_edit::Workspace) -> Vec<String> {
    ws.story_parts()
        .unwrap_or_else(|_| vec![ws.document_part().to_string()])
}

/// may_hold_copy reports whether part name of ws may hold a stored copy of
/// a text box, from its bytes: only such a part is parsed.
fn may_hold_copy(ws: &docx_edit::Workspace, name: &str) -> bool {
    let Ok(b) = ws.package().part(name).and_then(|part| part.bytes()) else {
        return false;
    };
    let src = String::from_utf8_lossy(&b);
    src.contains("txbxContent") && src.contains("AlternateContent")
}

/// find_box_copies records the stored copies of the text boxes in ws's
/// stories, None when there are none. A part that does not parse has none.
pub(crate) fn find_box_copies(ws: &docx_edit::Workspace) -> Option<BoxCopies> {
    let mut out = BoxCopies::default();
    for name in box_stories(ws) {
        if !may_hold_copy(ws, &name) {
            out.skipped.insert(name);
            continue;
        }
        let Some(root) = ws.tree(&name).ok().and_then(|doc| doc.root()) else {
            continue;
        };
        for pair in docx_model::find_text_boxes(root).copies {
            let other = nodes_sum(&pair.other);
            out.by_bytes.entry(other).or_insert(out.list.len());
            out.list.push(CopyBefore {
                same: pair.same(),
                shown: pair.shown.iter().map(|&s| state_of(s)).collect(),
                other,
                pair,
            });
        }
    }
    (!out.list.is_empty()).then_some(out)
}

/// state_of returns the BoxState of the text box content.
fn state_of(content: Node) -> BoxState {
    let paras: Vec<Node> = docx_model::paragraphs_in(content)
        .into_iter()
        .map(|p| p.node)
        .collect();
    let inside: HashSet<Node> = paras.iter().copied().collect();
    let mut h = ReadHash::new();
    content.walk(&mut |n| {
        if inside.contains(&n) {
            return false;
        }
        if n.kind() == Kind::ElementNode {
            h.write(&n.start_tag());
        } else {
            h.write(n.raw_string().as_bytes());
        }
        true
    });
    BoxState {
        sums: paras.iter().map(|&p| nodes_sum(&[p])).collect(),
        paras,
        frame: h.sum(),
    }
}

/// nodes_sum is the hash of the bytes of nodes, the stored paraIds left
/// out (write_paragraph_bytes).
fn nodes_sum(nodes: &[Node]) -> Sum {
    let mut h = ReadHash::new();
    for &n in nodes {
        write_paragraph_bytes(&mut h, n);
    }
    h.sum()
}

impl BoxCopies {
    /// sync writes what the plan changed in the shown text boxes of ws into
    /// the stored copies that read the same before it, a paragraph at a
    /// time where the box kept its paragraphs. It returns a hazard for each
    /// changed box whose copy read differently and stays as it was.
    pub(crate) fn sync(&self, ws: &docx_edit::Workspace) -> Result<Vec<Hazard>> {
        let known: HashMap<Node, &CopyBefore> =
            self.list.iter().map(|c| (c.pair.other[0], c)).collect();
        let mut hazards = Vec::new();
        for name in box_stories(ws) {
            if self.skipped.contains(&name) {
                continue;
            }
            let Some(root) = ws.tree(&name).ok().and_then(|doc| doc.root()) else {
                continue;
            };
            // Inner boxes first: a box's own change is then in its bytes.
            let mut found = Vec::new();
            for pair in docx_model::find_text_boxes(root).copies.iter().rev() {
                let before = known.get(&pair.other[0]).copied().or_else(|| {
                    let i = self.by_bytes.get(&nodes_sum(&pair.other))?;
                    self.list.get(*i)
                });
                let Some(c) = before.filter(|c| c.changed(pair)) else {
                    continue;
                };
                let left = nodes_sum(&pair.other) == c.other;
                if !c.same && left {
                    found.push(Hazard {
                        kind: HAZARD_BOX_COPY.into(),
                        at: host_address(ws, &name, pair.host),
                        detail: "the text box is stored twice and the copy for older programs read differently before the plan; the plan changed the text read shows and left that copy as it was".into(),
                        ..Hazard::default()
                    });
                } else if c.same && (left || !pair.same()) {
                    c.write(ws.core(), &name, pair)
                        .map_err(|err| errorf!(wrap err; "copy a text box: {err}"))?;
                }
            }
            hazards.extend(found.into_iter().rev());
        }
        Ok(hazards)
    }
}

impl CopyBefore {
    /// changed reports whether pair's shown boxes differ from self's.
    fn changed(&self, pair: &BoxCopy) -> bool {
        pair.shown.len() != self.shown.len()
            || pair.shown.iter().zip(&self.shown).any(|(&s, was)| {
                let now = state_of(s);
                now.frame != was.frame || now.sums != was.sums
            })
    }

    /// write makes pair's stored copy hold what its shown boxes hold.
    fn write(&self, w: &Rc<ooxml_edit::Workspace>, part: &str, pair: &BoxCopy) -> Result<()> {
        if pair.shown.len() != pair.other.len() {
            return Ok(()); // a box went or came: the drawing itself was edited
        }
        let h = w.story(part, "text box copy", pair.host);
        for (i, (&from, &to)) in pair.shown.iter().zip(&pair.other).enumerate() {
            let now = state_of(from);
            let copies = docx_model::paragraphs_in(to);
            let was = self.shown.get(i).filter(|was| {
                pair.shown.len() == self.shown.len()
                    && now.frame == was.frame
                    && now.sums.len() == was.sums.len()
                    && copies.len() == now.paras.len()
            });
            let Some(was) = was else {
                copy_content(&h, to, from)?;
                continue;
            };
            for (j, &p) in now.paras.iter().enumerate() {
                if now.sums[j] != was.sums[j] {
                    copy_content(&h, copies[j].node, p)?;
                }
            }
        }
        Ok(())
    }
}

/// copy_content replaces the content of element to of h's region by copies
/// of from's.
fn copy_content(h: &ooxml_edit::Handle, to: Node, from: Node) -> Result<()> {
    for n in to.elements() {
        h.remove_node(n)?;
    }
    for n in from.elements_seq() {
        let c = h.workspace().copy(n)?;
        // from holds these elements in this order already.
        h.place_unlisted(to, c, &docx_edit::w("txbxContent"))?;
    }
    Ok(())
}

/// host_address is the address of paragraph p of part, or the part's name
/// when it has none.
fn host_address(ws: &docx_edit::Workspace, part: &str, p: Node) -> String {
    if part == ws.document_part()
        && let Some(id) = ws.para_id(p)
    {
        return id.id;
    }
    docx_model::attr(p, "paraId")
        .filter(|v| docx_model::is_stored_para_id(v))
        .map_or_else(|| part.to_string(), |v| v.into_owned())
}
