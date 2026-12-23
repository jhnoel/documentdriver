use crate::*;
use ooxml_tree::Node;
use std::collections::BTreeMap;
use std::rc::Rc;

/// InsertParagraph is paragraph.insert (docxdriver's insert_paragraph).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct InsertParagraph {
    #[tag(
        json = "at",
        doc = "A paragraph (0A1B2C3D), a cell that holds one paragraph (table:1/row:2/cell:1) or a table that is not inside another (table:1) to insert beside, as read shows it, or $name."
    )]
    pub at: InsertAnchor,
    #[tag(json = "position", doc = "Before or after at.")]
    pub position: InsertPosition,
    #[tag(
        json = "html",
        default_ = "\"\"",
        chars = "xml",
        doc = "The paragraph as read shows one, or its content alone; a list gives one paragraph per item."
    )]
    pub html: ParagraphContent,
    #[tag(
        json = "style",
        default_ = "null",
        doc = "The id of a paragraph style of the document. Left out: that of the paragraph beside it."
    )]
    pub style: Option<String>,
    #[tag(
        json = "as",
        default_ = "null",
        doc = "A name for what is new; later operations write $name for the paragraph, and with a list html $name for them all and $name/paragraph:2 for the second."
    )]
    pub alias: Option<String>,
}

impl Spec for InsertParagraph {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opParagraphInsert is paragraph.insert's entry in the operation table.
pub(crate) fn op_paragraph_insert() -> OpDef {
    OpDef {
        name: "paragraph.insert".into(),
        new: Some(Rc::new(|| Box::new(InsertParagraph::default()))),
        rules: insert_paragraph_rules(),
        ..Default::default()
    }
}

impl InsertParagraph {
    /// Run inserts one new paragraph, or one per item of a list html, before
    /// or after a paragraph or a body-level table of the main document, or a
    /// paragraph of a header or footer (typed.rs insert_paragraph_typed). Each gets a fresh w14:paraId from
    /// the allocator (slot n for item n); an explicit style alone; or, for a
    /// block element, exactly the style and paragraph CSS it states (none
    /// named: the default paragraph style; rulings B30); or else, for bare
    /// inline content, the properties Word's Enter gives a paragraph typed
    /// beside a paragraph anchor (inherit_paragraph_properties), refused
    /// unreadable_target at ops[n] when that needs the styles part and it
    /// cannot be read (rulings B27); and its inline content through
    /// the build lowering, a <footnote> or <endnote> as a new note
    /// (noteWriter). The
    /// content goes in as the author's w:ins and the
    /// new paragraph mark as an inserted mark; direct mode accepts exactly
    /// those. Items inserted after one anchor, by this operation or earlier
    /// ones, keep the plan's order.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let (_, x) = env.main()?;
        let (part, anchor, address, is_table) = env.insert_anchor(&x, &self.at)?;
        let mut contents: Vec<ParagraphHTML> = Vec::with_capacity(self.html.items.len());
        let mut reads: Vec<Option<Rc<docx_build::ReadNotes>>> =
            Vec::with_capacity(self.html.items.len());
        let mut fields: Vec<String> = Vec::with_capacity(self.html.items.len());
        for (i, s) in self.html.items.iter().enumerate() {
            let field = if self.html.list {
                format!("html[{i}]")
            } else {
                "html".to_string()
            };
            let mut c = match parse_insert_html(s) {
                Ok(c) => c,
                Err(err) => return Err(parse_rejection(&err, &field)),
            };
            kept_note_reference(&c.atoms, &field)?;
            reads.push(env.plan_notes(&c, &field, &[])?);
            // A new paragraph replaces nothing, so an equation's data-ref (the
            // address read gave the equation it was copied from) names
            // nothing here: it is ignored, and the LaTeX is written.
            for a in &mut c.atoms {
                if a.kind != docx_html::AtomKind::AtomEquation {
                    continue;
                }
                if let Some(obj) = a.atom_object.as_ref().filter(|obj| !obj.ref_.is_empty()) {
                    a.atom_object = Some(Rc::new(docx_html::AtomObject {
                        ref_: String::new(),
                        ..(**obj).clone()
                    }));
                }
            }
            contents.push(c);
            fields.push(field);
        }
        if contents.is_empty() {
            (contents, fields, reads) = (
                vec![ParagraphHTML::default()],
                vec!["html".to_string()],
                vec![None],
            );
        }
        let (styles, fault) = env.read_styles();
        let styles = styles.as_deref();
        if let Some(style) = &self.style {
            if !fault.is_empty() {
                return Err(style_unreadable("style", style, &fault));
            }
            if !paragraph_style_declared(styles, style) {
                return Err(reject(
                    "not_found",
                    "style",
                    format!(
                        "style {} is not a declared paragraph style — paragraph.insert requires an existing paragraph style",
                        gostd::fmt::q(style)
                    ),
                ));
            }
        } else {
            for (c, field) in contents.iter().zip(&fields) {
                let Some(attrs) = &c.attrs else {
                    continue;
                };
                let id = docx_build::style_of(attrs);
                if id.is_empty() {
                    continue;
                }
                if !fault.is_empty() {
                    return Err(style_unreadable(field, &id, &fault));
                }
                if !paragraph_style_declared(styles, &id) {
                    return Err(reject(
                        "not_found",
                        field,
                        format!(
                            "style {} (from <{}>) is not a declared paragraph style of the document",
                            gostd::fmt::q(&id),
                            attrs.tag
                        ),
                    ));
                }
            }
        }
        if !fault.is_empty() && self.needs_next_style(&contents, is_table) {
            return Err(unreadable(
                "",
                "the new paragraph's style cannot be chosen: the document's styles, which give the style that follows the anchor's, cannot be read",
                &fault,
            ));
        }
        let c = match anchor.parent() {
            Some(c) if docx_edit::type_(c).is_some() => c,
            c => {
                let name = c.map_or("", Node::name);
                return Err(reject(
                    "operation_failed",
                    "at",
                    format!(
                        "a paragraph cannot be inserted beside {address}: its container {name} is not a story paragraphs are placed in"
                    ),
                ));
            }
        };
        let before = self.position.0 == "before";
        let ws = env.work();
        let rev = env.reviser();
        let reg = ws.registry();

