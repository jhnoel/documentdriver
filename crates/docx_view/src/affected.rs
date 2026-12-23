use crate::*;
use ooxml_tree::Node;
use std::cell::OnceCell;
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
/// of a header, footer or note (StoryParagraphs) has the markup of the
/// smallest block of the story holding it. Markup that references notes is followed by the asides read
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
) -> std::result::Result<Affected, gostd::Error> {
    if para_ids.is_empty() {
        return Ok(Affected::new());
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
) -> std::result::Result<Affected, gostd::Error> {
    if para_ids.is_empty() {
        return Ok(Affected::new());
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

/// Affected is the markup of each paragraph address. Addresses whose
/// markup is one element, as those of a list's items are, share it.
pub type Affected = BTreeMap<String, Rc<str>>;

/// Span is a piece of a rendering: the block of its body or, with a region
/// index, the region of its HTML that markup is cut from.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Span {
    Block(BlockSpan),
    Region(usize),
}

/// markupOf finds each address's markup in a rendering, through form:
/// agentForm for a full render, the identity for one in agent mode. Each
/// is followed by its notes (withNotes). A piece of the rendering is cut
/// once, whatever number of addresses it holds.
pub(crate) fn markup_of(
    r: &Rendered,
    para_ids: &[String],
    block_of: &HashMap<&str, BlockSpan>,
    form: &dyn Fn(&str) -> String,
) -> Affected {
    let mut rendered: HashMap<Span, Rc<str>> = HashMap::new();
    let mut found = Affected::new();
    let mut notes = new_note_index(r, form);
    let (in_body, in_html) = (IdPlaces::default(), IdPlaces::default());
    let stories = OnceCell::new();
    for id in para_ids {
        let block = block_of.get(id.as_str()).copied().or_else(|| {
            let at = in_body.first(&r.body, id)? as i64;
            let i = r.blocks.partition_point(|b| b.end <= at);
            let holds = r.blocks.get(i).is_some_and(|b| b.start <= at);
            holds.then_some(BlockSpan {
                i,
                ..Default::default()
            })
        });
        let span = block.map(Span::Block).or_else(|| {
            let at = in_html.first(&r.html, id)? as i64;
            let stories = stories.get_or_init(|| StoryRegions::new(&r.regions));
            stories.at(at).map(Span::Region)
        });
        let Some(span) = span else { continue };
        let m = rendered.entry(span).or_insert_with(|| {
            let (html, start, end) = match span {
                Span::Region(i)
                | Span::Block(BlockSpan {
                    i, in_box: true, ..
                }) => (&r.html, r.regions[i].start, r.regions[i].end),
                Span::Block(BlockSpan { i, j, .. }) => {
                    let b = &r.blocks[i];
                    let n = j.map(|j| &b.inner[j]);
                    let end = n.map_or(b.end, |n| b.start + n.end);
                    (&r.body, b.start + n.map_or(0, |n| n.start), end)
                }
            };
            let cut = form(&html[start as usize..end as usize]);
            notes.with_notes(&cut).into()
        });
        found.insert(id.clone(), m.clone());
    }
    found
}

/// idPlaces finds where a markup first has an id attribute, its text gone
/// through once, when first asked for.
#[derive(Default)]
struct IdPlaces<'a>(OnceCell<HashMap<&'a str, usize>>);

impl<'a> IdPlaces<'a> {
    /// first returns the offset of the first id="id" in html, which is the
    /// same markup in every call.
    fn first(&self, html: &'a str, id: &str) -> Option<usize> {
        const ID: &str = "id=\"";
        let places = self.0.get_or_init(|| {
            let mut places = HashMap::new();
            for (at, _) in html.match_indices(ID) {
                if let Some((id, _)) = html[at + ID.len()..].split_once('"') {
                    places.entry(id).or_insert(at);
                }
            }
            places
        });
        places.get(id).copied()
    }
}

/// storyRegions finds the smallest region of a story holding an offset of
/// a rendering's HTML. Regions nest or are apart.
struct StoryRegions<'a> {
    regions: &'a [Region],
    /// The regions' indexes by start, outer before inner, each with the
    /// place here of the one around it.
    order: Vec<(usize, Option<usize>)>,
}

impl<'a> StoryRegions<'a> {
    /// Orders regions.
    fn new(regions: &'a [Region]) -> StoryRegions<'a> {
        let mut order: Vec<_> = (0..regions.len())
            .filter(|&i| !regions[i].part.is_empty())
            .map(|i| (i, None))
            .collect();
        order.sort_by_key(|&(i, _)| (regions[i].start, -regions[i].end));
        let mut around: Option<usize> = None;
        for k in 0..order.len() {
            let start = regions[order[k].0].start;
            while let Some((i, outer)) = around.map(|a| order[a])
                && regions[i].end <= start
            {
                around = outer;
            }
            order[k].1 = around;
            around = Some(k);
        }
        StoryRegions { regions, order }
    }

    /// at is the index of the smallest region whose markup holds the offset
    /// at: a header's or footer's, a note's or a text box's block (the
    /// paragraph, or the list holding it, in a table's cell too, as for a
    /// body paragraph), or a header or footer.
    fn at(&self, at: i64) -> Option<usize> {
        let after = self
            .order
            .partition_point(|&(i, _)| self.regions[i].start <= at);
        let mut next = after.checked_sub(1);
        while let Some((i, outer)) = next.map(|k| self.order[k]) {
            if at < self.regions[i].end {
                return Some(i);
            }
            next = outer;
        }
        None
    }
}

/// AffectedMarkupOf is AffectedMarkup from r, a whole-document agent
/// render of d (RenderAgent, with an equation converter), for a caller
/// that already holds one: nothing is rendered again.
pub fn affected_markup_of(r: &Rendered, d: &docx_model::Document, para_ids: &[String]) -> Affected {
    if para_ids.is_empty() {
        return Affected::new();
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
        assert_eq!(&*found["A"], "<p id=\"A\"/>");
        assert_eq!(&*found["B"], "<p id=\"B\"/>");
        assert_eq!(&*found["C"], "<p id=\"B\"/><p id=\"C\"/>");
        assert_eq!(*found["T"], body[12..]);
        assert_eq!(*found["H"], "<header><p id=\"H\"/></header>"[..28]);
        assert_eq!(found.len(), 5);
    }
}
