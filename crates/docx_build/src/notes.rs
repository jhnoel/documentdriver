use crate::*;
use docx_html::{Atom, AtomKind, AtomObject};
use docx_model::{attr_or, child_w, is_w, next_element, prev_element};
use gostd::{path, strconv};
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// NoteKind is the kind of a note: a footnote or an endnote.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum NoteKind {
    #[default]
    FootnoteKind = 0,
    EndnoteKind = 1,
}

/// KindOf returns the kind of an html note (html.AtomObject's Endnote).
pub fn kind_of(endnote: bool) -> NoteKind {
    if endnote {
        NoteKind::EndnoteKind
    } else {
        NoteKind::FootnoteKind
    }
}

impl NoteKind {
    /// Name returns the kind's element name, which is also its HTML tag:
    /// "footnote" or "endnote".
    pub fn name(self) -> &'static str {
        match self {
            NoteKind::FootnoteKind => "footnote",
            NoteKind::EndnoteKind => "endnote",
        }
    }

    /// Article returns the kind's name with its indefinite article: "a
    /// footnote" or "an endnote".
    pub fn article(self) -> &'static str {
        match self {
            NoteKind::FootnoteKind => "a footnote",
            NoteKind::EndnoteKind => "an endnote",
        }
    }

    /// part returns the only notes part name of the kind read shows notes
    /// from (the view renders word/footnotes.xml and word/endnotes.xml).
    pub(crate) fn part(self) -> String {
        format!("/word/{}s.xml", self.name())
    }

    /// rel returns the relationship type of the kind's part.
    pub(crate) fn rel(self) -> &'static str {
        match self {
            NoteKind::FootnoteKind => ooxml_ctypes::REL_FOOTNOTES,
            NoteKind::EndnoteKind => ooxml_ctypes::REL_ENDNOTES,
        }
    }

    /// contentType returns the content type of the kind's part.
    pub(crate) fn content_type(self) -> &'static str {
        match self {
            NoteKind::FootnoteKind => ooxml_ctypes::CT_WORDPROCESSINGML_FOOTNOTES,
            NoteKind::EndnoteKind => ooxml_ctypes::CT_WORDPROCESSINGML_ENDNOTES,
        }
    }

    /// emptyPart returns a new notes part of the kind: the separator and
    /// continuation separator notes Word writes, ids -1 and 0 (in the
    /// corpus's Word-written endnotes parts, 422 of 454 have this shape),
    /// their spacing in the form of the document's conformance class
    /// (strict: universal measures in points, w:after="0pt" w:line="12pt", as
    /// Word's Strict notes parts hold it; model.FormatTwips).
    pub(crate) fn empty_part(self, strict: bool) -> String {
        let n = self.name();
        let (after, line) = (
            docx_model::format_twips("", false, strict, 0),
            docx_model::format_twips("", false, strict, 240),
        );
        let sep = |typ: &str, id: &str| {
            [
                &format!(r#"<w:{n} w:type="{typ}" w:id="{id}"><w:p><w:pPr>"#)[..],
                &format!(
                    r#"<w:spacing w:after="{after}" w:line="{line}" w:lineRule="auto"/></w:pPr>"#
                ),
                &format!("<w:r><w:{typ}/></w:r></w:p></w:{n}>"),
            ]
            .concat()
        };
        [
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n",
            &format!(r#"<w:{n}s xmlns:w="{}""#, docx_model::NSW),
            r#" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#,
            r#" xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml""#,
            r#" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" mc:Ignorable="w14">"#,
            &sep("separator", "-1"),
            &sep("continuationSeparator", "0"),
            &format!("</w:{n}s>"),
        ]
        .concat()
    }

    /// separatorProps returns the settings' note properties of the kind
    /// naming the new part's separators, as Word writes them (391 of the
    /// corpus's 454 Word-written documents with endnotes have exactly
    /// <w:endnotePr><w:endnote w:id="-1"/><w:endnote w:id="0"/></w:endnotePr>).
    pub(crate) fn separator_props(self) -> String {
        let n = self.name();
        format!(r#"<w:{n}Pr><w:{n} w:id="-1"/><w:{n} w:id="0"/></w:{n}Pr>"#)
    }

    /// StyleNames returns the names and Word's English ids of the kind's
    /// "text" paragraph style and "reference" character style.
    pub fn style_names(self) -> StyleNames {
        match self {
            NoteKind::FootnoteKind => StyleNames {
                text_name: "footnote text",
                text_id: "FootnoteText",
                ref_name: "footnote reference",
                ref_id: "FootnoteReference",
            },
            NoteKind::EndnoteKind => StyleNames {
                text_name: "endnote text",
                text_id: "EndnoteText",
                ref_name: "endnote reference",
                ref_id: "EndnoteReference",
            },
        }
    }
}

/// StyleNames are the names and Word's English ids of a kind's "text"
/// paragraph style and "reference" character style.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct StyleNames {
    pub text_name: &'static str,
    pub text_id: &'static str,
    pub ref_name: &'static str,
    pub ref_id: &'static str,
}

/// Note is a new note's reference.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Note {
    /// Kind is the note's kind.
    pub kind: NoteKind,
    /// ID is the note's w:id.
    pub id: String,
    /// RunProperties is the w:rPr (w prefix) of the reference run.
    pub run_properties: String,
}

