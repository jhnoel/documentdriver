use crate::*;
use gostd::strings::bytes::each_special;
use gostd::strings::push;
use ooxml_tree::Node;
use std::borrow::Cow;

/// maxListDepth bounds the nesting of rendered HTML lists. Word lists have
/// nine levels; a deeper run of ever-increasing levels renders its deeper
/// items inline at the limit instead of recursing further.
pub(crate) const MAX_LIST_DEPTH: usize = 256;

/// itoa returns i in decimal.
pub(crate) fn itoa(i: i64) -> String {
    i.to_string()
}

/// put appends parts to out, in order.
pub(crate) fn put(out: &mut String, parts: &[&str]) {
    for p in parts {
        push(out, p);
    }
}

/// escape escapes the characters of s that reference gives a character
/// reference for, all of them ASCII.
#[inline]
fn escape(s: &str, reference: impl Fn(u8) -> Option<&'static str>) -> Cow<'_, str> {
    let mut out = String::new();
    let mut from = 0;
    each_special(
        s.as_bytes(),
        |c| reference(c).is_some(),
        |i, c| {
            if out.is_empty() {
                out.reserve(s.len() + 16);
            }
            put(&mut out, &[&s[from..i], reference(c).unwrap_or_default()]);
            from = i + 1;
        },
    );
    if from == 0 {
        return Cow::Borrowed(s);
    }
    out.push_str(&s[from..]);
    Cow::Owned(out)
}

/// escapeText escapes &, < and > (docxdriver's escape_text).
pub(crate) fn escape_text(s: &str) -> Cow<'_, str> {
    escape(s, |c| match c {
        b'&' => Some("&amp;"),
        b'<' => Some("&lt;"),
        b'>' => Some("&gt;"),
        _ => None,
    })
}

/// escapeAttr also escapes '"' (docxdriver's escape_attr).
pub(crate) fn escape_attr(s: &str) -> Cow<'_, str> {
    escape(s, |c| match c {
        b'&' => Some("&amp;"),
        b'<' => Some("&lt;"),
        b'>' => Some("&gt;"),
        b'"' => Some("&quot;"),
        _ => None,
    })
}

/// body is rendered block content: the blocks joined by newlines and their
/// spans. A filtered render (blockFilter) leaves the blocks it skips
/// empty: skipped[i] is set and the block spans no HTML (groupLists then
/// leaves it out).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct Body {
    pub(crate) html: String,
    pub(crate) blocks: Vec<Block>,
    pub(crate) skipped: Vec<bool>,
    /// nums are, in agent mode, the span of each block's data-number
    /// attribute relative to the block, or None (renderParagraphGroup).
    pub(crate) nums: Vec<Option<(usize, usize)>>,
}

/// blockFilter selects the top-level body blocks a render emits: the
/// effective block children (a w:p or w:tbl) it holds. A nil filter emits
/// every block. A skipped block still counts as rendered for the state
/// that runs across the document (the data-table numbering, paragraph
/// grouping and list grouping), so every block emitted is byte for byte
/// what an unfiltered render gives; a list holding a selected block is
/// emitted whole.
pub(crate) type BlockFilter = std::collections::HashMap<Node, bool>;

/// effectiveStoryChildren returns container's children named one of names,
/// looking through content controls, custom XML and alternate content (its
/// effective branch), but never into paragraphs, tables or properties. It
/// recurses only over a tree the tokenizer built.
pub(crate) fn effective_story_children(container: Node, names: &[&str]) -> Vec<Node> {
    fn collect(n: Node, names: &[&str], out: &mut Vec<Node>) {
        for c in n.children_seq() {
            if is_any_w(c, names) {
                out.push(c);
            } else if docx_model::is_local(c, "AlternateContent") {
                if let Some(b) = docx_model::alternate_content_branch(c) {
                    collect(b, names, out);
                }
            } else if docx_model::is_w(c, "sdt") {
                if let Some(sc) = docx_model::child_w(c, "sdtContent") {
                    collect(sc, names, out);
                }
            } else if docx_model::is_w(c, "sdtContent") || docx_model::is_w(c, "customXml") {
                collect(c, names, out);
            }
        }
    }
    let mut out = Vec::new();
    collect(container, names, &mut out);
    out
}

