use crate::*;
use ooxml_tree::Node;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

/// AffectedMarkup returns, for each requested paragraph address, the agent
/// markup of the body block that renders it in the markup view (for a
/// paragraph in a table cell, the smallest block of the cell holding it:
/// the paragraph, or its list; blockIndex): the
/// "affected" markup edit reports carry (docxdriver's commands/mod.rs
/// affected_markup). One render serves every address; a text box's
/// paragraph has the markup of the smallest block of the box holding it,
/// an address no block lists is found by its rendered id attribute, and
/// an address not rendered at all is absent from the result. A paragraph
/// of a header or footer (StoryParagraphs) has the markup of the header or
/// footer it is in, one of a note the markup of the note's block holding
/// it. Markup that references notes is followed by the asides read
/// writes, cut to those notes (withNotes): what read shows of that
/// address (ruling B43).
///
/// The render emits only what the addresses need: the top-level body
/// blocks that hold their paragraphs (whole lists, as the markup groups
/// them) and the headers and footers that hold their story paragraphs;
/// the rest of the document is laid out, never rendered. A note paragraph,
/// or a document rendered without an equation converter, takes the full
/// render, as does an address whose markup references a note (a
/// filtered render emits no note bodies). The result is
/// AffectedMarkupFull's.
pub fn affected_markup(
    d: &Rc<docx_model::Document>,
    para_ids: &[String],
    opt: &Options,
) -> std::result::Result<BTreeMap<String, String>, gostd::Error> {
    if para_ids.is_empty() {
        return Ok(BTreeMap::new());
    }
    if opt.equation.is_none() {
        // ErrNoEquation depends on every part the full render renders.
        return affected_markup_full(d, para_ids, opt);
    }
    let ids = &d.para_ids().ids;
    let once = &Options {
        stories_once: true, // an address has the markup of its first rendering
        ..opt.clone()
    };
    let r = new_renderer(d, &d.xml, View::Markup, once, Overlay::default(), true);
    let Some(f) = r.affected_filter(ids, para_ids) else {
        return affected_markup_full(d, para_ids, opt);
    };
    let out = r.render_parts(ids, Some(&f));
    if let Some(err) = r.err.take() {
        return Err(err);
    }
    let found = markup_of(&out, para_ids, &block_index(&out, ids), &str::to_string);
    if found.values().any(|m| m.contains(NOTE_REF_ATTR)) {
        return affected_markup_full(d, para_ids, opt);
    }
    Ok(found)
}

/// AffectedMarkupFull is AffectedMarkup from a render of the whole
/// document: the reference the filtered render is tested against.
pub fn affected_markup_full(
    d: &Rc<docx_model::Document>,
    para_ids: &[String],
    opt: &Options,
) -> std::result::Result<BTreeMap<String, String>, gostd::Error> {
    if para_ids.is_empty() {
        return Ok(BTreeMap::new());
    }
    let r = render(d, View::Markup, opt)?;
    Ok(markup_of(
        &r,
        para_ids,
        &block_index(&r, &d.para_ids().ids),
        &agent_form(&load_styles(&d.pkg)),
    ))
}

/// blockSpan is where a paragraph's markup is: body block i, or within
/// it, its inner block j (Block.Inner; None for the block itself), or,
/// with in_box, region i (a text box's block, RegionBox).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct BlockSpan {
    pub(crate) i: usize,
    pub(crate) j: Option<usize>,
    pub(crate) in_box: bool,
}

