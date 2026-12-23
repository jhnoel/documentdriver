//! Text boxes (docx_model::TextBoxes). The markup shows each box a rendered
//! paragraph holds in an <aside data-box> after the story of that
//! paragraph: after the body's last section, or right after the header,
//! footer or note. The paragraph itself shows only the placeholder of the
//! drawing, whose address data-box repeats.

use crate::*;
use ooxml_tree::Node;
use std::collections::{HashMap, HashSet};

/// in_view reports whether view v shows the text box content of paragraph
/// host: whether no tracked deletion (final) or insertion (original) of
/// the paragraph removes the run holding it.
fn in_view(content: Node, host: Node, v: View) -> bool {
    v == View::Markup
        || !std::iter::successors(content.parent(), |a| a.parent())
            .take_while(|&a| a != host)
            .any(|a| {
                v == View::Final && docx_model::is_rev_del(a)
                    || v == View::Original && docx_model::is_rev_ins(a)
            })
}

/// BoxAsides is the markup of a story's text boxes and its blocks, their
/// spans relative to it, a table's inner blocks after it (Block.Inner
/// stays empty).
#[derive(Default)]
pub(crate) struct BoxAsides {
    pub(crate) html: String,
    pub(crate) blocks: Vec<Block>,
}

impl PartCtx {
    /// box_asides renders the text boxes paras hold, those inside a box
    /// after the box holding it: an "\n<aside data-box>" each. A box is
    /// rendered once.
    pub(crate) fn box_asides(&self, paras: &[Node]) -> BoxAsides {
        let mut out = BoxAsides::default();
        if !self.boxes.is_empty() {
            self.add_box_asides(paras, &mut HashSet::new(), &mut out);
        }
        out
    }

    /// add_box_asides is box_asides writing to out, but for the paragraphs
    /// in seen. It recurses into a box's own boxes, only over a tree the
    /// tokenizer built.
    fn add_box_asides(&self, paras: &[Node], seen: &mut HashSet<Node>, out: &mut BoxAsides) {
        for &p in paras {
            let Some(held) = self.boxes.get(&p) else {
                continue;
            };
            if !seen.insert(p) {
                continue;
            }
            let mut index = None;
            for &content in held {
                if !in_view(content, p, self.r.view) {
                    continue;
                }
                let at = self.box_ref(p, content, &mut index);
                put(
                    &mut out.html,
                    &["\n<aside data-box=\"", &escape_attr(&at), "\">"],
                );
                let outer = self.in_box.replace(true);
                let b = self.render_blocks(content);
                self.in_box.set(outer);
                let at = out.html.len() as i64;
                put(&mut out.html, &[&b.html, "</aside>"]);
                let mut inside = Vec::new();
                for blk in b.blocks {
                    let start = at + blk.start;
                    inside.extend(&blk.paragraphs);
                    out.blocks.push(Block {
                        start,
                        end: at + blk.end,
                        paragraphs: blk.paragraphs,
                        inner: Vec::new(),
                    });
                    out.blocks.extend(blk.inner.into_iter().map(|n| Block {
                        start: start + n.start,
                        end: start + n.end,
                        ..n
                    }));
                }
                self.add_box_asides(&inside, seen, out);
            }
        }
    }

    /// box_ref is the address of the placeholder of paragraph p that holds
    /// the text box content; where the placeholder has none (a drawing in
    /// a field), the paragraph's; "" when neither has one.
    fn box_ref(&self, p: Node, content: Node, index: &mut Option<HashMap<Node, i64>>) -> String {
        std::iter::successors(content.parent(), |a| a.parent())
            .take_while(|&a| a != p)
            .find_map(|a| self.placeholder_ref(p, index, a))
            .or_else(|| self.para_ids.get(&p).map(|id| id.id.to_string()))
            .unwrap_or_default()
    }
}

/// box_regions returns the regions of blocks (box_asides), whose markup
/// starts at in the document's, for part and section.
pub(crate) fn box_regions<'a>(
    blocks: &'a [Block],
    at: i64,
    part: &'a str,
    section: i64,
) -> impl Iterator<Item = Region> + 'a {
    blocks.iter().map(move |b| Region {
        kind: RegionKind::RegionBox,
        start: at + b.start,
        end: at + b.end,
        part: part.to_string(),
        section,
        paragraphs: b.paragraphs.clone(),
    })
}

/// TextBoxParagraphs returns the paragraphs of the text boxes read shows
/// for the paragraphs paras of one story in view v, box by box in the
/// order of the markup's asides. held are the boxes by the paragraph
/// holding them (TextBoxes::by_host).
pub fn text_box_paragraphs(paras: &[Node], held: &HashMap<Node, Vec<Node>>, v: View) -> Vec<Node> {
    /// add appends, as deep as the boxes nest.
    fn add(paras: &[Node], held: &HashMap<Node, Vec<Node>>, v: View, out: &mut Vec<Node>) {
        for &p in paras {
            for &content in held.get(&p).into_iter().flatten() {
                if in_view(content, p, v) {
                    let inside: Vec<Node> = docx_model::paragraphs_in(content)
                        .iter()
                        .map(|q| q.node)
                        .collect();
                    out.extend(&inside);
                    add(&inside, held, v, out);
                }
            }
        }
    }
    let mut out = Vec::new();
    if !held.is_empty() {
        add(paras, held, v, &mut out);
    }
    out
}