/// isAnyW reports whether n is a W element named one of names.
pub(crate) fn is_any_w(n: impl Into<Option<Node>>, names: &[&str]) -> bool {
    let n = n.into();
    names.iter().any(|name| docx_model::is_w(n, name))
}

/// TableRows returns the rows of table t read shows, those inside content
/// controls and custom XML included.
pub fn table_rows(t: Node) -> Vec<Node> {
    effective_story_children(t, &["tr"])
}

/// RowCells returns the cells of row tr read shows, those inside content
/// controls and custom XML included.
pub fn row_cells(tr: Node) -> Vec<Node> {
    effective_story_children(tr, &["tc"])
}

/// effectiveBlockChildren returns container's paragraph and table block children.
pub(crate) fn effective_block_children(container: Node) -> Vec<Node> {
    effective_story_children(container, &["p", "tbl"])
}

impl PartCtx {
    /// renderBlocks renders the block children of a container (a body, header,
    /// footer, note or cell).
    pub(crate) fn render_blocks(&self, container: Node) -> Body {
        self.render_block_list(&effective_block_children(container), None)
    }

    /// renderBlockList renders body blocks in order. tableN, when not nil,
    /// numbers top-level tables document-wide (data-table).
    pub(crate) fn render_block_list(&self, children: &[Node], table_n: Option<&mut i64>) -> Body {
        self.render_filtered(children, table_n, None)
    }
}

/// blockItem is one block of a block list before it renders: a table or
/// a paragraph group, its data-table number, and whether it is emitted.
pub(crate) struct BlockItem<'a> {
    /// the paragraph group; empty for a table
    pub(crate) nodes: &'a [Node],
    pub(crate) table: Option<Node>,
    pub(crate) number: i64,
    pub(crate) emit: bool,
}

impl PartCtx {
    /// renderFiltered renders the body blocks of children that keep passes
    /// (all of them when keep is nil), and an empty, skipped block for each
    /// other one. It lays the blocks out first, numbering tables and grouping
    /// paragraphs as a full render does, widens the selection to whole lists,
    /// then renders what is selected.
    pub(crate) fn render_filtered(
        &self,
        children: &[Node],
        mut table_n: Option<&mut i64>,
        keep: Option<&BlockFilter>,
    ) -> Body {
        let v = self.r.view;
        let kept = |n: &Node| keep.is_none_or(|k| k.get(n) == Some(&true));
        let mut items = Vec::with_capacity(children.len());
        let mut i = 0;
        while i < children.len() {
            let n = children[i];
            let (kind, size) = block_step(children, i, v);
            match kind {
                BlockKind::Settled => {
                    if let Some(t) = table_n.as_deref_mut() {
                        *t += 1;
                    }
                }
                BlockKind::Table => {
                    let mut it = BlockItem {
                        nodes: &[],
                        table: Some(n),
                        number: 0,
                        emit: kept(&n),
                    };
                    if let Some(t) = table_n.as_deref_mut() {
                        it.number = *t;
                        *t += 1;
                    }
                    items.push(it);
                }
                BlockKind::Vanished => {}
                BlockKind::Group => {
                    let group = &children[i..i + size];
                    items.push(BlockItem {
                        nodes: group,
                        table: None,
                        number: 0,
                        emit: group.iter().any(kept),
                    });
                }
            }
            i += size;
        }
        if keep.is_some() {
            self.widen_to_lists(&mut items);
        }
        let mut html = String::with_capacity(128 * items.len().min(64));
        let mut blocks = Vec::with_capacity(items.len());
        let mut skipped = Vec::new();
        let mut nums = Vec::new();
        for it in &items {
            let mut paras = Vec::new();
            let mut inner = Vec::new();
            let mut num = None;
            if !html.is_empty() {
                html.push('\n');
            }
            let start = html.len();
            if let Some(table) = it.table {
                if it.emit {
                    let mut number = it.number;
                    let n = table_n.is_some().then_some(&mut number);
                    self.render_table(table, &mut html, &mut paras, n, &mut inner);
                }
            } else {
                paras = it.nodes.to_vec();
                if it.emit {
                    num = self
                        .render_paragraph_group(it.nodes, &mut html)
                        .map(|(ns, ne)| (ns - start, ne - start));
                }
            }
            blocks.push(Block {
                start: start as i64,
                end: html.len() as i64,
                paragraphs: paras,
                inner,
            });
            if keep.is_some() {
                skipped.push(!it.emit);
            }
            if self.r.agent {
                nums.push(num);
            }
        }
        self.group_lists(Body {
            html,
            blocks,
            skipped,
            nums,
        })
    }
}

