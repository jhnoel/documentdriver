use crate::*;
use ooxml_tree::Node;
use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;

/// The note parts, at docxdriver's fixed names.
pub(crate) const FOOTNOTES_PART: &str = "word/footnotes.xml";

pub(crate) const ENDNOTES_PART: &str = "word/endnotes.xml";

/// sectionMeta is the w:sectPr child attributes a section element carries,
/// in docxdriver's order.
pub(crate) static SECTION_META: &[(&str, &str, &str)] = &[
    ("pgSz", "w", "page-width-twips"),
    ("pgSz", "h", "page-height-twips"),
    ("pgSz", "orient", "orientation"),
    ("cols", "num", "columns"),
    ("cols", "space", "column-spacing-twips"),
    ("cols", "sep", "column-separator"),
    ("type", "val", "break-type"),
    ("pgNumType", "fmt", "page-number-format"),
    ("pgNumType", "start", "page-number-start"),
];

impl Renderer {
    /// renderParts renders the package-wide surface (docxdriver's surface.rs
    /// render_parts): per section its marker, explicit headers and footers and
    /// body blocks, then the text boxes of the body, then the footnote and
    /// endnote bodies the surface links to; a header's, footer's or note's
    /// text boxes follow it.
    /// ids are the main document's paragraph addresses. A filter, when not
    /// nil, limits what is emitted (renderFilter).
    pub(crate) fn render_parts(
        self: &Rc<Self>,
        ids: &ParaIDs,
        f: Option<&RenderFilter<'_>>,
    ) -> Rendered {
        let x = &self.main;
        let no_story = self.story.borrow().is_none();
        if no_story {
            let story = self.story_para_ids(ids);
            *self.story.borrow_mut() = Some(Rc::new(story));
        }
        if self.view == View::Markup && !self.numbers_decided.replace(true) {
            let numbers = self.revision_numbers(ids);
            *self.numbers.borrow_mut() = Rc::new(numbers);
        }
        let mut notes = self.load_notes(f.is_none());
        self.assign_note_labels(&mut notes);
        let notes = Rc::new(notes);
        let main_part = self.pkg.document_part_name();
        let mut ctx = self.new_part_ctx(x, &main_part);
        ctx.notes = notes.clone();
        ctx.para_ids = ids.clone();
        let ctx = ctx;
        *self.doc_sink.borrow_mut() = Some(ctx.sink.clone());
        let mut out = Rendered {
            numbers: self.numbers.borrow().clone(),
            ..Default::default()
        };
        let Some(b) = x.body() else { return out };
        let sect_nodes = sect_pr_nodes(x);
        let chrome = chrome_map(&self.pkg, x);
        let (mut html, mut body_html) = (String::new(), String::new());
        let mut table_n = 1;
        let mut shown = Vec::new(); // the body's rendered paragraphs
        for (si, blocks) in partition_sections(b).iter().enumerate() {
            let n = si as i64 + 1;
            let cs = chrome.get(si);
            let sect = sect_nodes.get(si).map(|&sect| {
                let old = docx_model::child_w(sect, "sectPrChange")
                    .and_then(|ch| docx_model::child_w(ch, "sectPr"));
                old.filter(|_| self.view == View::Original).unwrap_or(sect)
            });
            let title_page = match sect {
                Some(sect) => on_off(docx_model::child_w(sect, "titlePg")),
                None => cs.is_some_and(|cs| cs.title_page),
            };
            if !html.is_empty() {
                html.push('\n');
            }
            let start = html.len() as i64;
            put(&mut html, &["<section data-section=\"", &itoa(n), "\""]);
            if title_page {
                html.push_str(" data-first-page=\"true\"");
            }
            if let Some(sect) = sect.filter(|_| !self.opt.section_inventory) {
                for (child, attr, key) in SECTION_META {
                    let c = docx_model::child_w(sect, child);
                    if let Some(v) = c.and_then(|c| docx_model::attr(c, attr)) {
                        let v = v
                            .replace('&', "&amp;")
                            .replace('"', "&quot;")
                            .replace('<', "&lt;");
                        put(&mut html, &[" data-", key, "=\"", &v, "\""]);
                    }
                }
            }
            html.push('>');
            let end = html.len() as i64;
            out.regions.push(Region {
                kind: RegionKind::RegionSection,
                start,
                end,
                section: n,
                ..Default::default()
            });
            // A section's slots are in canonical order (ChromeMap).
            for slot in cs.iter().flat_map(|cs| &cs.slots) {
                if slot.explicit && f.is_none_or(|f| f.chrome.contains(&slot.part)) {
                    self.emit_chrome_slot(slot, n, &mut html, &mut out);
                }
            }
            if blocks.is_empty() {
                html.push_str("</section>");
                continue;
            }
            let rendered = ctx.render_filtered(blocks, Some(&mut table_n), f.map(|f| &*f.blocks));
            for blk in rendered.blocks {
                html.push('\n');
                let start = html.len() as i64;
                let text = &rendered.html[blk.start as usize..blk.end as usize];
                html.push_str(text);
                out.regions.push(Region {
                    kind: RegionKind::RegionBody,
                    start,
                    end: html.len() as i64,
                    part: main_part.clone(),
                    section: n,
                    paragraphs: blk.paragraphs.clone(),
                });
                if !body_html.is_empty() {
                    body_html.push('\n');
                }
                if !ctx.boxes.is_empty() {
                    shown.extend(&blk.paragraphs);
                }
                let start = body_html.len() as i64;
                body_html.push_str(text);
                out.blocks.push(Block {
                    start,
                    end: body_html.len() as i64,
                    ..blk
                });
            }
            html.push_str("\n</section>");
        }
        let boxes = ctx.box_asides(&shown);
        let at = html.len() as i64;
        out.regions
            .extend(box_regions(&boxes.blocks, at, &main_part, 0));
        html.push_str(&boxes.html);
        // A filtered render emits no notes.
        if f.is_none() {
            ctx.note_asides(
                "footnote",
                FOOTNOTES_PART,
                &notes.footnotes,
                &mut html,
                &mut out,
            );
            ctx.note_asides(
                "endnote",
                ENDNOTES_PART,
                &notes.endnotes,
                &mut html,
                &mut out,
            );
        }
        if self.agent {
            out.style_ids = ctx.sink.classes.borrow().clone();
            out.sources = ctx.sink.sources.borrow().clone();
        }
        out.html = html;
        out.body = body_html;
        out
    }
}