impl Note {
    /// Reference returns the reference element of the note (w prefix):
    /// w:footnoteReference or w:endnoteReference with its id.
    pub fn reference(&self) -> String {
        format!(r#"<w:{}Reference w:id="{}"/>"#, self.kind.name(), self.id)
    }
}

/// TrackFn records a group of a new note's content as an insertion.
pub type TrackFn =
    Rc<dyn Fn(&Rc<ooxml_edit::Handle>, &[Node]) -> std::result::Result<(), gostd::Error>>;

/// NoteStylesFn adds the styles the notes of a kind use.
pub type NoteStylesFn = Rc<dyn Fn(NoteKind) -> std::result::Result<(), gostd::Error>>;

/// ParaIdFn allocates a paragraph id free across the package.
pub type ParaIdFn = Rc<dyn Fn() -> std::result::Result<String, gostd::Error>>;

/// NoteOptions are a note writer's settings.
#[derive(Clone, Default)]
pub struct NoteOptions {
    /// Track records each group of a new note's content (sibling runs,
    /// hyperlinks and equations of its paragraph) as an insertion (the
    /// operation's Reviser); nil records nothing.
    pub track: Option<TrackFn>,
    /// ComplexFields is Options.ComplexFields for the notes' content.
    pub complex_fields: bool,
    /// Styles, when set, is called once per kind, before the first note
    /// of that kind is written, to add the styles a new document's notes
    /// of the kind use.
    pub styles: Option<NoteStylesFn>,
}

/// Notes writes new footnotes and endnotes into the main document's
/// notes parts. It reads a kind's part, its ids and the styles once, on
/// the first note of that kind, so a lowering's notes cost the same
/// however many came before; both kinds share one paragraph id
/// allocator, free across the package.
pub struct Notes {
    pub(crate) ws: Rc<docx_edit::Workspace>,
    pub(crate) opt: NoteOptions,
    pub(crate) para_id: RefCell<Option<ParaIdFn>>,
    pub(crate) kinds: [RefCell<Option<Rc<NoteStory>>>; 2],
}

/// noteStory is one notes part being written: set up by its kind's first
/// note.
pub(crate) struct NoteStory {
    pub(crate) kind: NoteKind,
    pub(crate) h: Rc<ooxml_edit::Handle>,
    pub(crate) root: Node,
    pub(crate) next: Cell<i64>,
    pub(crate) text_style: String,
    pub(crate) ref_r_pr: String,
    /// link is the part's link allocator; it declares the relationships
    /// prefix with the first link.
    pub(crate) link: LinkFn,
    pub(crate) declared_para_prefix: Cell<bool>,
}

/// NewNotes returns a note writer over the workspace's main document.
/// Its Add is Options.Note.
pub fn new_notes(ws: &Rc<docx_edit::Workspace>, opt: &NoteOptions) -> Rc<Notes> {
    Rc::new(Notes {
        ws: ws.clone(),
        opt: opt.clone(),
        para_id: RefCell::new(None),
        kinds: Default::default(),
    })
}

impl Notes {
    /// Add writes a note of the kind whose body is the inline content body
    /// and returns its reference. A note inside the body (a footnote or an
    /// endnote), an image and a placeholder are refused (ErrContent); a
    /// document whose notes part of the kind read cannot show (not
    /// word/footnotes.xml, word/endnotes.xml) is refused as well.
    pub fn add(
        &self,
        kind: NoteKind,
        body: &[docx_html::Atom],
    ) -> std::result::Result<Note, gostd::Error> {
        self.add_(
            kind,
            false,
            &[NoteBlock {
                body: body.to_vec(),
                ..Default::default()
            }],
        )
    }
}

/// NoteBlock is one block of a note read showed: a paragraph, its
/// properties as read shows them (build.Properties: its style, or none,
/// and its paragraph CSS) and its content (in the first paragraph, the
/// content after its note mark), or, when Table is set, a table.
#[derive(Clone, Default)]
pub struct NoteBlock {
    /// Attrs are the paragraph's properties.
    pub attrs: docx_html::ParaAttrs,
    /// Body is the paragraph's inline content.
    pub body: Vec<docx_html::Atom>,
    /// Table, when set, makes the block a table, built as create builds
    /// a table of the body (PlaceTable); Attrs and Body are then unused.
    pub table: Option<Rc<Table>>,
}

impl Notes {
    /// AddBlocks is Add for a note read showed (create given read's <aside
    /// data-notes>): the note has one block per entry of blocks, at least
    /// one, each paragraph with the properties its Attrs give instead of the
    /// note text style and each table built as the body's tables are; the
    /// first block is a paragraph, which opens with the note mark, its Body
    /// following the mark with no space added. A list paragraph (in a table
    /// cell too) is refused, and so is a table when the writer records
    /// insertions (Track).
    pub fn add_blocks(
        &self,
        kind: NoteKind,
        blocks: &[NoteBlock],
    ) -> std::result::Result<Note, gostd::Error> {
        if blocks.first().is_none_or(|b| b.table.is_some()) {
            return Err(element_err(
                kind.name(),
                format!(
                    "{} opens with a paragraph, which holds its note mark",
                    kind.article()
                ),
            ));
        }
        for b in blocks {
            if b.table.is_some() && self.opt.track.is_some() {
                return Err(element_err(
                    kind.name(),
                    format!(
                        "{}'s table cannot be recorded as an insertion",
                        kind.article()
                    ),
                ));
            }
            if b.attrs.list.ok || b.attrs.num.ok {
                return Err(element_err(
                    kind.name(),
                    "a note's paragraph cannot be a list item",
                ));
            }
        }
        self.add_(kind, true, blocks)
    }
}

/// checkNoteBody returns a copy of a new note's body with copied
/// equations' addresses dropped, refusing a note inside it (at the inner
/// note's element), an image and a placeholder.
pub(crate) fn check_note_body(
    kind: NoteKind,
    body: &[Atom],
) -> std::result::Result<Vec<Atom>, gostd::Error> {
    let mut body = body.to_vec();
    let article = kind.article();
    for a in &mut body {
        match a.kind {
            AtomKind::AtomNote => {
                let inner = kind_of(object_of(a).endnote);
                return Err(element_err(
                    inner.name(),
                    format!("{article}'s body cannot hold a footnote or an endnote"),
                ));
            }
            AtomKind::AtomImage => {
                return Err(element_err(
                    "img",
                    format!("{article}'s body holds no image"),
                ));
            }
            AtomKind::AtomOpaque => {
                let addr = &object_of(a).ref_;
                return Err(content_err(format!(
                    "data-ref {addr} in {article}: a placeholder names existing content, and a new note's body is new content"
                )));
            }
            AtomKind::AtomEquation => {
                // A copied equation's address names nothing in a new note:
                // it is built from its LaTeX.
                if let Some(obj) = a.atom_object.as_ref().filter(|o| !o.ref_.is_empty()) {
                    a.atom_object = Some(Rc::new(AtomObject {
                        ref_: String::new(),
                        ..(**obj).clone()
                    }));
                }
            }
            _ => {}
        }
    }
    Ok(body)
}

impl Notes {
    /// add writes a note of the kind, one block per entry of paras (a
    /// paragraph, or a table after the first). Its first paragraph is in the
    /// note text style and holds the mark, a space and its body; when shown
    /// (a note read showed), every paragraph is in its own entry's properties
    /// and the first holds the mark and its body.
    pub(crate) fn add_(
        &self,
        kind: NoteKind,
        shown: bool,
        paras: &[NoteBlock],
    ) -> std::result::Result<Note, gostd::Error> {
        let mut bodies = Vec::with_capacity(paras.len());
        let mut nparas = 0;
        for p in paras {
            if p.table.is_some() {
                bodies.push(Vec::new());
                continue;
            }
            nparas += 1;
            bodies.push(check_note_body(kind, &p.body)?);
        }
        let slot = &self.kinds[kind as usize];
        let known = slot.borrow().clone();
        let s = match known {
            Some(s) => s,
            None => {
                let s = self.setup(kind)?;
                *slot.borrow_mut() = Some(s.clone());
                s
            }
        };
        let name = kind.name();
        let id = s.next.get().to_string();
        s.next.set(s.next.get().wrapping_add(1));
        let (mut ppr, mut space) = (
            String::new(),
            r#"<w:r><w:t xml:space="preserve"> </w:t></w:r>"#,
        );
        if !s.text_style.is_empty() && !shown {
            ppr = format!(
                r#"<w:pPr><w:pStyle w:val="{}"/></w:pPr>"#,
                escape(&s.text_style)
            );
        }
        if shown
            && let Some(first) = bodies.first_mut()
            && !cut_space(first)
        {
            space = "";
        }
        let frag = format!(
            r#"<w:{name} w:id="{id}"><w:p>{ppr}<w:r>{}<w:{name}Ref/></w:r>{space}</w:p>{}</w:{name}>"#,
            s.ref_r_pr,
            "<w:p/>".repeat(nparas - 1)
        );
        let core = self.ws.core();
        let note = one_node(
            core.parse(s.root, frag.as_bytes(), ns_w()),
            format!("build: a new {name} did not parse"),
        )?;
        s.h.place_at(s.root, note, None)?;
        if !s.declared_para_prefix.get() {
            let w14 = docx_edit::w14();
            core.ensure_root_namespace(&kind.part(), w14.prefix, w14.uris[0], true)?;
            s.declared_para_prefix.set(true);
        }
        let mut groups: Vec<Vec<Node>> = Vec::new();
        let mut next = child_w(note, "p");
        for (i, (blk, body)) in paras.iter().zip(&bodies).enumerate() {
            if let Some(t) = &blk.table {
                // Before the next paragraph's skeleton, or at the note's end.
                place_table(&s.h, note, next, t, &mut self.cell_paragraph(&s))?;
                continue;
            }
            let p =
                next.ok_or_else(|| gostd::errorf!("build: a new {name} has too few paragraphs"))?;
            self.set_para_id(&s, p)?;
            let mut mark = Vec::new();
            if i == 0 {
                mark = p.elements();
                if !ppr.is_empty() {
                    mark.remove(0);
                }
            }
            if shown {
                properties(&s.h, p, &blk.attrs)?;
            }
            let mut pg = inline(&s.h, p, None, body, &self.inline_options(&s))?.groups;
            if let Some(&last) = mark.last() {
                match pg.first_mut() {
                    // The body's first runs follow the mark: one insertion, as
                    // Word records a new note.
                    Some(g) if g.first().is_some_and(|&n| prev_element(n) == Some(last)) => {
                        mark.append(g);
                        *g = mark;
                    }
                    _ => pg.insert(0, mark),
                }
            }
            groups.append(&mut pg);
            next = next_element(p);
        }
        if let Some(track) = &self.opt.track {
            for g in &groups {
                track(&s.h, g)?;
            }
        }
        Ok(Note {
            kind,
            id,
            run_properties: s.ref_r_pr.clone(),
        })
    }
}

/// cutSpace drops, from the content after a note's mark, in read's form,
/// the plain space it opens with, and reports whether it had one: that
/// space is Word's (and <footnote>'s) space run after the mark, written
/// as such, so a note read showed is written as Word writes one and the
/// one-paragraph form gives <footnote>'s bytes (ruling B11). A formatted
/// leading space stays in its text.
pub(crate) fn cut_space(body: &mut Vec<Atom>) -> bool {
    let Some(a) = body.first_mut() else {
        return false;
    };
    let plain = a.fmt == docx_html::Fmt::default()
        && !a.fmt_pending.ok
        && !a.link.ok
        && !a.field.ok
        && !a.ins.ok
        && !a.del.ok
        && a.seed.is_none();
    if a.kind != AtomKind::AtomChar || !a.text.starts_with(' ') || !plain {
        return false;
    }
    a.text.remove(0);
    if a.text.is_empty() {
        body.remove(0);
    }
    true
}

/// escape is s as character data, for a fragment.
fn escape(s: &str) -> String {
    String::from_utf8_lossy(&ooxml_tree::escape_text(s)).into_owned()
}

impl Notes {
    /// setParaID gives p, a new paragraph of the note story s, the next
    /// paragraph id.
    pub(crate) fn set_para_id(
        &self,
        s: &NoteStory,
        p: Node,
    ) -> std::result::Result<(), gostd::Error> {
        let known = self.para_id.borrow().clone();
        let next = known.unwrap_or_else(|| {
            let next = self.ws.package_para_ids();
            *self.para_id.borrow_mut() = Some(next.clone());
            next
        });
        s.h.set_node_attr(p, &format!("{}:paraId", docx_edit::w14().prefix), &next()?)
    }