/// blockKind is what a block of a block list is in a view (blockStep).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i64)]
pub(crate) enum BlockKind {
    #[default]
    /// Settled is a table the view removes whole.
    Settled = 0,
    /// Table is a table read shows.
    Table = 1,
    /// Vanished is a paragraph the original view drops (a rejected
    /// insertion of a whole paragraph).
    Vanished = 2,
    /// Group is a run of paragraphs read shows as one, under the
    /// address of the last: every paragraph but the last has a paragraph
    /// mark the view removes (breakHidden), so it joins the next.
    Group = 3,
}

/// blockStep classifies children[i] in view v as read lays a block list
/// out (renderFiltered) and returns how many children the block spans.
/// It is the one rule for which paragraphs of an unsettled block list
/// read shows with their own address (Visibility uses it too).
pub(crate) fn block_step(children: &[Node], i: usize, v: View) -> (BlockKind, usize) {
    let n = children[i];
    if docx_model::is_w(n, "tbl") {
        if v != View::Markup && table_settled_away(n, v) {
            return (BlockKind::Settled, 1);
        }
        return (BlockKind::Table, 1);
    }
    if v == View::Original && docx_model::rejected_insertion_vanishes(n) {
        return (BlockKind::Vanished, 1);
    }
    let mut size = 1;
    while v != View::Markup
        && break_hidden(children[i + size - 1], v)
        && i + size < children.len()
        && docx_model::is_w(children[i + size], "p")
    {
        size += 1;
    }
    (BlockKind::Group, size)
}

impl PartCtx {
    /// widenToLists selects every block of a run of numbered paragraph blocks
    /// (the lists groupLists builds) when it selects one of them.
    pub(crate) fn widen_to_lists(&self, items: &mut [BlockItem<'_>]) {
        let is_list = |it: &BlockItem| {
            it.table.is_none() && it.nodes.last().is_some_and(|p| self.lists.contains_key(p))
        };
        let mut i = 0;
        while i < items.len() {
            if !is_list(&items[i]) {
                i += 1;
                continue;
            }
            let begin = i;
            let mut emit = false;
            while i < items.len() && is_list(&items[i]) {
                emit = emit || items[i].emit;
                i += 1;
            }
            if emit {
                for it in &mut items[begin..i] {
                    it.emit = true;
                }
            }
        }
    }
}

/// spanOf returns the HTML of block b of a body whose HTML is html.
fn span_of<'a>(html: &'a str, b: &Block) -> &'a str {
    &html[b.start as usize..b.end as usize]
}

/// lead returns a block's last paragraph, or nil when it has none.
pub(crate) fn lead(b: &Block) -> Option<Node> {
    b.paragraphs.last().copied()
}

impl PartCtx {
    /// info returns the list membership of a block's last paragraph.
    fn info(&self, b: &Block) -> Option<&docx_model::ListInfo> {
        self.lists.get(&lead(b)?)
    }

    /// listBlock reports whether a block is a numbered paragraph block.
    pub(crate) fn list_block(&self, in_: &Body, b: &Block) -> bool {
        lead(b).is_some_and(|l| self.lists.contains_key(&l))
            && !span_of(&in_.html, b).starts_with("<table")
    }