        if !before && reg.insert_after(anchor) == anchor {
            // The deleted paragraphs that took the anchor's mark stay beside
            // it: between them, a new paragraph would take the anchor's text
            // when the deletion is accepted.
            if let Some(tail) = rev
                .adopted_by(anchor)
                .filter(|&tail| !docx_revise::ends_section(tail))
            {
                reg.note_inserted_after(anchor, tail);
            }
        }

        // The new paragraphs are placed empty, side by side, then filled
        // through one region over them all.
        let label = format!("paragraph.insert at {address}");
        let h = ws.core().range(&part, &label, anchor, anchor)?;
        let mut ps = Vec::with_capacity(contents.len());
        for _ in &contents {
            let ns = BTreeMap::from([("w".to_string(), docx_model::NSW.to_string())]);
            let p = one_node(
                h.workspace().parse(c, b"<w:p/>", &ns),
                "ops: a new paragraph did not parse",
            )?;
            let next = if before {
                Some(anchor)
            } else {
                docx_model::next_element(reg.insert_after(anchor))
            };
            h.place_at(c, p, next)
                .map_err(|err| misplaced(err, &address, c))?;
            if !before {
                reg.note_inserted_after(anchor, p);
            }
            ps.push(p);
        }
        let region = ws.core().range(&part, &label, ps[0], ps[ps.len() - 1])?;
        let w14 = docx_edit::w14();
        ws.core()
            .ensure_root_namespace(&part, w14.prefix, w14.uris[0], true)?;
        let (notes, no_note) = env.notes_in(&part, anchor, &address);
        let styler = env.clone();
        let mut opt = docx_build::Options {
            character_style: Some(Rc::new(move |id| styler.character_style(id))),
            link: Some(env.story_link(&part)),
            link_anchor: Some(docx_build::link_splitter(ws, &part)),
            note: Some(refuse_note(&no_note)),
            ..Default::default()
        };
        if let Some(w) = notes.clone() {
            opt.note = Some(Rc::new(move |kind, body| w.add(kind, body)));
        }
        // All the ids at once: nothing the loop writes besides them is a
        // paragraph of the stories they must differ from (a note's paragraph
        // is in the notes part, and only the body takes new notes).
        let ids = ws.para_ids(&part, env.index, 0, ps.len() as i64)?;
        for (i, (&p, id)) in ps.iter().zip(&ids).enumerate() {
            region.set_node_attr(p, &format!("{}:paraId", w14.prefix), id)?;
            if let Some(attrs) = &contents[i].attrs {
                // The block element's properties, and no others: not the
                // anchor's (an explicit style field still wins).
                if let Err(err) = docx_build::properties(&region, p, attrs) {
                    return Err(build_rejection(&err, &fields[i]));
                }
                if let Some(style) = &self.style {
                    set_style(&region, p, style)?;
                }
            } else if let Some(style) = &self.style {
                set_style(&region, p, style)?;
            } else if !is_table {
                inherit_properties(&region, styles, anchor, p, before)?;
            }
            opt.read_note = Some(read_note_writer(
                notes.as_ref(),
                &no_note,
                reads[i].as_ref(),
            ));
            let content =
                match docx_build::inline(&region, p, None::<Node>, &contents[i].atoms, &opt) {
                    Ok(content) => content,
                    Err(err) => return Err(note_rejection(&err, &fields[i])),
                };
            if let Some(Err(err)) = reads[i].as_ref().map(|r| r.unreferenced()) {
                return Err(note_rejection(&err, &fields[i]));
            }
            for g in &content.groups {
                rev.insert(&region, g)?;
            }
            rev.mark_paragraph(&region, p, "ins")?;
            if part == ws.document_part() {
                // A header or footer paragraph is found by its stored id.
                reg.bind_paragraph(id, p);
            }
        }
        env.created.borrow_mut().extend(ids);
        Ok(())
    }