impl PartCtx {
    /// note_asides writes the aside of one kind of note: the bodies of the
    /// notes the surface links to, in id order.
    fn note_asides(
        &self,
        kind: &str,
        part: &str,
        notes: &BTreeMap<String, NoteBody>,
        html: &mut String,
        out: &mut Rendered,
    ) {
        let agent = self.r.agent;
        let mut ids: Vec<&String> = if agent {
            // The full markup's links, which agent markup leaves out.
            let refs = self.sink.refs.borrow();
            notes
                .keys()
                .filter(|id| {
                    refs.contains_key(&NoteKey {
                        kind: kind.into(),
                        id: id.to_string(),
                    })
                })
                .collect()
        } else {
            let link = format!("href=\"#{}", self.note_domid(kind, ""));
            let targets = html
                .match_indices(&link)
                .filter_map(|(i, _)| html[i + link.len()..].split('"').next());
            let linked: HashSet<&str> = targets.collect();
            notes
                .keys()
                .filter(|id| linked.contains(id.as_str()))
                .collect()
        };
        if ids.is_empty() {
            return;
        }
        // The keys come sorted, which orders ids of one value.
        ids.sort_by_key(|id| note_order(id));
        put(html, &["\n<aside data-notes=\"", kind, "\">"]);
        for id in ids {
            let b = &notes[id];
            let start = html.len() as i64;
            html.push_str("<div");
            if agent {
                if let Some(sink) = &b.sink {
                    self.sink.add(sink);
                }
            } else {
                put(
                    html,
                    &[" id=\"", &escape_attr(&self.note_domid(kind, id)), "\""],
                );
            }
            put(
                html,
                &[
                    " data-note-body=\"",
                    kind,
                    "\" data-note-id=\"",
                    &escape_attr(id),
                    "\">",
                ],
            );
            let at = html.len() as i64;
            html.push_str(&b.html);
            out.add_block_regions(&b.blocks, at, RegionKind::RegionNote, part, 0);
            html.push_str("</div>");
            out.notes.push(NoteSpan {
                kind: kind.into(),
                id: id.clone(),
                start,
                end: html.len() as i64,
            });
            let at = html.len() as i64;
            out.regions
                .extend(box_regions(&b.boxes.blocks, at, part, 0));
            html.push_str(&b.boxes.html);
        }
        html.push_str("</aside>");
    }
}