    /// groupLists groups runs of numbered paragraph blocks into nested HTML
    /// lists; a list is one block carrying every paragraph inside it. A
    /// block (or list) a filtered render skips (body.skipped) spans no HTML
    /// and is left out of the result, so the result's blocks are the ones
    /// emitted.
    pub(crate) fn group_lists(&self, mut in_: Body) -> Body {
        let mut html = String::with_capacity(in_.html.len());
        let mut blocks = Vec::with_capacity(in_.blocks.len());
        let mut i = 0;
        while i < in_.blocks.len() {
            let skip = in_.skipped.get(i) == Some(&true);
            let list = self.list_block(&in_, &in_.blocks[i]);
            if skip {
                i += 1;
                while list && i < in_.blocks.len() && self.list_block(&in_, &in_.blocks[i]) {
                    i += 1;
                }
                continue;
            }
            if !html.is_empty() {
                html.push('\n');
            }
            let start = html.len();
            let mut paragraphs = Vec::new();
            let mut inner = Vec::new();
            if list {
                let begin = i;
                while i < in_.blocks.len() && self.list_block(&in_, &in_.blocks[i]) {
                    i += 1;
                }
                let mut cursor = begin;
                while cursor < i {
                    let level = self.info(&in_.blocks[cursor]).map_or(0, |l| l.level);
                    self.render_list(&in_, &mut cursor, i, level, &mut html, 0);
                }
                for b in &mut in_.blocks[begin..i] {
                    paragraphs.append(&mut b.paragraphs);
                }
            } else {
                html.push_str(span_of(&in_.html, &in_.blocks[i]));
                paragraphs = std::mem::take(&mut in_.blocks[i].paragraphs);
                inner = std::mem::take(&mut in_.blocks[i].inner);
                i += 1;
            }
            blocks.push(Block {
                start: start as i64,
                end: html.len() as i64,
                paragraphs,
                inner,
            });
        }
        Body {
            html,
            blocks,
            ..Body::default()
        }
    }

    /// renderList writes the list at level starting at cursor into out, advancing cursor.
    pub(crate) fn render_list(
        &self,
        in_: &Body,
        cursor: &mut usize,
        end: usize,
        level: u32,
        out: &mut String,
        depth: usize,
    ) {
        let Some(first) = self.info(&in_.blocks[*cursor]) else {
            // groupLists gives only numbered blocks.
            *cursor += 1;
            return;
        };
        let tag = if first.format == "bullet" { "ul" } else { "ol" };
        let kind = match first.format.as_str() {
            "lowerLetter" => "a",
            "upperLetter" => "A",
            "lowerRoman" => "i",
            "upperRoman" => "I",
            _ => "1",
        };
        put(
            out,
            &[
                "<",
                tag,
                " data-list=\"",
                &escape_attr(&first.id),
                "\" data-level=\"",
                &level.saturating_add(1).to_string(),
                "\"",
            ],
        );
        if tag == "ol" {
            put(
                out,
                &[
                    " start=\"",
                    &first.value.to_string(),
                    "\" type=\"",
                    kind,
                    "\"",
                ],
            );
            if kind == "1" && first.format != "decimal" {
                put(out, &[" data-format=\"", &escape_attr(&first.format), "\""]);
            }
        }
        if first.has_level_text {
            // The level's number text as stored (ruling B18): a fact create
            // and a new list take; the item markers are derived from it.
            put(
                out,
                &[" data-level-text=\"", &escape_attr(&first.level_text), "\""],
            );
        }
        out.push('>');
        while *cursor < end {
            let b = &in_.blocks[*cursor];
            let Some(info) = self
                .info(b)
                .filter(|info| info.level == level && info.id == first.id)
            else {
                break;
            };
            let marker = lead(b).and_then(|l| self.markers.get(&l));
            if info.marker_unknown() || marker.is_some_and(|m| m.is_empty()) {
                // A level text no source says how Word numbers (ruling B26)
                // or a label that is not built (docx_model's list_markers):
                // the marker is left out, not guessed.
                out.push_str("<li>");
            } else {
                let marker = marker.map_or("", |m| m.as_str());
                put(out, &["<li data-marker=\"", &escape_attr(marker), "\">"]);
            }
            let item = span_of(&in_.html, b);
            match in_.nums.get(*cursor) {
                // The number repeats the item's marker: agent markup drops it.
                Some(&Some((ns, ne))) => put(out, &[&item[..ns], &item[ne..]]),
                _ => out.push_str(item),
            }
            *cursor += 1;
            while *cursor < end {
                let nb = &in_.blocks[*cursor];
                let Some(next) = self.info(nb) else { break };
                if next.continuation && next.level == level && next.id == first.id {
                    out.push_str(span_of(&in_.html, nb));
                    *cursor += 1;
                    continue;
                }
                if next.level <= level {
                    break;
                }
                if depth >= MAX_LIST_DEPTH {
                    out.push_str(span_of(&in_.html, nb));
                    *cursor += 1;
                    continue;
                }
                self.render_list(in_, cursor, end, next.level, out, depth + 1);
            }
            out.push_str("</li>");
        }
        put(out, &["</", tag, ">"]);
    }
}