/// blockIndex maps each body paragraph address to the first body block
/// listing its paragraph and, for a table, to the smallest of the
/// table's inner blocks listing it (a cell's paragraph, or the list it is
/// an item of), so a cell paragraph is reported as read shows it in its
/// cell, not as the whole table.
pub(crate) fn block_index<'a>(
    r: &Rendered,
    ids: &'a HashMap<Node, docx_model::ParaID>,
) -> HashMap<&'a str, BlockSpan> {
    let mut block_of: HashMap<&str, BlockSpan> = HashMap::new();
    for (i, b) in r.blocks.iter().enumerate() {
        for id in b.paragraphs.iter().filter_map(|p| ids.get(p)) {
            block_of.entry(&id.id).or_insert(BlockSpan {
                i,
                ..Default::default()
            });
        }
        for (j, n) in b.inner.iter().enumerate() {
            for id in n.paragraphs.iter().filter_map(|p| ids.get(p)) {
                let Some(at) = block_of.get_mut(id.id.as_str()).filter(|at| at.i == i) else {
                    continue;
                };
                let smaller = |k: usize| n.end - n.start < b.inner[k].end - b.inner[k].start;
                if at.j.is_none_or(smaller) {
                    at.j = Some(j);
                }
            }
        }
    }
    for (i, g) in r.regions.iter().enumerate() {
        if g.kind != RegionKind::RegionBox {
            continue;
        }
        // Another story's paragraphs are found by their id attribute.
        for id in g.paragraphs.iter().filter_map(|p| ids.get(p)) {
            let smaller = |of: &Region| g.end - g.start < of.end - of.start;
            if block_of
                .get(id.id.as_str())
                .is_none_or(|at| at.in_box && smaller(&r.regions[at.i]))
            {
                let at = BlockSpan {
                    i,
                    j: None,
                    in_box: true,
                };
                block_of.insert(&id.id, at);
            }
        }
    }
    block_of
}

impl Renderer {
    /// affectedFilter selects what rendering the paragraphs with addresses
    /// want needs: for a body paragraph the top-level body block holding it
    /// (found through its ancestors, so a text box or table cell paragraph
    /// selects its block), for a header or footer paragraph that part. It
    /// sets the renderer's story addresses. It reports false when an address
    /// is a note paragraph's: the notes need the whole body.
    pub(crate) fn affected_filter(
        &self,
        ids: &HashMap<Node, docx_model::ParaID>,
        want: &[String],
    ) -> Option<RenderFilter<'static>> {
        let mut f = RenderFilter::default();
        let wanted: HashSet<&str> = want.iter().map(String::as_str).collect();
        let story = self.story_paragraphs(ids);
        let mut story_ids = HashMap::with_capacity(story.len());
        let mut in_note = false;
        for p in story {
            if wanted.contains(p.id.as_str()) {
                in_note = in_note || p.part == FOOTNOTES_PART || p.part == ENDNOTES_PART;
                f.chrome.insert(p.part);
            }
            story_ids.insert(p.node, docx_model::ParaID { id: p.id, ord: -1 });
        }
        *self.story.borrow_mut() = Some(Rc::new(story_ids));
        if in_note {
            return None;
        }
        let Some(b) = self.main.body() else {
            return Some(f);
        };
        let top: HashSet<Node> = effective_story_children(b, &["p", "tbl"])
            .into_iter()
            .collect();
        for (&n, id) in ids {
            if wanted.contains(id.id.as_str()) {
                let block =
                    std::iter::successors(Some(n), |a| a.parent()).find(|a| top.contains(a));
                f.blocks.to_mut().extend(block.map(|a| (a, true)));
            }
        }
        Some(f)
    }
}

/// agentForm turns full markup into agent markup (AgentHTML) with the
/// document's style catalog.
pub(crate) fn agent_form(styles: &Styles) -> impl Fn(&str) -> String + use<> {
    let catalog = styles.catalog();
    let def = styles.default_paragraph_style().map(str::to_string);
    move |html| agent_html(html, &catalog, def.as_deref().unwrap_or(""), def.is_some())
}

/// markupOf finds each address's markup in a rendering, through form:
/// agentForm for a full render, the identity for one in agent mode. Each
/// is followed by its notes (withNotes).
pub(crate) fn markup_of(
    r: &Rendered,
    para_ids: &[String],
    block_of: &HashMap<&str, BlockSpan>,
    form: &dyn Fn(&str) -> String,
) -> BTreeMap<String, String> {
    // The first address found in each block, whose markup later ones share.
    let mut rendered: HashMap<BlockSpan, &str> = HashMap::new();
    let mut found: BTreeMap<String, String> = BTreeMap::new();
    let mut notes = new_note_index(r, form);
    for id in para_ids {
        let at = block_of.get(id.as_str()).copied().or_else(|| {
            let needle = format!("id=\"{id}\"");
            let i = r
                .blocks
                .iter()
                .position(|b| r.body[b.start as usize..b.end as usize].contains(&needle))?;
            Some(BlockSpan {
                i,
                ..Default::default()
            })
        });
        let m = match at {
            None => story_markup(r, id, form).map(|m| notes.with_notes(&m)),
            Some(at) => match rendered.get(&at) {
                Some(&first) => found.get(first).cloned(),
                None => {
                    rendered.insert(at, id);
                    let (text, start, end) = if at.in_box {
                        let g = &r.regions[at.i];
                        (&r.html, g.start, g.end)
                    } else {
                        let b = &r.blocks[at.i];
                        match at.j.map(|j| &b.inner[j]) {
                            Some(n) => (&r.body, b.start + n.start, b.start + n.end),
                            None => (&r.body, b.start, b.end),
                        }
                    };
                    Some(notes.with_notes(&form(&text[start as usize..end as usize])))
                }
            },
        };
        found.extend(m.map(|m| (id.clone(), m)));
    }
    found
}