/// renderFilter limits a render to what AffectedMarkup reports: the
/// selected top-level body blocks and header and footer parts. Everything
/// a skipped block or part would add to document-wide state is still
/// counted (blockFilter); the note bodies are not emitted.
#[derive(Default)]
pub(crate) struct RenderFilter<'a> {
    pub(crate) blocks: Cow<'a, BlockFilter>,
    pub(crate) chrome: HashSet<String>,
}

/// noteOrder is a note id's sort key: its u32 value, 0 when it has none.
pub(crate) fn note_order(id: &str) -> u64 {
    docx_model::parse_u32(id).map_or(0, u64::from)
}

/// partitionSections splits the body's effective blocks at section
/// boundaries (a w:sectPr a block carries, or a body-level one).
pub(crate) fn partition_sections(b: Node) -> Vec<Vec<Node>> {
    let mut sections = Vec::new();
    let mut cur = Vec::new();
    for c in effective_story_children(b, &["p", "tbl", "sectPr"]) {
        let ends = docx_model::is_w(c, "sectPr");
        if !ends {
            cur.push(c);
        }
        if ends || docx_model::find_sect_pr(c).is_some() {
            sections.push(std::mem::take(&mut cur));
        }
    }
    match sections.last_mut() {
        Some(last) if docx_model::child_w(b, "sectPr").is_some() => last.extend(cur),
        _ => sections.push(cur),
    }
    sections
}

/// shownStory is a header or footer part the markup shows already: the
/// number of its element (SameStory), and whether the part is blank.
#[derive(Clone, Copy)]
pub(crate) struct ShownStory {
    pub(crate) number: usize,
    pub(crate) blank: bool,
}

