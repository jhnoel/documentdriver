use crate::*;
use ooxml_tree::Node;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// BodyBlocks returns the top-level blocks of d's body as a render lays
/// them out, in order: its paragraphs and tables, looking through content
/// controls, custom XML and the effective branch of alternate content
/// (effectiveStoryChildren), section by section. RenderAgentBlocks takes a
/// set of them.
pub fn body_blocks(d: &docx_model::Document) -> Vec<Node> {
    d.xml.body().map(effective_block_children).unwrap_or_default()
}

/// table_cells returns the cells of table t by row, as a render lays them
/// out (looking through content controls, as body_blocks does).
pub fn table_cells(t: Node) -> Vec<Vec<Node>> {
    effective_story_children(t, &["tr"]).into_iter().map(|row| effective_story_children(row, &["tc"])).collect()
}

/// RenderAgentBlocks is RenderAgent in the markup view that emits only the
/// top-level body blocks in keep (BodyBlocks), a list holding one of them
/// whole (widenToLists), and no header, footer or note body. The rest of
/// the document is laid out, never rendered: what runs across it (list
/// membership and labels, table numbers, revision numbers, note labels,
/// paragraph addresses) is counted as a full render counts it, so every
/// block emitted is byte for byte RenderAgent's. A block it skips is not
/// in Blocks or Regions. The header, footer and note paragraph addresses,
/// which only those stories use, are not looked up. The cells in skip
/// (table_cells) are left out of their tables.
pub fn render_agent_blocks(d: &Rc<docx_model::Document>, opt: &Options, keep: &HashMap<Node, bool>, skip: HashSet<Node>) -> std::result::Result<Rc<Rendered>, gostd::Error> {
    let r = new_renderer(d, &d.xml, View::Markup, opt, Overlay::default(), true);
    r.skip_cells.replace(skip);
    // No header, footer or note is rendered.
    *r.story.borrow_mut() = Some(ParaIDs::default());
    let filter = RenderFilter { blocks: Cow::Borrowed(keep), chrome: HashSet::new() };
    let out = r.render_parts(&d.para_ids().ids, Some(&filter));
    if let Some(err) = r.err.take() {
        return Err(err);
    }
    Ok(Rc::new(out))
}

/// RevisionIDsRepeat reports whether two revision-like elements of d's
/// main document, the headers and footers its sections use or its notes
/// carry the same w:id (idsRepeat): when it is false, the markup shows
/// every revision under its stored id (RevisionNumbers is nil), so a
/// revision's markup depends on nothing outside its own element.
pub fn revision_ids_repeat(d: &docx_model::Document) -> bool {
    let part = &mut |name: &str| d.pkg.part(name);
    let mut parts = vec![d.xml.clone()];
    parts.extend(parts_of(part, &chrome_part_names(&d.pkg, &d.xml)));
    parts.extend(parts_of(part, &[FOOTNOTES_PART, ENDNOTES_PART]));
    ids_repeat(&parts)
}