/// breakHidden reports whether the paragraph's terminating break is hidden
/// in view v: an inserted break from the original, a deleted one from the
/// final.
pub(crate) fn break_hidden(p: Node, v: View) -> bool {
    match v {
        View::Final => docx_model::paragraph_mark_del(p).is_some(),
        View::Original => docx_model::paragraph_mark_ins(p).is_some(),
        View::Markup => false,
    }
}

/// paragraphTag is h1..h6 for the styles Heading1..Heading6, else p.
pub(crate) fn paragraph_tag(p: Node, original: bool) -> &'static str {
    let style = docx_model::property_bag(p, "pPr", original)
        .and_then(|ppr| docx_model::child_w(ppr, "pStyle"))
        .and_then(|ps| docx_model::attr(ps, "val"));
    match style
        .as_deref()
        .and_then(|s| s.strip_prefix("Heading"))
        .and_then(docx_model::parse_u32)
    {
        Some(1) => "h1",
        Some(2) => "h2",
        Some(3) => "h3",
        Some(4) => "h4",
        Some(5) => "h5",
        Some(6) => "h6",
        _ => "p",
    }
}

impl PartCtx {
    /// renderParagraphGroup writes a paragraph group. In agent mode it
    /// returns the span of the data-number attribute of a p element in out,
    /// which a list item drops (AgentHTML), else None.
    pub(crate) fn render_paragraph_group(
        &self,
        group: &[Node],
        out: &mut String,
    ) -> Option<(usize, usize)> {
        let r = &*self.r;
        let (v, agent, styles) = (r.view, r.agent, &*r.styles);
        let original = v == View::Original;
        let &ld = group.last()?;
        let tag = paragraph_tag(ld, original);
        put(out, &["<", tag]);
        if let Some(id) = self.para_ids.get(&ld) {
            put(out, &[" id=\"", &escape_attr(&id.id), "\""]);
            // Another story's paragraph has no body position.
            if id.ord >= 0 {
                if agent {
                    self.sink.omitted.set(true);
                } else {
                    put(out, &[" data-ord=\"", &id.ord.to_string(), "\""]);
                }
            }
        }
        let style = styles.paragraph_style(ld, original);
        let has_class = style.is_some();
        let class = style.as_deref().unwrap_or_default();
        if has_class {
            if agent && styles.has_def && class == styles.def {
                self.sink.omitted.set(true);
            } else {
                put(out, &[" data-style=\"", &escape_attr(class), "\""]);
                if agent {
                    self.name_class(class);
                }
            }
        }
        let mut num = None;
        if let Some(m) = self.markers.get(&ld).filter(|m| !m.is_empty()) {
            let start = out.len();
            put(out, &[" data-number=\"", &escape_attr(m), "\""]);
            if agent && tag == "p" {
                num = Some((start, out.len()));
            }
        }
        if v == View::Markup {
            if let Some(m) = docx_model::paragraph_mark_ins(ld) {
                put(out, &[" data-break-ins=\"", &r.number(m), "\""]);
            }
            if let Some(m) = docx_model::paragraph_mark_del(ld) {
                put(out, &[" data-break-del=\"", &r.number(m), "\""]);
            }
        }
        let direct = group.len() == 1 && has_class && styles.nodes.contains_key(class);
        let mut inherited = self.common_run_css(group, direct);
        let (mut decls, chars) = styles.paragraph_decls(ld, original);
        if !chars.is_empty() {
            put(out, &[" data-indent-chars=\"", &escape_attr(&chars), "\""]);
        }
        if direct {
            styles.defaults(true, &mut decls);
            styles.apply_chain(class, true, true, &mut decls);
            // CSS equal to the catalog would disappear in agentStyle. Keep
            // those direct overrides inline even when every run has them.
            inherited.keep_distinct(&decls);
        }
        inherited.declare(&mut decls);
        let css = css_string(&decls);
        if !css.is_empty() {
            if agent {
                out.push_str(&self.agent_style(&css, &decls, class, has_class));
            } else {
                put(out, &[" style=\"", &escape_attr(&css), "\""]);
            }
        }
        out.push('>');
        let several = group.len() > 1;
        let mut e = Emitter {
            direct,
            out,
            c: self,
            view: v,
            inherited,
            ins: Wrapper::default(),
            del: Wrapper::default(),
            fmt: FmtState::default(),
            pending: Pending::default(),
            neutral_open: false,
            field_instr: field_instructions(group, v),
            field_depth: 0,
            field_active: String::new(),
            para: None,
            eq_index: None,
            ph_index: None,
        };
        for &p in group {
            if several {
                if let Some(id) = self.para_ids.get(&p) {
                    put(
                        e.out,
                        &["<span data-paragraph=\"", &escape_attr(&id.id), "\">"],
                    );
                }
                if e.field_depth > 0 {
                    put(
                        e.out,
                        &[
                            "<span",
                            &self.field_attr(&e.field_active, Some(p)),
                            self.editable(),
                            ">",
                        ],
                    );
                }
            }
            (e.para, e.eq_index, e.ph_index) = (Some(p), None, None);
            e.content(p, None, None);
            if several {
                e.finish();
                if e.field_depth > 0 {
                    e.out.push_str("</span>");
                }
                e.out.push_str("</span>");
            }
        }
        e.finish();
        if e.field_depth > 0 && !several {
            e.out.push_str("</span>");
        }
        put(out, &["</", tag, ">"]);
        num
    }