    /// needsNextStyle reports whether the operation must look the anchor's
    /// next style up in the styles part (rulings B27, B30): some value is
    /// bare inline content (a block element states its own style), no style
    /// field is given, and it goes after a paragraph (before one, or beside
    /// a table, the anchor's properties or none are used, with no lookup).
    pub(crate) fn needs_next_style(&self, contents: &[ParagraphHTML], is_table: bool) -> bool {
        if self.style.is_some() || is_table || self.position.0 == "before" {
            return false;
        }
        contents.iter().any(|c| c.attrs.is_none())
    }
}

impl Env {
    /// insertAnchor resolves paragraph.insert's at, with the part it is in: a
    /// main-document paragraph (by id or alias) or one of a header or footer
    /// (storyParagraph), or "table:N", the Nth table among the body's
    /// effective blocks as they stand (render.rs body_table_insert_targets).
    pub(crate) fn insert_anchor(
        &self,
        x: &docx_model::XML,
        at: &InsertAnchor,
    ) -> std::result::Result<(String, Node, String, bool), gostd::Error> {
        if !at.0.starts_with("table:") {
            let (part, p, id) = self.story_paragraph(
                &ParagraphAddress(at.0.clone()),
                STORY_CHROME,
                "paragraph.insert",
            )?;
            return Ok((part, p, id, false));
        }
        let table = self.resolve_table(&at.0)?.table.expect("a table");
        if !x
            .body()
            .is_some_and(|b| effective_blocks(b).contains(&table))
        {
            return Err(reject(
                "operation_failed",
                "at",
                format!(
                    "{} is inside another table; insert beside a paragraph of the cell it is in",
                    at.0
                ),
            ));
        }
        Ok((
            self.work().document_part().to_string(),
            table,
            at.0.clone(),
            true,
        ))
    }
}

