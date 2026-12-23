use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

/// partCtx is what rendering one part needs (docxdriver's
/// html/ctx.rs RenderCtx): link targets and picture sources from the part's
/// relationships, table handles, list membership and labels as the view
/// counts them, footnote and endnote bodies, and paragraph addresses.
pub(crate) struct PartCtx {
    pub(crate) r: Rc<Renderer>,
    pub(crate) links: HashMap<Node, String>,
    pub(crate) images: BTreeMap<String, String>,
    pub(crate) image_parts: BTreeMap<String, String>,
    pub(crate) tables: HashMap<Node, String>,
    pub(crate) lists: HashMap<Node, docx_model::ListInfo>,
    pub(crate) markers: HashMap<Node, String>,
    pub(crate) notes: Rc<NoteBodies>,
    pub(crate) para_ids: ParaIDs,
    /// storyRefs are the equation and placeholder addresses of a part
    /// whose paragraphs have none (a header, a footer, notes): numbered
    /// across the part, "equation:N" and "opaque:N", built on first use.
    pub(crate) story_refs: OnceCell<HashMap<Node, String>>,
    pub(crate) scope: Option<Node>,
    /// boxes are the text boxes read shows, by the paragraph holding them.
    pub(crate) boxes: HashMap<Node, Vec<Node>>,
    /// in_box is set while a text box renders: its tables show no address,
    /// as the table operations do not take them.
    pub(crate) in_box: Cell<bool>,
    /// sink collects what agent markup written for the part holds
    /// (agent mode only).
    pub(crate) sink: Rc<Sink>,
    /// runBuf is commonRunCSS's scratch list of run formatting, reused
    /// from paragraph to paragraph.
    pub(crate) run_buf: RefCell<Vec<FmtState>>,
}

impl Renderer {
    /// newPartCtx builds the context of part, whose parsed XML is x. Only the
    /// main document part has paragraph addresses; the caller sets them.
    pub(crate) fn new_part_ctx(self: &Rc<Self>, x: &docx_model::XML, part: &str) -> PartCtx {
        let scope = x.body().or_else(|| x.root());
        let mv = self.view.model();
        let (images, image_parts) = image_sources_(&self.pkg, part);
        let mut lists = self.numbering.list_info(scope, mv);
        let mut markers = self.numbering.list_markers(scope, mv);
        let boxes = docx_model::find_text_boxes(scope);
        if !boxes.list.is_empty() {
            // The text boxes of a part count their lists as one story.
            let paras = boxes.paragraphs();
            lists.extend(self.numbering.info_of(&paras, mv));
            markers.extend(self.numbering.markers_of(&paras, mv));
        }
        PartCtx {
            r: self.clone(),
            links: link_targets(&self.pkg, part, scope),
            images,
            image_parts,
            tables: table_positions(x),
            lists,
            markers,
            notes: Rc::default(),
            para_ids: ParaIDs::default(),
            story_refs: OnceCell::new(),
            scope,
            boxes: boxes.by_host(),
            in_box: Cell::new(false),
            sink: new_sink(),
            run_buf: RefCell::default(),
        }
    }
}

impl PartCtx {
    /// noteDOMID is the page-scoped element id of a note body.
    pub(crate) fn note_domid(&self, kind: &str, id: &str) -> String {
        format!("docx-{}-{kind}-{id}", self.r.note_scope)
    }
}

/// noteScope returns the first 24 hex characters of source for scoping note ids.
pub(crate) fn note_scope(source: [u8; 32]) -> String {
    gostd::hex::encode_to_string(&source[..12])
}

/// linkTargets maps every w:hyperlink under scope to its href: the target
/// of its relationship (r:id) followed by "#" and its w:anchor when it has
/// one (Word keeps a link's fragment in w:anchor), "#anchor" for an
/// internal link, else "".
pub(crate) fn link_targets(
    pkg: &docx_model::Package,
    part: &str,
    scope: impl Into<Option<Node>>,
) -> HashMap<Node, String> {
    let mut links = HashMap::new();
    let Some(scope) = scope.into() else {
        return links;
    };
    let rels: BTreeMap<String, String> = pkg
        .rels(part)
        .iter()
        .filter(|r| r.has_id && r.has_target)
        .map(|r| (r.id.clone(), r.target.clone()))
        .collect();
    scope.walk(&mut |n| {
        if n != scope && docx_model::is_w(n, "hyperlink") {
            links.insert(n, hyperlink_href(n, &rels));
        }
        true
    });
    links
}

/// HyperlinkHref is the href read shows for hyperlink n given its part's
/// relationship targets by id: the target of its relationship (r:id)
/// followed by "#" and its w:anchor when it has one, "#anchor" for an
/// internal link, else "".
pub fn hyperlink_href(n: impl Into<Option<Node>>, rels: &BTreeMap<String, String>) -> String {
    let n = n.into();
    let anchor = docx_model::attr(n, "anchor");
    if let Some(id) = docx_model::attr(n, "id") {
        let href = rels.get(&*id).map_or("", |t| t.as_str());
        return match anchor {
            Some(a) if !a.is_empty() && !href.is_empty() => format!("{href}#{a}"),
            _ => href.to_string(),
        };
    }
    anchor.map(|a| format!("#{a}")).unwrap_or_default()
}