    /// nameClass records that the agent markup names style id.
    pub(crate) fn name_class(&self, id: &str) {
        if let Some(dec) = self.r.decoded(id) {
            self.sink
                .classes
                .borrow_mut()
                .insert(dec.into_owned(), true);
        }
    }

    /// editable is a field's contenteditable attribute, which agent markup
    /// leaves out.
    pub(crate) fn editable(&self) -> &'static str {
        if self.r.agent {
            self.sink.omitted.set(true);
            return "";
        }
        " contenteditable=\"false\""
    }

    /// commonRunCSS is the inheritable run formatting every run of the group
    /// that holds content shares (runHoldsContent: a run with none, or one the
    /// view hides (hiddenIn), counts for nothing), which the paragraph carries
    /// so its bare text inherits it. A run or
    /// hyperlink counts for the paragraph it is nearest to: one walk per
    /// paragraph that does not descend into a nested paragraph (a text box's)
    /// collects the paragraph's runs and whether it has a hyperlink.
    pub(crate) fn common_run_css(&self, group: &[Node], direct: bool) -> InheritFmt {
        let (view, styles) = (self.r.view, &*self.r.styles);
        let mut has_link = false;
        let mut runs = self.run_buf.take();
        for &p in group {
            p.walk(&mut |n| {
                if n == p {
                    return true;
                }
                if docx_model::is_w(n, "p") || hidden_in(n, view) {
                    return false;
                }
                if docx_model::is_w(n, "hyperlink") {
                    has_link = true;
                } else if docx_model::is_w(n, "r") && run_holds_content(n) {
                    runs.push(styles.project_run(n, view == View::Original, direct));
                }
                true
            });
        }
        let mut common = InheritFmt::default();
        if let Some((first, rest)) = runs.split_first() {
            common = styles.hoistable(first, has_link);
            for f in rest {
                common.intersect(&styles.hoistable(f, has_link));
            }
        }
        runs.clear();
        self.run_buf.replace(runs);
        common
    }
}

/// cellInfo is a cell's span facts from its w:tcPr.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct CellInfo {
    pub(crate) node: Node,
    pub(crate) grid_start: u32,
    pub(crate) colspan: u32,
    pub(crate) restart: bool,
    pub(crate) cont: bool,
}

/// cellInfos returns row's cells with grid column, span and vertical-merge facts.
pub(crate) fn cell_infos(row: Node) -> Vec<CellInfo> {
    let mut cells = Vec::new();
    let mut grid = 0u32;
    for cell in row_cells(row) {
        let mut ci = CellInfo {
            node: cell,
            grid_start: grid,
            colspan: 1,
            restart: false,
            cont: false,
        };
        if let Some(tcpr) = docx_model::child_w(cell, "tcPr") {
            for prop in tcpr.children_seq() {
                if docx_model::is_w(prop, "gridSpan") {
                    ci.colspan = docx_model::parse_u32(&docx_model::attr_or(prop, "val"))
                        .filter(|v| *v >= 1)
                        .unwrap_or(1);
                } else if docx_model::is_w(prop, "vMerge") {
                    if docx_model::attr_or(prop, "val") == "restart" {
                        ci.restart = true;
                    } else {
                        ci.cont = true;
                    }
                }
            }
        }
        cells.push(ci);
        grid = grid.wrapping_add(ci.colspan);
    }
    cells
}