/// effectiveBlocks are a story container's paragraphs and tables,
/// through content controls, custom XML and the effective branch of
/// alternate content (render.rs effective_story_children).
pub(crate) fn effective_blocks(container: Node) -> Vec<Node> {
    /// walk appends the blocks of c, depth containers down, to out.
    fn walk(c: Node, depth: i64, out: &mut Vec<Node>) {
        if depth > ooxml_tree::MAX_DEPTH {
            return;
        }
        for n in c.elements() {
            if docx_model::is_w(n, "p") || docx_model::is_w(n, "tbl") {
                out.push(n);
            } else if n.local() == "AlternateContent" {
                if let Some(b) = docx_model::alternate_content_branch(n) {
                    walk(b, depth + 1, out);
                }
            } else if docx_model::is_w(n, "sdt") {
                if let Some(sc) = docx_model::child_w(n, "sdtContent") {
                    walk(sc, depth + 1, out);
                }
            } else if docx_model::is_w(n, "sdtContent") || docx_model::is_w(n, "customXml") {
                walk(n, depth + 1, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(container, 0, &mut out);
    out
}

/// buildRejection maps a refusal of the build lowering to the operation's
/// refusal at field (a refused footnote or endnote at field<footnote>,
/// field<endnote>, the path create gives it); other errors are the
/// engine's.
pub(crate) fn build_rejection(err: &gostd::Error, field: &str) -> gostd::Error {
    let element = err.with_as(|el: &docx_build::ElementError| el.element.clone());
    if let Some(element) = element.filter(|e| e == "footnote" || e == "endnote") {
        return reject(
            "invalid_operation",
            &format!("{field}<{element}>"),
            err.to_string(),
        );
    }
    if err.find::<docx_build::RefError>().is_some() {
        return reject("not_found", field, err.to_string());
    }
    if err.is(&docx_build::err_content()) {
        return reject("invalid_operation", field, err.to_string());
    }
    if err.is(&docx_build::err_strict()) {
        return reject("operation_failed", field, err.to_string());
    }
    err.clone()
}

impl Env {
    /// stylesPart is the styles part beside the main document part.
    pub(crate) fn styles_part(&self) -> String {
        let main = self.work().document_part();
        let dir = gostd::path::dir(main.strip_prefix('/').unwrap_or(main));
        gostd::path::join(&[&dir, "styles.xml"])
    }
}

/// paragraphStyles are the styles part's paragraph styles (a w:style
/// without w:type is one), in document order.
pub(crate) fn paragraph_styles(styles: Option<&docx_model::XML>) -> Vec<Node> {
    let Some(root) = styles.and_then(|x| x.root()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    root.walk(&mut |n| {
        if !docx_model::is_w(n, "style") {
            return true;
        }
        if docx_model::attr(n, "type").is_none_or(|t| t == "paragraph") {
            out.push(n);
        }
        false
    });
    out
}

/// paragraphStyleDeclared reports whether the styles part declares a
/// paragraph style with id (layout.rs paragraph_style_exists).
pub(crate) fn paragraph_style_declared(styles: Option<&docx_model::XML>, id: &str) -> bool {
    paragraph_styles(styles)
        .into_iter()
        .any(|s| docx_model::attr_or(s, "styleId") == id)
}

/// nextParagraphStyle is the style Word gives a paragraph typed after one
/// in style (its w:next; style "" is the default paragraph style), and the
/// default paragraph style (layout.rs next_paragraph_style).
pub(crate) fn next_paragraph_style(
    styles: Option<&docx_model::XML>,
    style: &str,
) -> (String, String) {
    let all = paragraph_styles(styles);
    let is_default = |s: &&Node| {
        matches!(
            docx_model::attr_or(**s, "default").as_ref(),
            "1" | "true" | "on"
        )
    };
    let def = all.iter().find(is_default).map_or(String::new(), |s| {
        docx_model::attr_or(*s, "styleId").into_owned()
    });
    let id = if style.is_empty() {
        def.as_str()
    } else {
        style
    };
    if id.is_empty() {
        return (String::new(), def);
    }
    let named = all
        .iter()
        .find(|s| docx_model::attr_or(**s, "styleId") == id);
    let next = named
        .and_then(|s| docx_model::child_w(*s, "next"))
        .map_or(String::new(), |n| {
            docx_model::attr_or(n, "val").into_owned()
        });
    (next, def)
}

/// setStyle gives paragraph p the paragraph style id.
pub(crate) fn set_style(
    h: &ooxml_edit::Handle,
    p: impl Into<Option<Node>>,
    id: &str,
) -> std::result::Result<(), gostd::Error> {
    let ppr = h.ensure_in(p, &docx_edit::w("pPr"))?;
    let ps = h.ensure_in(ppr, &docx_edit::w("pStyle"))?;
    h.set_node_attr(ps, &qname(ps, "val"), id)
}

/// one_node returns the single node a fragment parsed to, or an error
/// saying msg, joined with the parser's own.
fn one_node(
    parsed: std::result::Result<Vec<Node>, gostd::Error>,
    msg: &str,
) -> std::result::Result<Node, gostd::Error> {
    let cause = match parsed {
        Ok(nodes) if nodes.len() == 1 => return Ok(nodes[0]),
        Ok(_) => None,
        Err(err) => Some(err),
    };
    let failed = gostd::errors::new(msg);
    let joined = gostd::errors::join([failed.clone()].into_iter().chain(cause).collect());
    Err(joined.unwrap_or(failed))
}

/// inheritProperties gives the new paragraph p the properties Word's
/// Enter gives a paragraph typed beside anchor (layout.rs
/// inherit_paragraph_properties): after a paragraph whose style names a
/// different next style (a heading), that style alone (nothing when it is
/// the default style); otherwise a copy of the anchor's base properties
/// (w:pPr without its mark's run properties, section properties or a
/// pending change).
pub(crate) fn inherit_properties(
    h: &ooxml_edit::Handle,
    styles: Option<&docx_model::XML>,
    anchor: Node,
    p: Node,
    before: bool,
) -> std::result::Result<(), gostd::Error> {
    let appr = docx_model::child_w(anchor, "pPr");
    let style = appr
        .and_then(|a| docx_model::child_w(a, "pStyle"))
        .map_or(String::new(), |ps| {
            docx_model::attr_or(ps, "val").into_owned()
        });
    if !before {
        let (next, def) = next_paragraph_style(styles, &style);
        let current = if style.is_empty() { &def } else { &style };
        if !next.is_empty() && next != *current {
            if next != def {
                return set_style(h, p, &next);
            }
            return Ok(());
        }
    }
    let Some(appr) = appr else {
        return Ok(());
    };
    let mut base = Vec::new();
    let mut kept = Vec::new();
    for c in appr.elements() {
        if ["rPr", "sectPr", "pPrChange"]
            .iter()
            .any(|l| docx_model::is_w(c, l))
        {
            continue;
        }
        base.extend(docx_revise::copy_bytes(c));
        kept.push(c);
    }
    if base.is_empty() {
        return Ok(());
    }
    let name = appr.name();
    let frag = [
        format!("<{name}>").as_bytes(),
        &base,
        format!("</{name}>").as_bytes(),
    ]
    .concat();
    let copy = one_node(
        h.workspace().parse(appr, &frag, &BTreeMap::new()),
        "ops: copying the anchor's paragraph properties",
    )?;
    // A copy, for the integrity gate: it carries the anchor's faults.
    h.workspace().record_copy(copy, appr);
    h.workspace().record_copies(copy, &kept);
    h.place_new(p, copy)
}

impl Env {
    /// hyperlink returns the id of an external hyperlink relationship of the
    /// main document part to target: an existing one to the same target, else
    /// a new one (chrome.rs ensure_external_hyperlink), with the
    /// relationships prefix declared on the part's root.
    pub(crate) fn hyperlink(&self, target: &str) -> std::result::Result<String, gostd::Error> {
        let ws = self.work();
        let part = ws.document_part();
        let rels = ws.package().rels(part)?;
        for rel in rels.all() {
            if ooxml_ctypes::is(&rel.type_, ooxml_ctypes::REL_HYPERLINK)
                && rel.external()
                && rel.target == target
            {
                self.declare_rel_prefix(part)?;
                return Ok(rel.id);
            }
        }
        ws.core().declare_part(&rels.name());
        let id = rels.add(&ws.rel_type(ooxml_ctypes::REL_HYPERLINK), target, true)?;
        self.declare_rel_prefix(part)?;
        Ok(id)
    }

    /// declareRelPrefix makes sure the part's root binds a prefix to the
    /// relationships namespace (r, in the URI of the root's conformance
    /// class: Strict in a Strict part, else Transitional, unless one is
    /// bound).
    pub(crate) fn declare_rel_prefix(&self, part: &str) -> std::result::Result<(), gostd::Error> {
        let rel = ooxml_edit::REL;
        let mut uri = &rel.uris[0];
        if let Some(root) = self.work().tree(part)?.root() {
            if rel
                .uris
                .iter()
                .any(|uri| root.lookup_namespace(uri).is_some_and(|p| !p.is_empty()))
            {
                return Ok(());
            }
            if docx_model::is_strict(root) {
                uri = &rel.uris[1];
            }
        }
        self.work()
            .core()
            .ensure_root_namespace(part, rel.prefix, uri, false)
    }
}