/// TablePositions maps every body table, its direct rows and their direct
/// cells to their handles: "table:T", "table:T/row:R",
/// "table:T/row:R/cell:C" (tables in document order, nested ones included).
pub fn table_positions(x: &docx_model::XML) -> HashMap<Node, String> {
    let mut out = HashMap::new();
    for (ti, t) in tables(x).into_iter().enumerate() {
        let at = handle("", "table:", ti);
        for (ri, row) in children_w(t, "tr").into_iter().enumerate() {
            let ra = handle(&at, "/row:", ri);
            for (ci, cell) in children_w(row, "tc").into_iter().enumerate() {
                out.insert(cell, handle(&ra, "/cell:", ci));
            }
            out.insert(row, ra);
        }
        out.insert(t, at);
    }
    out
}

/// handle is outer, kind and the 1-based number of the i-th thing in it.
fn handle(outer: &str, kind: &str, i: usize) -> String {
    let mut s = String::with_capacity(outer.len() + kind.len() + 6);
    put(&mut s, &[outer, kind]);
    gostd::strconv::push_uint(&mut s, i as u64 + 1);
    s
}

/// Tables returns every w:tbl in the body, in document order, nested
/// tables included.
pub fn tables(x: &docx_model::XML) -> Vec<Node> {
    let Some(b) = x.body() else { return Vec::new() };
    docx_model::descendants(b, &mut |n| docx_model::is_w(n, "tbl"))
}

/// TableShown reports whether read's markup shows body table t: whether
/// the block render reaches it from the body (effectiveStoryChildren)
/// through the cells of the tables that hold it. One inside a paragraph
/// (a text box, whose table the markup shows without addresses), in an
/// unchosen branch of alternate content or under an element the render
/// does not descend into is not shown.
pub fn table_shown(t: Node) -> bool {
    let mut c = t;
    while let Some(n) = c.parent() {
        if docx_model::is_w(n, "body") {
            return true;
        }
        let passes = ["tc", "tr", "tbl", "sdtContent", "customXml"]
            .iter()
            .any(|l| docx_model::is_w(n, l))
            || docx_model::is_local(n, "AlternateContent");
        if !passes {
            let shown = if docx_model::is_w(n, "sdt") {
                docx_model::child_w(n, "sdtContent") == Some(c)
            } else if docx_model::is_local(n, "Choice") || docx_model::is_local(n, "Fallback") {
                docx_model::alternate_content_branch(n.parent()) == Some(n)
            } else {
                false
            };
            if !shown {
                return false;
            }
        }
        c = n;
    }
    false
}

/// childrenW returns n's element children that are IsW local.
pub(crate) fn children_w(n: Node, local: &str) -> Vec<Node> {
    n.children_seq()
        .filter(|&c| docx_model::is_w(c, local))
        .collect()
}

impl PartCtx {
    /// placeholder_ref is the address of the placeholder of paragraph para
    /// whose key is n (Emitter::placeholder_ref). index are para's
    /// placeholders by key, 1-based, computed on first use.
    pub(crate) fn placeholder_ref(
        &self,
        para: Node,
        index: &mut Option<HashMap<Node, i64>>,
        n: Node,
    ) -> Option<String> {
        let Some(id) = self.para_ids.get(&para) else {
            return self.story_ref(n).map(|r| r.to_string());
        };
        let index = index.get_or_insert_with(|| {
            docx_model::placeholders(para)
                .0
                .iter()
                .zip(1..)
                .filter_map(|(x, i)| Some((x.key?, i)))
                .collect()
        });
        Some(format!("{}/opaque:{}", id.id, index.get(&n)?))
    }

    /// storyRef returns the story-wide address of an equation element or a
    /// placeholder's key in a part without paragraph addresses.
    pub(crate) fn story_ref(&self, n: Node) -> Option<&str> {
        let refs = self.story_refs.get_or_init(|| {
            let mut refs = HashMap::new();
            let Some(scope) = self.scope else { return refs };
            let (mut eq, mut ph) = (0, 0);
            for p in docx_model::descendants(scope, &mut |n| docx_model::is_w(n, "p")) {
                for e in docx_model::current_equations(p) {
                    eq += 1;
                    refs.insert(e, format!("equation:{eq}"));
                }
                for x in docx_model::placeholders(p).0 {
                    ph += 1;
                    if let Some(key) = x.key {
                        refs.insert(key, format!("opaque:{ph}"));
                    }
                }
            }
            refs
        });
        refs.get(&n).map(|r| r.as_str())
    }
}