/// rowspanOf returns the rowspan of the cell at gridStart in row ri.
pub(crate) fn rowspan_of(rows: &[Vec<CellInfo>], ri: usize, grid_start: u32) -> u32 {
    let covered = rows.iter().skip(ri + 1).take_while(|row| {
        row.iter()
            .any(|cell| cell.grid_start == grid_start && cell.cont)
    });
    1 + covered.count() as u32
}

/// shownRows returns the rows of table t read shows, those inside content
/// controls and custom XML included, and each one's cells. A row's
/// properties, revision and address are read from its own node: only the
/// table's child rows have an address (table_positions).
pub(crate) fn shown_rows(t: Node) -> (Vec<Node>, Vec<Vec<CellInfo>>) {
    let nodes = table_rows(t);
    let cells = nodes.iter().copied().map(cell_infos).collect();
    (nodes, cells)
}

/// tableSettledAway reports whether settling v's revisions removes every
/// row of the table.
pub(crate) fn table_settled_away(t: Node, v: View) -> bool {
    let rows = table_rows(t);
    !rows.is_empty()
        && rows
            .iter()
            .all(|&r| docx_model::row_goes(r, v == View::Final))
}

impl PartCtx {
    /// renderTable writes table t as HTML, appending its paragraphs to paras
    /// and the blocks of its cells, and theirs, to inner (Block.Inner, spans
    /// relative to where the table starts in out).
    pub(crate) fn render_table(
        &self,
        t: Node,
        out: &mut String,
        paras: &mut Vec<Node>,
        table_n: Option<&mut i64>,
        inner: &mut Vec<Block>,
    ) {
        let base = out.len();
        let v = self.r.view;
        let original = v == View::Original;
        let (row_nodes, rows) = shown_rows(t);
        out.push_str("<table");
        if let Some(n) = table_n {
            put(out, &[" data-table=\"", &n.to_string(), "\""]);
            *n += 1;
        }
        self.put_table_attrs(out, t, "tblPr", original);
        out.push('>');
        let hidden = hidden_cells(t, v);
        out.push_str("<tbody>");
        for (ri, row) in rows.iter().enumerate() {
            let row_node = row_nodes[ri];
            if v != View::Markup && docx_model::row_goes(row_node, v == View::Final) {
                continue;
            }
            out.push_str(
                "
<tr",
            );
            self.put_table_attrs(out, row_node, "trPr", original);
            out.push('>');
            for cell in row {
                if hidden.contains(&cell.node) {
                    continue;
                }
                put(out, &["\n<td"]);
                self.put_table_attrs(out, cell.node, "tcPr", original);
                if cell.colspan > 1 {
                    put(out, &[" colspan=\"", &cell.colspan.to_string(), "\""]);
                }
                if cell.restart {
                    let span = rowspan_of(&rows, ri, cell.grid_start);
                    if span > 1 {
                        put(out, &[" rowspan=\"", &span.to_string(), "\""]);
                    }
                }
                out.push('>');
                let rendered = self.render_block_list(&effective_block_children(cell.node), None);
                let at = (out.len() - base) as i64 + 1; // after the newline
                for b in rendered.blocks {
                    paras.extend_from_slice(&b.paragraphs);
                    let from = at + b.start;
                    inner.push(Block {
                        start: from,
                        end: at + b.end,
                        paragraphs: b.paragraphs,
                        inner: Vec::new(),
                    });
                    inner.extend(b.inner.into_iter().map(|n| Block {
                        start: from + n.start,
                        end: from + n.end,
                        ..n
                    }));
                }
                put(out, &["\n", &rendered.html, "\n</td>"]);
            }
            out.push_str("\n</tr>");
        }
        out.push_str("\n</tbody></table>");
    }

    /// put_table_attrs writes a table, row or cell's address (its id, as the
    /// contract has an element's address) and supported CSS to out.
    fn put_table_attrs(&self, out: &mut String, n: Node, tag: &str, original: bool) {
        if let Some(h) = self.tables.get(&n).filter(|_| !self.in_box.get()) {
            put(out, &[" id=\"", h, "\""]);
        }
        let css = table_css(n, tag, original);
        if !css.is_empty() {
            put(out, &[" style=\"", &escape_attr(&css), "\""]);
        }
    }
}