impl Renderer {
    /// emitChromeSlot writes slot's header or footer element and its region
    /// into out. Under Options.StoriesOnce, a part the markup shows already is
    /// not rendered again: its element is empty, names the first one unless
    /// the part is blank, its region lists no paragraphs, and no text boxes
    /// follow it.
    pub(crate) fn emit_chrome_slot(
        self: &Rc<Self>,
        slot: &ChromeSlot,
        n: i64,
        html: &mut String,
        out: &mut Rendered,
    ) {
        let (tag, kind) = if slot.scope == "hdr" {
            ("header", RegionKind::RegionHeader)
        } else {
            ("footer", RegionKind::RegionFooter)
        };
        let first = self.stories.borrow().get(&slot.part).copied();
        let (inner, story, blank, ctx) = match first {
            Some(first) => (String::new(), Vec::new(), first.blank, None),
            None => self.render_chrome_inner(&slot.part),
        };
        let paragraphs: Vec<Node> = story
            .iter()
            .flat_map(|b| b.paragraphs.iter().copied())
            .collect();
        let mut boxes = BoxAsides::default();
        if let Some(ctx) = ctx.filter(|_| !blank) {
            boxes = ctx.box_asides(&paragraphs);
            if self.agent
                && let Some(doc) = &*self.doc_sink.borrow()
            {
                doc.add(&ctx.sink);
            }
        }
        if first.is_none() || blank {
            self.story_count.set(self.story_count.get() + 1);
        }
        if self.opt.stories_once && first.is_none() {
            let number = self.story_count.get();
            self.stories
                .borrow_mut()
                .insert(slot.part.clone(), ShownStory { number, blank });
        }
        if !html.is_empty() {
            html.push('\n');
        }
        let start = html.len() as i64;
        put(html, &["<", tag]);
        if slot.kind == "first" || slot.kind == "even" {
            put(html, &[" data-kind=\"", &slot.kind, "\""]);
        }
        if let Some(first) = first.filter(|_| !blank) {
            put(
                html,
                &[" ", SAME_STORY, "=\"", &itoa(first.number as i64), "\""],
            );
        }
        html.push('>');
        let inside = html.len() as i64 + 1; // where inner starts
        if !blank && first.is_none() {
            put(html, &["\n", &inner, "\n"]);
        }
        put(html, &["</", tag, ">"]);
        out.regions.push(Region {
            kind,
            start,
            end: html.len() as i64,
            part: slot.part.clone(),
            section: n,
            paragraphs,
        });
        if !blank {
            out.add_block_regions(&story, inside, RegionKind::RegionStory, &slot.part, n);
        }
        let at = html.len() as i64;
        out.regions
            .extend(box_regions(&boxes.blocks, at, &slot.part, n));
        html.push_str(&boxes.html);
    }

    /// renderChromeInner renders a header or footer part to its markup and
    /// the blocks of it, reporting whether it is blank and the context it
    /// rendered in.
    pub(crate) fn render_chrome_inner(
        self: &Rc<Self>,
        part: &str,
    ) -> (String, Vec<Block>, bool, Option<PartCtx>) {
        let x = self.part(part);
        let Some((x, root)) = x.as_ref().and_then(|x| Some((x, x.root()?))) else {
            return (String::new(), Vec::new(), true, None);
        };
        let mut ctx = self.new_part_ctx(x, part);
        ctx.para_ids = self.story.borrow().clone().unwrap_or_default();
        let rendered = ctx.render_blocks(root);
        // Agent markup that left something out is not the full markup's
        // blank part, whatever it reads.
        let blank =
            matches!(rust_trim(&rendered.html), "" | "<p></p>" | "<p/>") && !ctx.sink.omitted.get();
        let html = if blank { String::new() } else { rendered.html };
        (html, rendered.blocks, blank, Some(ctx))
    }
}

impl Rendered {
    /// addBlockRegions adds a region of kind, part and section for each of
    /// blocks, whose markup starts at in the document's, and for their inner
    /// blocks.
    fn add_block_regions(
        &mut self,
        blocks: &[Block],
        at: i64,
        kind: RegionKind,
        part: &str,
        section: i64,
    ) {
        let mut add = |at: i64, b: &Block| {
            self.regions.push(Region {
                kind,
                start: at + b.start,
                end: at + b.end,
                part: part.to_string(),
                section,
                paragraphs: b.paragraphs.clone(),
            });
        };
        for b in blocks {
            add(at, b);
            for n in &b.inner {
                add(at + b.start, n);
            }
        }
    }
}

/// noteBody is a footnote or endnote body and the label its references
/// show.
#[derive(Default)]
pub(crate) struct NoteBody {
    pub(crate) html: String,
    pub(crate) label: String,
    /// blocks are the body's blocks (a paragraph, a list, a table), their
    /// spans relative to html.
    pub(crate) blocks: Vec<Block>,
    /// boxes are the asides of the text boxes the body holds.
    pub(crate) boxes: BoxAsides,
    /// sink is what the body's agent markup holds (agent mode).
    pub(crate) sink: Option<Rc<Sink>>,
}