    /// inline_options are the settings of the notes' content in story s.
    fn inline_options(&self, s: &NoteStory) -> Options {
        Options {
            link: Some(s.link.clone()),
            complex_fields: self.opt.complex_fields,
            ..Default::default()
        }
    }

    /// cellParagraph returns the PlaceParagraph that builds a paragraph of a
    /// table in a note of story s: a new paragraph with its id, its
    /// properties and its content, checked as a note paragraph's body is (no
    /// note, image or placeholder in it, no list).
    pub(crate) fn cell_paragraph<'a>(
        &'a self,
        s: &'a NoteStory,
    ) -> impl FnMut(
        &ooxml_edit::Handle,
        Node,
        Option<Node>,
        &Para,
    ) -> std::result::Result<(), gostd::Error>
    + 'a {
        move |h, container, at, para| {
            if para.attrs.list.ok || para.attrs.num.ok {
                return Err(element_err(
                    s.kind.name(),
                    "a note's paragraph cannot be a list item",
                ));
            }
            let body = check_note_body(s.kind, &para.atoms)?;
            let p = parse_one(h, container, "<w:p/>")?;
            h.place_at(container, p, at)?;
            self.set_para_id(s, p)?;
            properties(h, p, &para.attrs)?;
            inline(h, p, None, &body, &self.inline_options(s))?;
            Ok(())
        }
    }

    /// setup finds or adds the notes part of the kind and reads what every
    /// note of it needs: the next id, the styles and the part's link
    /// allocator (and, with the first note of either kind, the paragraph id
    /// allocator).
    pub(crate) fn setup(&self, kind: NoteKind) -> std::result::Result<Rc<NoteStory>, gostd::Error> {
        let (ws, name, want) = (&self.ws, kind.name(), kind.part());
        match ws.notes_part(kind.rel())? {
            Some(part) if part != want => {
                let msg = format!(
                    "the document's {name}s part is {part}; {name}s are written only to {want}, the part read shows them from"
                );
                return Err(element_err(name, msg));
            }
            Some(_) => {}
            None => {
                ws.missing_notes_part(kind.rel())?;
                if self.beside_document(path::base(&want)) != want {
                    let doc = ws.document_part();
                    let msg = format!(
                        "the main document is {doc}; {name}s are written only to {want}, the part read shows them from"
                    );
                    return Err(element_err(name, msg));
                }
                ws.add_part(
                    kind.rel(),
                    kind.content_type(),
                    &want,
                    &kind.empty_part(ws.strict()),
                )?;
                self.separator_settings(kind)?;
            }
        }
        let h = ws.core().part(&want)?;
        let Some(root) = ws
            .tree(&want)?
            .root()
            .filter(|&r| is_w(r, &format!("{name}s")))
        else {
            return Err(gostd::Error::of(docx_edit::UnreadablePartError {
                part: want,
                why: format!("has no w:{name}s root"),
            }));
        };
        let mut next = 1i64;
        for c in root.elements_seq() {
            if let Ok(v) = strconv::parse_int(&attr_or(c, "id"), 10, 64)
                && is_w(c, name)
            {
                next = next.max(v.wrapping_add(1));
            }
        }
        if let Some(styles) = &self.opt.styles {
            styles(kind)?;
        }
        let (text_style, reference) = self.styles(kind)?;
        let mut ref_r_pr = String::from(r#"<w:rPr><w:vertAlign w:val="superscript"/></w:rPr>"#);
        if !reference.is_empty() {
            ref_r_pr = format!(
                r#"<w:rPr><w:rStyle w:val="{}"/></w:rPr>"#,
                escape(&reference)
            );
        }
        let link = linker(ws, &want);
        let declared = Cell::new(false);
        let ws = ws.clone();
        let link = Rc::new(move |href: &str| {
            if !declared.get() {
                let rel = ooxml_edit::REL;
                ws.core().ensure_root_namespace(
                    &want,
                    rel.prefix,
                    rel.uris[usize::from(ws.strict())],
                    false,
                )?;
                declared.set(true);
            }
            link(href)
        });
        Ok(Rc::new(NoteStory {
            kind,
            h,
            root,
            next: Cell::new(next),
            text_style,
            ref_r_pr,
            link,
            declared_para_prefix: Cell::new(false),
        }))
    }

    /// beside_document is the name of part base in the main document
    /// part's directory.
    fn beside_document(&self, base: &str) -> String {
        let dir = path::dir(self.ws.document_part());
        format!(
            "/{}",
            path::join(&[dir.strip_prefix('/').unwrap_or(&dir), base])
        )
    }

    /// separatorSettings adds the settings' w:footnotePr (w:endnotePr) naming
    /// the new part's separators, as Word writes it, when the document has a
    /// settings part without one.
    pub(crate) fn separator_settings(
        &self,
        kind: NoteKind,
    ) -> std::result::Result<(), gostd::Error> {
        let ws = &self.ws;
        let settings = ws.settings_part()?;
        if settings.is_empty() {
            return Ok(());
        }
        let Some(root) = ws.tree(&settings)?.root() else {
            return Ok(());
        };
        if child_w(root, &format!("{}Pr", kind.name())).is_some() {
            return Ok(());
        }
        let h = ws.core().part(&settings)?;
        let parsed = ws
            .core()
            .parse(root, kind.separator_props().as_bytes(), ns_w());
        let props = one_node(
            parsed,
            format!("build: the {} properties did not parse", kind.name()),
        )?;
        h.place_new(root, props)?;
        // Made for the new part: it goes with the part when the plan
        // removes every note again (docxedit.Workspace.DropUnused).
        ws.mark_implied(props);
        Ok(())
    }

    /// styles returns the style ids of the document's note text paragraph
    /// style and note reference character style of the kind ("footnote text"
    /// and "footnote reference", or the endnote ones), "" for one it does not
    /// declare. A style is found by its name (Word's built-in names are
    /// English in every language's documents) or else by Word's English
    /// style id.
    pub(crate) fn styles(
        &self,
        kind: NoteKind,
    ) -> std::result::Result<(String, String), gostd::Error> {
        let part = self.beside_document("styles.xml");
        let (mut text, mut reference) = (String::new(), String::new());
        if !self.ws.package().has(&part) {
            return Ok((text, reference));
        }
        let Some(root) = self.ws.tree(&part)?.root() else {
            return Ok((text, reference));
        };
        let names = kind.style_names();
        let (mut text_by_id, mut ref_by_id) = (String::new(), String::new());
        for s in root.elements_seq().filter(|&s| is_w(s, "style")) {
            let id = attr_or(s, "styleId");
            let name = child_w(s, "name")
                .map(|nm| ascii::lower(&attr_or(nm, "val")))
                .unwrap_or_default();
            let (by_name, by_id, want_name, want_id) = match &attr_or(s, "type")[..] {
                "paragraph" | "" => (&mut text, &mut text_by_id, names.text_name, names.text_id),
                "character" => (&mut reference, &mut ref_by_id, names.ref_name, names.ref_id),
                _ => continue,
            };
            if name == want_name && by_name.is_empty() {
                *by_name = id.to_string();
            }
            if id == want_id {
                *by_id = id.to_string();
            }
        }
        let or = |a: String, b: String| if a.is_empty() { b } else { a };
        Ok((or(text, text_by_id), or(reference, ref_by_id)))
    }
}