/// storyMarkup is the agent markup of the header or footer whose
/// rendering holds the paragraph with address id, or of the smallest
/// block of a note that does (the paragraph, or the list holding it, in
/// a table's cell too, as for a body paragraph).
pub(crate) fn story_markup(
    r: &Rendered,
    id: &str,
    form: &dyn Fn(&str) -> String,
) -> Option<String> {
    let at = r.html.find(&format!("id=\"{id}\""))? as i64;
    let holds = |g: &&Region| !g.part.is_empty() && g.start <= at && at < g.end;
    let g = r
        .regions
        .iter()
        .filter(holds)
        .min_by_key(|g| g.end - g.start)?;
    Some(form(&r.html[g.start as usize..g.end as usize]))
}

/// AffectedMarkupOf is AffectedMarkup from r, a whole-document agent
/// render of d (RenderAgent, with an equation converter), for a caller
/// that already holds one: nothing is rendered again.
pub fn affected_markup_of(
    r: &Rendered,
    d: &docx_model::Document,
    para_ids: &[String],
) -> BTreeMap<String, String> {
    if para_ids.is_empty() {
        return BTreeMap::new();
    }
    markup_of(
        r,
        para_ids,
        &block_index(r, &d.para_ids().ids),
        &str::to_string,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markup_of_blocks_and_stories() {
        let x = docx_model::parse_xml(b"<a><b/><c/><d/></a>").unwrap();
        let nodes: Vec<Node> = x.root().unwrap().children_seq().collect();
        let address = |i: usize, id: &str| {
            (
                nodes[i],
                docx_model::ParaID {
                    id: id.into(),
                    ord: 0,
                },
            )
        };
        let ids = HashMap::from([address(0, "A"), address(1, "B"), address(2, "C")]);
        let body = "<p id=\"A\"/>\n<table><p id=\"B\"/><p id=\"C\"/><p id=\"T\"/></table>";
        let inner = |start, end, paragraphs| Block {
            start,
            end,
            paragraphs,
            inner: Vec::new(),
        };
        let r = Rendered {
            html: format!("<header><p id=\"H\"/></header>\n{body}"),
            regions: vec![Region {
                end: 28,
                part: "h".into(),
                kind: RegionKind::RegionHeader,
                ..Default::default()
            }],
            body: body.into(),
            blocks: vec![
                inner(0, 11, vec![nodes[0]]),
                Block {
                    start: 12,
                    end: body.len() as i64,
                    paragraphs: vec![nodes[1], nodes[2]],
                    inner: vec![
                        inner(7, 29, vec![nodes[1], nodes[2]]),
                        inner(7, 18, vec![nodes[1]]),
                    ],
                },
            ],
            ..Default::default()
        };
        let want: Vec<String> = ["A", "B", "C", "T", "H", "Z"].map(String::from).into();
        let found = markup_of(&r, &want, &block_index(&r, &ids), &str::to_string);
        assert_eq!(found["A"], "<p id=\"A\"/>");
        assert_eq!(found["B"], "<p id=\"B\"/>");
        assert_eq!(found["C"], "<p id=\"B\"/><p id=\"C\"/>");
        assert_eq!(found["T"], body[12..]);
        assert_eq!(found["H"], "<header><p id=\"H\"/></header>"[..28]);
        assert_eq!(found.len(), 5);
    }
}