/// noteBodies are the footnote and endnote bodies by note id.
#[derive(Default)]
pub(crate) struct NoteBodies {
    pub(crate) footnotes: BTreeMap<String, NoteBody>,
    pub(crate) endnotes: BTreeMap<String, NoteBody>,
}

impl NoteBodies {
    /// get returns the note body for id, choosing footnotes or endnotes by endnote.
    pub(crate) fn get(&self, endnote: bool, id: &str) -> Option<&NoteBody> {
        if endnote {
            &self.endnotes
        } else {
            &self.footnotes
        }
        .get(id)
    }
}

impl Renderer {
    /// loadNotes lists the regular notes (those without a w:type) of the note
    /// parts and, when bodies is set, renders their bodies in the view.
    pub(crate) fn load_notes(self: &Rc<Self>, bodies: bool) -> NoteBodies {
        NoteBodies {
            footnotes: self.load_note_part(FOOTNOTES_PART, "footnote", bodies),
            endnotes: self.load_note_part(ENDNOTES_PART, "endnote", bodies),
        }
    }

    /// loadNotePart returns regular notes of part by id, rendering bodies when bodies is set.
    pub(crate) fn load_note_part(
        self: &Rc<Self>,
        part: &str,
        tag: &str,
        bodies: bool,
    ) -> BTreeMap<String, NoteBody> {
        let mut out = BTreeMap::new();
        let x = self.part(part);
        let Some((x, root)) = x.as_ref().and_then(|x| Some((x, x.root()?))) else {
            return out;
        };
        let mut ctx = bodies.then(|| {
            let mut ctx = self.new_part_ctx(x, part);
            ctx.para_ids = self.story.borrow().clone().unwrap_or_default();
            ctx
        });
        for note in root.children_seq() {
            if !docx_model::is_w(note, tag) || docx_model::attr(note, "type").is_some() {
                continue;
            }
            let id = docx_model::attr_or(note, "id").into_owned();
            if id.is_empty() {
                continue;
            }
            let mut b = NoteBody {
                label: id.clone(),
                ..Default::default()
            };
            if let Some(ctx) = &mut ctx {
                ctx.sink = new_sink();
                let rendered = ctx.render_blocks(note);
                (b.html, b.blocks) = (rendered.html, rendered.blocks);
                let paras: Vec<Node> = b.blocks.iter().flat_map(|b| b.paragraphs.clone()).collect();
                b.boxes = ctx.box_asides(&paras);
                b.sink = Some(ctx.sink.clone());
            }
            out.insert(id, b);
        }
        out
    }