impl Builder<'_> {
    /// note returns the reference run of a new note for atom a, to be placed
    /// under container: the note is written through Options.Note, or, for a
    /// reference to a note read showed (NoteID), Options.ReadNote.
    pub(crate) fn note(
        &self,
        container: Node,
        a: &docx_html::Atom,
    ) -> std::result::Result<Node, gostd::Error> {
        let obj = object_of(a);
        let kind = kind_of(obj.endnote);
        let n = if obj.note_id.ok {
            let Some(read_note) = &self.opt.read_note else {
                let msg = "a note reference (<sup data-note>) can stand only in a paragraph of the document's body (a table cell included), not in a header, footer or note";
                return Err(element_err("sup", msg));
            };
            read_note(kind, &obj.note_id.v)?
        } else {
            let Some(note) = &self.opt.note else {
                let msg = "can be written only in a paragraph of the document's body (create, paragraph.insert, paragraph.replace, text.insert), not in a header, footer, table cell an operation writes, or a note";
                return Err(element_err(
                    kind.name(),
                    format!("{} {msg}", kind.article()),
                ));
            };
            note(kind, &obj.body)?
        };
        self.elem(
            container,
            &format!("<w:r>{}{}</w:r>", n.run_properties, n.reference()),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plain text atom.
    fn text(s: &str) -> Atom {
        Atom {
            kind: AtomKind::AtomChar,
            text: s.into(),
            ..Default::default()
        }
    }

    #[test]
    fn cuts_only_a_plain_leading_space() {
        let mut body = vec![text(" "), text("a")];
        assert!(cut_space(&mut body));
        assert_eq!(body.len(), 1);
        let mut body = vec![text(" ab")];
        assert!(cut_space(&mut body));
        assert_eq!(body[0].text, "ab");
        let mut link = text(" a");
        link.link.ok = true;
        for mut body in [vec![], vec![text("a ")], vec![text("")], vec![link]] {
            let before = body.len();
            assert!(!cut_space(&mut body));
            assert_eq!(body.len(), before);
        }
    }

    #[test]
    fn note_bodies_hold_new_text() {
        let atom = |kind, obj| Atom {
            kind,
            atom_object: Some(Rc::new(obj)),
            ..Default::default()
        };
        let refused = |a: Atom| {
            check_note_body(NoteKind::EndnoteKind, &[a])
                .err()
                .unwrap()
                .to_string()
        };
        let named = || AtomObject {
            ref_: "b1/i2".into(),
            ..Default::default()
        };
        assert_eq!(
            refused(atom(AtomKind::AtomNote, named())),
            "<footnote>: an endnote's body cannot hold a footnote or an endnote"
        );
        assert_eq!(
            refused(atom(AtomKind::AtomImage, named())),
            "<img>: an endnote's body holds no image"
        );
        assert_eq!(
            refused(atom(AtomKind::AtomOpaque, named())),
            "data-ref b1/i2 in an endnote: a placeholder names existing content, and a new note's body is new content"
        );
        let body = check_note_body(
            NoteKind::EndnoteKind,
            &[atom(AtomKind::AtomEquation, named())],
        )
        .unwrap();
        assert_eq!(object_of(&body[0]).ref_, "");
    }

    #[test]
    fn references_name_kind_and_id() {
        let n = Note {
            kind: NoteKind::FootnoteKind,
            id: "3".into(),
            run_properties: String::new(),
        };
        assert_eq!(n.reference(), r#"<w:footnoteReference w:id="3"/>"#);
        assert_eq!(
            NoteKind::EndnoteKind.separator_props(),
            r#"<w:endnotePr><w:endnote w:id="-1"/><w:endnote w:id="0"/></w:endnotePr>"#
        );
    }
}