    /// assignNoteLabels numbers the notes in the order the main document
    /// references them, each once, skipping references the view hides.
    pub(crate) fn assign_note_labels(&self, notes: &mut NoteBodies) {
        let (mut foot, mut end) = (0, 0);
        let mut seen = HashSet::new();
        self.main.doc.node().walk(&mut |n| {
            let endnote = docx_model::is_w(n, "endnoteReference");
            if !endnote && !docx_model::is_w(n, "footnoteReference") {
                return true;
            }
            let gone = |p: Node| match self.view {
                View::Final => docx_model::is_rev_del(p),
                View::Original => docx_model::is_rev_ins(p),
                View::Markup => false,
            };
            if std::iter::successors(n.parent(), |p| p.parent()).any(gone) {
                return true;
            }
            let id = docx_model::attr_or(n, "id");
            if !seen.insert((endnote, id.clone())) {
                return true;
            }
            let (counter, bodies) = if endnote {
                (&mut end, &mut notes.endnotes)
            } else {
                (&mut foot, &mut notes.footnotes)
            };
            *counter += 1;
            if let Some(b) = bodies.get_mut(&*id) {
                b.label = itoa(*counter);
            }
            true
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Under Options.StoriesOnce a header or footer part is in the markup
    /// once and named by the other sections; without it every section shows
    /// it.
    #[test]
    fn stories_once() {
        const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
        const W: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main""#;
        let rels = |items: &str| {
            format!(
                r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{items}</Relationships>"#
            )
        };
        let rel = |id: &str, kind: &str, target: &str| {
            format!(r#"<Relationship Id="{id}" Type="{REL}/{kind}" Target="{target}"/>"#)
        };
        let story = |tag: &str, text: &str| {
            format!("<w:{tag} {W}><w:p><w:r><w:t>{text}</w:t></w:r></w:p></w:{tag}>")
        };
        let sect = |refs: &[(&str, &str, &str)]| {
            let refs: String = refs
                .iter()
                .map(|(tag, kind, id)| {
                    format!(r#"<w:{tag}Reference w:type="{kind}" r:id="{id}"/>"#)
                })
                .collect();
            format!("<w:sectPr>{refs}</w:sectPr>")
        };
        let one = sect(&[("header", "default", "rB"), ("header", "first", "rA")]);
        let two = sect(&[
            ("header", "default", "rB"),
            ("header", "even", "rA"),
            ("footer", "default", "rF"),
        ]);
        let last = sect(&[("footer", "default", "rF")]);
        let members = [
            ("[Content_Types].xml", r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/></Types>"#.to_string()),
            ("_rels/.rels", rels(&rel("rId1", "officeDocument", "word/document.xml"))),
            (
                "word/_rels/document.xml.rels",
                rels(&[rel("rA", "header", "header1.xml"), rel("rB", "header", "header2.xml"), rel("rF", "footer", "footer1.xml")].concat()),
            ),
            (
                "word/document.xml",
                format!(r#"<w:document {W} xmlns:r="{REL}"><w:body><w:p><w:pPr>{one}</w:pPr></w:p><w:p><w:pPr>{two}</w:pPr></w:p>{last}</w:body></w:document>"#),
            ),
            ("word/header1.xml", story("hdr", "Head")),
            ("word/header2.xml", format!("<w:hdr {W}><w:p/></w:hdr>")),
            ("word/footer1.xml", story("ftr", "Foot")),
        ]
        .map(|(name, body)| opc::ZipMember { name: name.into(), body });
        let d = docx_model::open_document(&opc::build_zip(&members).unwrap()).unwrap();
        for (stories_once, empty, even, foot) in [
            (
                false,
                "<header></header>",
                r#"<header data-kind="even">Head</header>"#,
                "<footer>Foot</footer>",
            ),
            (
                true,
                r#"<header data-same-story="1"></header>"#,
                r#"<header data-kind="even" data-same-story="2"></header>"#,
                r#"<footer data-same-story="3"></footer>"#,
            ),
        ] {
            let opt = Options {
                stories_once,
                ..Default::default()
            };
            let r = render_agent(&d, View::Markup, &opt).unwrap();
            let got: Vec<String> = r
                .regions
                .iter()
                .filter(|g| matches!(g.kind, RegionKind::RegionHeader | RegionKind::RegionFooter))
                .map(|g| {
                    let html = r.html[g.start as usize..g.end as usize].replace('\n', "");
                    // without the <p> of the one paragraph, which has an id
                    match (html.split_once("<p id="), html.split_once("</p>")) {
                        (Some((open, p)), Some((_, close))) => {
                            let text = p.split_once('>').map_or(p, |(_, t)| t);
                            format!("{open}{}{close}", text.replace(&format!("</p>{close}"), ""))
                        }
                        _ => html,
                    }
                })
                .collect();
            let want = [
                "<header></header>",
                r#"<header data-kind="first">Head</header>"#,
                empty,
                even,
                "<footer>Foot</footer>",
                foot,
            ];
            assert_eq!(got, want, "stories_once {stories_once}");
        }
    }
}
