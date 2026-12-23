use crate::*;
use docx_html::{Atom, AtomKind};
use docx_model::{LeafKind, attr, child_w, classify, is_element, is_local, is_w};
use gostd::fmt::q;
use ooxml_tree::Node;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

/// ReplaceParagraph is paragraph.replace (docxdriver's replace_paragraph).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct ReplaceParagraph {
    #[tag(
        json = "at",
        doc = "The paragraph: its id as read shows it (0A1B2C3D), a cell that holds one paragraph (table:1/row:2/cell:1), or $name."
    )]
    pub at: ParagraphAddress,
    #[tag(
        json = "html",
        chars = "xml",
        doc = "The paragraph as read shows it, or its content alone."
    )]
    pub html: String,
    #[tag(
        json = "delete",
        doc = "Addresses of the equations and placeholders of the paragraph that `html` leaves out on purpose.",
        default_ = "[]"
    )]
    pub delete: Vec<String>,
    #[tag(
        json = "redline",
        default_ = "null",
        doc = "How a tracked replacement is marked: diff compares the old and the new text word by word, a punctuation mark being a word of its own, and marks only what differs (from 4.50 to 4.75 it marks 50 and 75); exact marks the whole old text deleted and the whole new text inserted. Default: the plan's redline, diff without one. Refused in direct mode."
    )]
    pub redline: Option<Redline>,
}

impl Spec for ReplaceParagraph {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opParagraphReplace is paragraph.replace's entry in the operation table.
pub(crate) fn op_paragraph_replace() -> OpDef {
    OpDef {
        name: "paragraph.replace".into(),
        new: Some(Rc::new(|| Box::new(ReplaceParagraph::default()))),
        rules: replace_paragraph_rules(),
        direct_guards: TEXT_GUARD.iter().map(|s| s.to_string()).collect(),
        track_guards: vec![
            "moving an equation or placeholder to another place in the paragraph".into(),
            "deleting a content control, ruby, alternate content or unknown element".into(),
        ],
        refuses: vec![refuse_split_field(), refuse_revision(), refuse_comment()],
        ..Default::default()
    }
}

/// The refusals of a paragraph whose content paragraph.replace cannot
/// keep whole, in both modes (replaceBlocker, model.Placeholders): their
/// Gist is the words of the message.
pub(crate) fn refuse_split_field() -> Refusal {
    Refusal {
        code: "operation_failed".into(),
        path: "at".into(),
        gist: "a field that is not one placeholder".into(),
        note: "a complex field that begins or ends outside the paragraph's content, or shares a run with other content at its ends".into(),
    }
}

pub(crate) fn refuse_revision() -> Refusal {
    Refusal {
        code: "operation_failed".into(),
        path: "at".into(),
        gist: "a tracked change that cannot be safely preserved".into(),
        note: "another author's insertion, deletion or run formatting change in its content (a paragraph mark's revision stays); accept or reject it first".into(),
    }
}

pub(crate) fn refuse_comment() -> Refusal {
    Refusal {
        code: "operation_failed".into(),
        path: "at".into(),
        gist: "a comment that cannot be safely preserved".into(),
        note: "a comment's range or reference in its content, resolved or not; delete the comment first (comment.delete)".into(),
    }
}

/// kept is one existing piece of the paragraph the html sends back: an
/// equation or a placeholder, by address, with the nodes that are it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct Kept {
    pub(crate) ref_: String,
    pub(crate) nodes: Vec<Node>,
    /// inRun: nodes[0] is an object inside a run, isolated into a run of
    /// its own before anything else changes.
    pub(crate) in_run: bool,
}

impl ReplaceParagraph {
    /// Run replaces the current content of a paragraph of the main document
    /// or of a header or footer (storyParagraph), keeping its properties, its paragraph mark and its id (typed.rs
    /// replace_paragraph_typed). The html is the paragraph's content as read
    /// shows it: equations and placeholders it sends back by their data-ref
    /// stay (byte for byte), what delete lists is deleted, and anything else
    /// it leaves out is refused (docs/contract.md, section 7). Bare inline
    /// content takes the direct run formatting every run of the paragraph
    /// shares, in both modes (docxdriver gives it in track mode only, W4);
    /// a <p> or heading sets the paragraph's style and CSS. A <footnote> or
    /// <endnote> is a new note (noteWriter); an existing note's reference is a
    /// placeholder, kept like the others.
    ///
    /// Old content goes as the author's deletions and new content in as the
    /// author's insertions, each new segment beside the kept piece after it,
    /// so rejecting gives the input back; direct mode accepts exactly those.
    /// The unchanged start and end of the content stay in both modes (track
    /// mode to whole words, splitting the runs they cut).
    /// Kept pieces moved out of their order can only be made directly.
    /// Paragraphs holding others' tracked changes or comment ranges are
    /// refused, as docxdriver refuses them.
    ///
    /// In track mode a replacement that changes nothing (read's own markup
    /// sent back) writes nothing, as in direct mode: unchanged makes it
    /// directly on a private copy first.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        env.use_redline(self.redline.as_ref());
        let (part, p, id) = env.story_paragraph(&self.at, STORY_CHROME, "paragraph.replace")?;
        if env.mode.0 == MODE_TRACK && self.unchanged(env, &part, p, &id) {
            return Ok(());
        }
        self.replace(
            env,
            &mut ReplaceTarget {
                part,
                p: Some(p),
                id,
                ..Default::default()
            },
        )
    }
}

/// replaceTarget is where replace works: paragraph p (address id) of
/// part, through h, or a new region over p when h is nil. link and note
/// stand for the part's link and note writers when set (a private copy
/// writes neither).
#[derive(Clone, Default)]
pub(crate) struct ReplaceTarget {
    pub(crate) part: String,
    pub(crate) id: String,
    pub(crate) p: Option<Node>,
    pub(crate) h: Option<Rc<ooxml_edit::Handle>>,
    pub(crate) link: Option<docx_build::LinkFn>,
    pub(crate) note: Option<docx_build::NoteFn>,
    pub(crate) read_note: Option<docx_build::ReadNoteFn>,
    /// read are the notes of the html's <aside data-notes> its references
    /// write (planNotes), nil for none.
    pub(crate) read: Option<Rc<docx_build::ReadNotes>>,
    /// reads are the reads of part shared by the operation's paragraphs;
    /// nil: the paragraph's own.
    pub(crate) reads: Option<Rc<PartReads>>,
}

impl ReplaceTarget {
    /// region is the handle that edits paragraph p, made when there is none.
    fn region(&mut self, env: &Env, p: Node) -> gostd::Result<Rc<ooxml_edit::Handle>> {
        if let Some(h) = &self.h {
            return Ok(h.clone());
        }
        let label = format!("paragraph.replace at {}", self.id);
        let h = env.work().core().range(&self.part, &label, p, p)?;
        self.h = Some(h.clone());
        Ok(h)
    }
}

impl ReplaceParagraph {
    /// unchanged reports whether paragraph.replace leaves paragraph p of part
    /// as it is: made directly on a private copy of p (inside a copy of its
    /// part's root start tag, never saved), with links only to relationships
    /// the part has and no new note, it gives p's own bytes back. Any refusal
    /// or failure there is "changed": the real run then refuses or writes as
    /// before.
    pub(crate) fn unchanged(&self, env: &Env, part: &str, p: Node, id: &str) -> bool {
        let Some(root) = env.work().tree(part).ok().and_then(|doc| doc.root()) else {
            return false;
        };
        let orig = p.bytes();
        let mut src = root.start_tag().into_owned();
        src.extend_from_slice(&orig);
        src.extend_from_slice(format!("</{}>", root.name()).as_bytes());
        let Some(cp_root) = ooxml_tree::parse(&src).ok().and_then(|cp| cp.root()) else {
            return false;
        };
        let Some(cp_p) = cp_root.first_element() else {
            return false;
        };
        let h = ooxml_edit::private(&docx_edit::format(), cp_root);
        let orig = match env.mode.0 == MODE_TRACK || docx_revise::settle_content(&h, cp_p).is_err()
        {
            true => orig,
            // Its tracked changes alone are not what the html changes.
            false => cp_p.bytes(),
        };
        let rev = docx_revise::new(&env.author, env.now, docx_revise::Mode::Direct);
        let private = Rc::new(Env {
            mode: ChangeMode(MODE_DIRECT.into()),
            rev: Some(rev.clone()),
            deleted: Default::default(),
            hazards: Default::default(),
            created: Default::default(),
            ..env.clone()
        });
        let mut t = ReplaceTarget {
            part: part.into(),
            p: Some(cp_p),
            id: id.into(),
            h: Some(h),
            link: Some(env.existing_link(part)),
            note: Some(refuse_note("a new note is never unchanged")),
            read_note: Some(read_note_writer(
                None,
                "a new note is never unchanged",
                None,
            )),
            ..Default::default()
        };
        if self.replace(&private, &mut t).is_err() || rev.finish().is_err() {
            return false;
        }
        cp_p.bytes() == orig
    }

    /// replace replaces the content of the target paragraph (Run).
    pub(crate) fn replace(
        &self,
        env: &Rc<Env>,
        t: &mut ReplaceTarget,
    ) -> std::result::Result<(), gostd::Error> {
        let Some(p) = t.p else {
            return Ok(());
        };
        let (part, id) = (t.part.clone(), t.id.clone());
        let reads = t.reads.get_or_insert_with(|| env.part_reads(&part)).clone();
        let mut blocker = replace_blocker(p, &env.author);
        if env.mode.0 != MODE_TRACK && blocker == Some(refuse_revision()) {
            // The whole content is replaced, so its tracked changes go with
            // it; a comment beside them still stops it.
            blocker = holds_comment(p).then(refuse_comment);
            if blocker.is_none() {
                if t.h.is_none() && self.unchanged(env, &part, p, &id) {
                    return Ok(());
                }
                docx_revise::settle_content(&t.region(env, p)?, p)?;
            }
        }
        if let Some(r) = blocker {
            let msg = format!(
                "the paragraph contains {} — paragraph.replace requires unambiguous content; accept, resolve, or remove it first",
                r.gist
            );
            return Err(if r == refuse_revision() {
                reject_pending(&r.path, msg)
            } else {
                reject(&r.code, &r.path, msg)
            });
        }
        let (list, blocked) = docx_model::placeholders(p);
        if !blocked.is_empty() {
            let r = refuse_split_field();
            return Err(reject(
                &r.code,
                &r.path,
                format!(
                    "the paragraph contains {} (it does not begin and end within the paragraph's content) — paragraph.replace cannot keep it whole",
                    r.gist
                ),
            ));
        }
        // The target is checked first: read's markup of a paragraph this
        // op refuses (revision tags, comment markers) is refused for the
        // paragraph, not for the markup.
        let c = match parse_replacement_html(&self.html) {
            Ok(c) => c,
            Err(err) => return Err(parse_rejection(&err, "html")),
        };

        // What the paragraph holds, by address, and what the html sends back.
        let mut have: Vec<String> = Vec::new();
        let mut pieces: BTreeMap<String, Kept> = BTreeMap::new();
        let equations = docx_model::current_equations(p);
        for (i, &eq) in equations.iter().enumerate() {
            let ref_ = format!("{id}/equation:{}", i + 1);
            have.push(ref_.clone());
            pieces.insert(
                ref_.clone(),
                Kept {
                    ref_,
                    nodes: vec![eq],
                    in_run: false,
                },
            );
        }
        let mut phs: BTreeMap<String, docx_model::Placeholder> = BTreeMap::new();
        for (i, ph) in list.into_iter().enumerate() {
            let ref_ = format!("{id}/opaque:{}", i + 1);
            have.push(ref_.clone());
            pieces.insert(
                ref_.clone(),
                Kept {
                    ref_: ref_.clone(),
                    nodes: ph.nodes.clone(),
                    in_run: ph.in_run,
                },
            );
            phs.insert(ref_, ph);
        }
        let mut imgs = env.kept_images_in(&part);
        let mut sent: Vec<String> = Vec::new();
        let mut seen: BTreeSet<String> = BTreeSet::new();
        for a in &c.atoms {
            if !is_kept(a) {
                continue;
            }
            let (ref_, display) = a
                .atom_object
                .as_ref()
                .map_or(("", false), |o| (o.ref_.as_str(), o.display));
            let Some(piece) = pieces.get(ref_) else {
                return Err(reject(
                    "not_found",
                    "html",
                    format!("data-ref {ref_} names nothing in paragraph {id}"),
                ));
            };
            if !seen.insert(ref_.to_string()) {
                return Err(reject(
                    "invalid_operation",
                    "html",
                    format!(
                        "{ref_} appears twice in html: existing content is moved, never copied"
                    ),
                ));
            }
            match a.kind {
                AtomKind::AtomEquation => {
                    let (latex, _, _) = docx_math::omml_to_la_te_x(piece.nodes[0]);
                    if !docx_build::same_la_te_x(&latex, &a.text, display) {
                        return Err(reject(
                            "invalid_operation",
                            "html",
                            format!(
                                "equation {ref_}: its LaTeX differs from the document's; change an equation with equation.replace, or leave out data-ref to write a new one"
                            ),
                        ));
                    }
                }
                AtomKind::AtomOpaque => {
                    let ph = phs.get(ref_).cloned().unwrap_or_default();
                    if a.text != docx_model::placeholder_text(&ph)
                        && !docx_build::textless(&ph.kind)
                    {
                        return Err(reject(
                            "invalid_operation",
                            "html",
                            format!(
                                "placeholder {ref_}: its text differs from the document's; the content of a {} is not editable through html",
                                ph.kind
                            ),
                        ));
                    }
                    imgs.check(a, &ph)?;
                }
                _ => {}
            }
            sent.push(ref_.to_string());
        }
        account_for(&have, &sent, &self.delete, "html")?;
        let kept: Vec<KeptNote> = sent
            .iter()
            .filter_map(|ref_| kept_note_of(phs.get(ref_)?, ref_))
            .collect();
        t.read = env.plan_notes(&c, "html", &kept)?;
        let ordered = in_document_order(p, &sent, &pieces);
        // A piece inside a wrapper cannot move out of it, in either mode
        // (contract 7), so this is decided before the mode's refusals.
        if !ordered {
            for ref_ in &sent {
                let k = &pieces[ref_];
                let mut holder = k.nodes[0].parent();
                if k.in_run {
                    holder = holder.and_then(|r| r.parent());
                }
                if holder != Some(p) {
                    return Err(reject(
                        "operation_failed",
                        "html",
                        format!(
                            "{ref_} sits inside a hyperlink or another wrapper and cannot be moved out of its place"
                        ),
                    ));
                }
            }
        }
        let track = env.mode.0 == MODE_TRACK;
        if !ordered && track {
            return Err(reject(
                "refused_in_mode",
                "html",
                "the html moves an equation or placeholder to another place in the paragraph; a move cannot be tracked here: keep their order, or use direct mode",
            ));
        }
        if track {
            // A hyperlink's extent has no revision form: taking a piece out
            // of its link or putting it into one is direct only (rulings
            // B47).
            let hrefs = reads.hrefs()?;
            if moves_link(p, &sent, &pieces, &kept_links(&c.atoms), &hrefs) {
                return Err(reject(
                    "refused_in_mode",
                    "html",
                    "a placeholder cannot be moved out of or into a link as a tracked change; use change_mode direct",
                ));
            }
        }
        if track {
            for d in &self.delete {
                if let Some(ph) = phs
                    .get(&canonical_content_ref(d))
                    .filter(|ph| !track_deletable(ph))
                {
                    return Err(reject(
                        "operation_failed",
                        "delete",
                        format!(
                            "{d} is a {}, which cannot be deleted as a tracked change; deleting a content control, ruby, alternate content or unknown element is direct only",
                            ph.kind
                        ),
                    ));
                }
            }
        }

        // New paragraph properties, checked before anything changes.
        let (styles, fault) = env.read_styles();
        let mut style = String::new();
        if let Some(attrs) = &c.attrs {
            style = docx_build::style_of(attrs);
            // The style the paragraph holds is kept as it is, declared or
            // not (read shows a reference styles.xml lacks; contract 10):
            // only a change to an undeclared style is refused.
            let changes = !style.is_empty() && style != held_style(p);
            if changes && !fault.is_empty() {
                return Err(style_unreadable("html", &style, &fault));
            }
            if changes && !paragraph_style_declared(styles.as_deref(), &style) {
                return Err(reject(
                    "not_found",
                    "html",
                    format!(
                        "style {} (from <{}>) is not a declared paragraph style of the document",
                        q(&style),
                        attrs.tag
                    ),
                ));
            }
            if attrs.css.ok
                && let Err(err) = docx_html::paragraph_properties(&attrs.css.v)
            {
                return Err(reject("invalid_operation", "html", err.to_string()));
            }
        }
        let mut atoms = c.atoms.clone();
        if c.attrs.is_none() {
            atoms = docx_build::with_base(&atoms, &docx_build::shared_format(p));
        }
        let eq_template = equations
            .first()
            .map(|&eq| docx_math::run_properties(eq))
            .unwrap_or_default();
        // What read shows unchanged stays: the children holding only
        // unchanged content keep their bytes (all of them for read's own
        // markup sent back); new runs start from the runs they replace.
        // Tracked, the unchanged words of a run that changes are split off
        // it and kept, so the revision records only the words that change.
        let mut ru = reuse_content(&reads, p, &atoms, &pieces, ordered, track);
        if ru.no_direction {
            return Err(refuse_direction("html", &id));
        }

        let h = t.region(env, p)?;
        if !ru.cuts.is_empty() {
            cut_runs(&h, p, &ru.cuts)?;
            ru = reuse_content(&reads, p, &atoms, &pieces, ordered, track);
        }
        if !ru.same {
            self.replace_whole(
                env,
                &h,
                t,
                &ru.atoms,
                &sent,
                &mut pieces,
                ordered,
                &eq_template,
                &ru,
            )?;
        }
        if let Some(read) = &t.read
            && let Err(err) = read.unreferenced()
        {
            return Err(note_rejection(&err, "html"));
        }
        if let Some(attrs) = &c.attrs {
            replace_paragraph_properties(env, &h, p, attrs, &style, &reads.styles())?;
        }
        for d in &self.delete {
            let ref_ = canonical_content_ref(d);
            env.deleted.borrow_mut().push(ref_);
        }
        Ok(())
    }

    /// replaceWhole is replaceContent, marked as the operation's redline says
    /// (exactRedline) in track mode.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn replace_whole(
        &self,
        env: &Rc<Env>,
        h: &Rc<ooxml_edit::Handle>,
        t: &ReplaceTarget,
        atoms: &[Atom],
        sent: &[String],
        pieces: &mut BTreeMap<String, Kept>,
        ordered: bool,
        eq_template: &str,
        ru: &Reuse,
    ) -> std::result::Result<(), gostd::Error> {
        self.replace_content(env, h, t, atoms, sent, pieces, ordered, eq_template, ru)?;
        let Some(p) = t.p.filter(|_| env.exact()) else {
            return Ok(());
        };
        let skip = docx_model::placeholders(p)
            .0
            .into_iter()
            .filter(|ph| !ph.in_run)
            .flat_map(|ph| ph.nodes)
            .collect();
        env.exact_redline(h, &t.part, p, &[[0, docx_span::read(p).len()]], &skip)
    }

    /// replaceContent replaces the content of the target paragraph (through
    /// h) but what ru keeps with atoms: the pieces sent
    /// (equations and placeholders, by address) stay or move, the rest goes
    /// (as the author's deletion when tracking), and the new content goes in
    /// beside the kept pieces (ordered) or after the old content in the
    /// html's order.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn replace_content(
        &self,
        env: &Rc<Env>,
        h: &Rc<ooxml_edit::Handle>,
        t: &ReplaceTarget,
        atoms: &[Atom],
        sent: &[String],
        pieces: &mut BTreeMap<String, Kept>,
        ordered: bool,
        eq_template: &str,
        ru: &Reuse,
    ) -> std::result::Result<(), gostd::Error> {
        let Some(p) = t.p else {
            return Ok(());
        };
        let (part, id) = (t.part.as_str(), t.id.as_str());
        let reads = t.reads.clone().unwrap_or_else(|| env.part_reads(part));
        let mut keep_nodes: HashMap<Node, bool> = ru.keep.keys().map(|&n| (n, true)).collect();
        let mut moved: Vec<&String> = Vec::new();
        for ref_ in sent {
            if !kept_within(p, pieces[ref_].nodes[0], &ru.keep) {
                moved.push(ref_);
                continue;
            }
            // A piece kept in place stays whole: a complex field's runs
            // after its begin (instruction, result, end) hold no unit of
            // their own for reuseContent to keep.
            keep_nodes.extend(pieces[ref_].nodes.iter().map(|&n| (n, true)));
        }
        let sent = moved;
        let mut keep_list: Vec<Kept> = Vec::new();
        for &ref_ in &sent {
            let mut k = pieces[ref_].clone();
            if k.in_run {
                k.nodes = vec![isolate_object(h, k.nodes[0])?];
                pieces.insert(ref_.clone(), k.clone());
            }
            keep_nodes.extend(k.nodes.iter().map(|&n| (n, true)));
            keep_list.push(k);
        }
        let tail = ru.before.or_else(|| content_end(p));
        // A private copy (t.link set) names only the part's existing links
        // and declares nothing.
        let (next, declare) = match &t.link {
            Some(link) => (link.clone(), false),
            None => (env.story_link(part), true),
        };
        let (links, own_link) = env.reusing_links(&reads, p, next, declare)?;
        delete_live(env, h, p, &keep_nodes, ru.in_.c)?;

        let styles = env.clone();
        let mut opt = docx_build::Options {
            character_style: Some(Rc::new(move |id: &str| styles.character_style(id))),
            link: Some(links),
            link_anchor: Some(docx_build::link_splitter(env.work(), part)),
            own_link: Some(own_link),
            equation_run_properties: eq_template.into(),
            complex_fields: env.mode.0 == MODE_TRACK,
            note: t.note.clone(),
            read_note: t.read_note.clone(),
            ..Default::default()
        };
        if opt.note.is_none() {
            let (notes, no_note) = env.notes_in(part, p, id);
            opt.read_note = Some(read_note_writer(notes.as_ref(), &no_note, t.read.as_ref()));
            opt.note = Some(match notes {
                Some(notes) => Rc::new(move |kind, body: &[Atom]| notes.add(kind, body)),
                None => refuse_note(&no_note),
            });
        }
        let mut place = |container: Node,
                         before: Option<Node>,
                         seg: &[Atom]|
         -> std::result::Result<(), gostd::Error> {
            if seg.is_empty() {
                return Ok(());
            }
            let content = match docx_build::inline(h, container, before, seg, &opt) {
                Ok(content) => content,
                Err(err) => return Err(note_rejection(&err, "html")),
            };
            for g in &content.groups {
                env.reviser().insert(h, g)?;
            }
            Ok(())
        };
        let segs = split_at_kept(atoms);
        let want = kept_links(atoms);
        let wanted = |ref_: &str| want.get(ref_).cloned().unwrap_or_default();
        if !ordered {
            // Direct mode only: the kept pieces move after the old content in
            // the html's order, with the new segments between them.
            for (i, &ref_) in sent.iter().enumerate() {
                place(p, tail, &segs[i])?;
                let k = &pieces[ref_];
                for &n in &k.nodes {
                    match tail {
                        Some(tail) => h.put_before(n, tail)?,
                        None => h.append(p, n)?,
                    }
                }
                let l = wanted(ref_);
                if l.ok {
                    relink_kept(
                        h,
                        env.reviser(),
                        p,
                        k,
                        &l,
                        &segs[i],
                        &segs[i + 1],
                        &*reads.hrefs()?,
                        &opt,
                    )?;
                }
            }
            return place(p, tail, &segs[sent.len()]);
        }
        let hrefs = reads.hrefs()?;
        let (mut tail, mut ru_before, mut ru_in) = (tail, ru.before, ru.in_.c);
        // Splitting a hyperlink can leave ru.before in, or make it, the
        // first half: after is content the place comes before, by which the
        // half that holds it is found once every link is split.
        let last_end = keep_list.last().and_then(|k| k.nodes.last()).copied();
        let after = match (last_end, ru_before) {
            (Some(end), Some(b)) if b != end && within(end, b) => {
                next_kept(b, end, &keep_nodes).zip(b.parent())
            }
            _ => None,
        };
        // A kept piece is in a link only where the html has it in one.
        for (i, k) in keep_list.iter().enumerate() {
            relink_kept(
                h,
                env.reviser(),
                p,
                k,
                &wanted(&k.ref_),
                &segs[i],
                &segs[i + 1],
                &hrefs,
                &opt,
            )?;
        }
        // Each new segment goes just before the kept piece after it, the
        // last after the paragraph's old content; the part of a segment
        // next to a piece kept in a hyperlink that links where it does
        // goes into that hyperlink. Where the wrapper that holds the
        // piece holds kept content on the segment's other side too, the
        // segment goes into the wrapper, right beside the piece.
        // firsts holds the first kept node of each wrapper asked about.
        let mut firsts: HashMap<Node, Option<Node>> = HashMap::new();
        let mut kept_before = |w: Node, n: Node| {
            *firsts
                .entry(w)
                .or_insert_with(|| first_kept(w, &keep_nodes))
                != Some(n)
        };
        for (i, k) in keep_list.iter().enumerate() {
            let first = k.nodes[0];
            let (mut container, mut before) = (p, top_child(p, first));
            if let Some(top) = before.filter(|&top| top != first)
                && (i > 0 && top_child(p, keep_list[i - 1].nodes[0]) == before
                    || kept_before(top, first))
                && let Some(parent) = first.parent()
            {
                (container, before) = (parent, Some(first));
            }
            let link = first
                .parent()
                .filter(|&hl| container == p && is_w(hl, "hyperlink") && hl.parent() == Some(p));
            if let Some(hl) = link {
                let (out, in_) =
                    split_linked(&segs[i], &docx_view::hyperlink_href(hl, &hrefs), true);
                place(p, before, &out)?;
                place(hl, Some(first), &in_)?;
            } else if let Some(hl) = enclosing_link(p, first).filter(|_| container != p) {
                // Inside a link, however deep, the segment is in it as
                // it is: a hyperlink never goes into another. Before the
                // first kept content of the link, only the part that
                // links there goes in; between two, the link is cut
                // around the part that does not.
                let href = docx_view::hyperlink_href(hl, &hrefs);
                let at = top_child(hl, first).unwrap_or(first);
                let seg = if !kept_before(hl, first) {
                    let (out, seg) = split_linked(&segs[i], &href, true);
                    if let Some(parent) = hl.parent() {
                        place_beside_links(&mut place, parent, hl, &out, &hrefs)?;
                    }
                    seg
                } else if links_only(&segs[i], &href) {
                    unlinked(&segs[i], &href)
                } else if at != first && kept_before(at, first) {
                    return Err(err_in_link());
                } else {
                    let (linked, rest) = split_linked(&segs[i], &href, false);
                    let (out, seg) = split_linked(&rest, &href, true);
                    place(hl, Some(at), &linked)?;
                    let right = cut_link(env, h, &mut place, hl, at, &out, &hrefs)?;
                    container = first.parent().unwrap_or(container);
                    if ru_in == Some(hl) {
                        ru_in = Some(right);
                    }
                    seg
                };
                place(container, before, &seg)?;
            } else if container == p {
                // Text linked where a hyperlink right before links (the
                // piece taken out of it, say) goes into it.
                place_beside_links(&mut place, p, before, &segs[i], &hrefs)?;
            } else {
                place(container, before, &segs[i])?;
            }
        }
        if let Some((after, outer)) = after {
            ru_before = top_child(outer, after);
            tail = ru_before;
        }
        if let (Some(_), Some(b)) = (ru_in, ru_before) {
            ru_in = b.parent();
        }
        let mut last = segs[keep_list.len()].clone();
        if let Some(end) = last_end
            && ru_before.is_some_and(|b| b != end && within(end, b))
            && let Some(parent) = end.parent()
        {
            if let Some(hl) = enclosing_link(p, end) {
                let next = ru_before.and_then(|b| next_kept(b, end, &keep_nodes));
                if !next.is_some_and(|next| within(next, hl))
                    && let Some(outer) = hl.parent()
                {
                    // The link ends before the content after.
                    let tail = next
                        .filter(|&next| within(next, outer))
                        .and_then(|next| top_child(outer, next));
                    let href = docx_view::hyperlink_href(hl, &hrefs);
                    let (linked, rest) = split_linked(&last, &href, false);
                    place(parent, docx_model::next_element(end), &linked)?;
                    return place_beside_links(&mut place, outer, tail, &rest, &hrefs);
                }
                let href = docx_view::hyperlink_href(hl, &hrefs);
                if !links_only(&last, &href)
                    && let Some(at) = next.and_then(|next| top_child(hl, next))
                {
                    if within(end, at) {
                        return Err(err_in_link());
                    }
                    let (linked, rest) = split_linked(&last, &href, false);
                    place(parent, docx_model::next_element(end), &linked)?;
                    let (out, seg) = split_linked(&rest, &href, true);
                    let right = cut_link(env, h, &mut place, hl, at, &out, &hrefs)?;
                    return place(right, Some(at), &seg);
                }
                last = unlinked(&last, &href);
            }
            return place(parent, docx_model::next_element(end), &last);
        }
        if let Some(end) = last_end
            && let Some(hl) = end
                .parent()
                .filter(|&hl| is_w(hl, "hyperlink") && hl.parent() == Some(p))
        {
            let (in_, out) = split_linked(&last, &docx_view::hyperlink_href(hl, &hrefs), false);
            place(hl, docx_model::next_element(end), &in_)?;
            last = out;
        }
        match ru_in {
            // A change inside a link goes into it as it is, unlinked.
            Some(c) if ru.in_.link.ok => place(c, ru_before, &unlinked(&last, &ru.in_.link.v)),
            Some(c) => place_beside_links(&mut place, c, ru_before, &last, &hrefs),
            // Text linked where a hyperlink beside the place links goes
            // into it, never into a second hyperlink beside it.
            None => place_beside_links(&mut place, p, tail, &last, &hrefs),
        }
    }
}

/// cutRuns splits the runs of paragraph p (through h) at the all-view
/// offsets cuts (reuse.cuts), each into two runs with its properties: the
/// text, views and formatting stay. A cut span.Isolate refuses (inside an
/// alternate content, an unknown element, nested text) is left out, and
/// that run is rewritten whole.
pub(crate) fn cut_runs(
    h: &ooxml_edit::Handle,
    p: Node,
    cuts: &[i64],
) -> std::result::Result<(), gostd::Error> {
    for &c in cuts {
        if let Err(err) = docx_span::isolate(
            h,
            docx_span::Span {
                para: p,
                start: c,
                end: c,
            },
            None,
        ) {
            let left_out = err.is(&docx_span::err_alternate_content())
                || err.is(&docx_span::err_nested_leaf())
                || err.is(&docx_span::err_unknown())
                || err.is(&docx_span::err_run_order());
            if !left_out {
                return Err(err);
            }
        }
    }
    Ok(())
}

/// isKept reports whether atom a sends back existing content.
pub(crate) fn is_kept(a: &Atom) -> bool {
    a.kind == AtomKind::AtomOpaque
        || a.kind == AtomKind::AtomEquation
            && a.atom_object.as_ref().is_some_and(|o| !o.ref_.is_empty())
}

/// trackDeletable reports whether a placeholder can be deleted as a
/// tracked change: its runs go into w:del (an object of a run, a complex
/// field) or are deleted inside it (a simple field).
pub(crate) fn track_deletable(ph: &docx_model::Placeholder) -> bool {
    ph.in_run || ph.kind == "field"
}

/// replaceBlocker is docxdriver's paragraph_blocker, less what the
/// placeholders now keep and the author's own pending insertions: a
/// comment range or reference, or another author's tracked change in the
/// content (paragraph-mark revisions concern the break and
/// stay): the refusal it makes, nil for none.
pub(crate) fn replace_blocker(p: Node, author: &str) -> Option<Refusal> {
    fn walk(c: Node, author: &str, depth: i64) -> Option<Refusal> {
        if depth > ooxml_tree::MAX_DEPTH {
            return None;
        }
        for n in c.elements() {
            let label = if is_w(n, "pPr") || is_w(n, "p") {
                None
            } else if is_w(n, "commentRangeStart")
                || is_w(n, "commentRangeEnd")
                || is_w(n, "commentReference")
            {
                Some(refuse_comment())
            } else if is_w(n, "ins") && docx_model::attr_or(n, "author") == author {
                // The author's own pending insertion is edited, not
                // revised (Word's rule; the Reviser removes what it
                // deletes there).
                walk(n, author, depth + 1)
            } else if docx_model::is_rev_ins(n) || docx_model::is_rev_del(n) || is_w(n, "rPrChange")
            {
                Some(refuse_revision())
            } else {
                walk(n, author, depth + 1)
            };
            if label.is_some() {
                return label;
            }
        }
        None
    }
    walk(p, author, 0)
}

/// holds_comment reports whether paragraph p's content holds the range or the
/// reference of a comment.
fn holds_comment(p: Node) -> bool {
    let comment = ["commentRangeStart", "commentRangeEnd", "commentReference"];
    let held = docx_model::descendants(p, &mut |n| comment.iter().any(|c| is_w(n, c)));
    !held.is_empty()
}

/// inDocumentOrder reports whether sent lists its addresses in the order
/// their content has in the paragraph. Equations and placeholders are
/// numbered separately, so the order is the nodes'.
pub(crate) fn in_document_order(p: Node, sent: &[String], pieces: &BTreeMap<String, Kept>) -> bool {
    let mut pos: HashMap<Node, i64> = HashMap::new();
    p.walk(&mut |n| {
        let i = pos.len() as i64;
        pos.insert(n, i);
        true
    });
    let mut last = -1;
    for ref_ in sent {
        let at = pieces
            .get(ref_)
            .and_then(|k| pos.get(k.nodes.first()?))
            .copied()
            .unwrap_or(0);
        if at < last {
            return false;
        }
        last = at;
    }
    true
}

/// splitAtKept splits atoms at the kept pieces: n kept pieces give n+1
/// segments of new content.
pub(crate) fn split_at_kept(atoms: &[Atom]) -> Vec<Vec<Atom>> {
    let mut out = Vec::new();
    let mut seg = Vec::new();
    for a in atoms {
        if is_kept(a) {
            out.push(std::mem::take(&mut seg));
        } else {
            seg.push(a.clone());
        }
    }
    out.push(seg);
    out
}

/// keptWithin reports whether n, inside paragraph p, is kept or lies in
/// a kept element (keep: what reuseContent keeps).
pub(crate) fn kept_within(p: Node, n: impl Into<Option<Node>>, keep: &HashMap<Node, bool>) -> bool {
    let mut n = n.into();
    while let Some(c) = n.filter(|&c| c != p) {
        if keep.get(&c) == Some(&true) {
            return true;
        }
        n = c.parent();
    }
    false
}

/// topChild is the child of p that holds n.
pub(crate) fn top_child(p: Node, n: impl Into<Option<Node>>) -> Option<Node> {
    let mut n = n.into();
    while let Some(c) = n {
        let parent = c.parent();
        if parent == Some(p) {
            break;
        }
        n = parent;
    }
    n
}

/// firstKept returns the first kept node (keep) in wrapper w, w itself
/// left out, if any.
fn first_kept(w: Node, keep: &HashMap<Node, bool>) -> Option<Node> {
    let mut first = None;
    w.walk(&mut |c| {
        if first.is_none() && c != w && keep.get(&c) == Some(&true) {
            first = Some(c);
        }
        first.is_none()
    });
    first
}

/// nextKept returns the first kept node (keep) of w after its kept node
/// n, if any.
fn next_kept(w: Node, n: Node, keep: &HashMap<Node, bool>) -> Option<Node> {
    let (mut next, mut past) = (None, false);
    w.walk(&mut |c| {
        if c == n {
            past = true;
            return false;
        }
        if past && next.is_none() && keep.get(&c) == Some(&true) {
            next = Some(c);
        }
        next.is_none()
    });
    next
}

/// contentEnd is where content added after a paragraph's old content goes:
/// the element after its last content child (a run, a wrapper, an
/// equation: not properties or a marker), nil for its end; for a
/// paragraph without content, its first child after w:pPr (typed.rs
/// content_insert_point).
pub(crate) fn content_end(p: Node) -> Option<Node> {
    let elements = p.elements();
    let content = |ch: Node| {
        !matches!(classify(ch), LeafKind::KindProps | LeafKind::KindMarker) && !is_w(ch, "p")
    };
    match elements.iter().rev().find(|&&ch| content(ch)) {
        Some(&last) => docx_model::next_element(last),
        None => elements.into_iter().find(|&ch| !is_w(ch, "pPr")),
    }
}

/// isolateObject splits the run around obj, an object inside it, so that
/// obj stands in a run of its own (the run's properties copied to each
/// half), and returns that run.
pub(crate) fn isolate_object(
    h: &ooxml_edit::Handle,
    obj: Node,
) -> std::result::Result<Node, gostd::Error> {
    let Some(mut r) = obj.parent() else {
        return Ok(obj);
    };
    let index = |r: Node| {
        r.children()
            .iter()
            .position(|&ch| ch == obj)
            .map_or(-1, |i| i as i64)
    };
    let before = r
        .children()
        .into_iter()
        .take_while(|&ch| ch != obj)
        .any(|ch| is_element(ch) && !is_w(ch, "rPr"));
    if before {
        r = h.split_at(r, index(r), Some(&mut |n| is_w(n, "rPr")))?;
    }
    let after = r
        .children()
        .into_iter()
        .skip_while(|&ch| ch != obj)
        .skip(1)
        .any(is_element);
    if after {
        h.split_at(r, index(r) + 1, Some(&mut |n| is_w(n, "rPr")))?;
    }
    Ok(r)
}

/// deleteLive records the deletion of the live content of container c
/// (the paragraph, or a wrapper in it) but the kept nodes: runs and
/// equations go into the author's w:del, a complex field's character
/// and code runs with its result (a field not kept goes whole, and
/// model.Placeholders refuses a paragraph holding part of one);
/// hyperlinks, fields, smart tags, custom XML, bidi wrappers and the
/// author's own pending insertions (replaceBlocker refuses another's) are
/// descended into, and what an insertion holds is removed, not marked
/// (revise.Reviser.Delete); a content control,
/// ruby, alternate content or unknown element (a placeholder delete
/// lists) is removed outright, which track mode refused beforehand.
/// Markers and properties stay. Directly, a wrapper holding no kept node
/// goes with its content, unless it is or holds into, the wrapper the new
/// content goes into (reuse.in; nil for none).
pub(crate) fn delete_live(
    env: &Env,
    h: &Rc<ooxml_edit::Handle>,
    c: Node,
    keep: &HashMap<Node, bool>,
    into: impl Into<Option<Node>>,
) -> std::result::Result<(), gostd::Error> {
    let into = into.into();
    'again: loop {
        for n in c.elements() {
            if keep.get(&n) == Some(&true) || is_w(n, "pPr") || is_w(n, "p") {
                continue;
            }
            if is_w(n, "r") || is_local(n, "oMath") || is_local(n, "oMathPara") {
                if only_props(n) && !field_code(n) {
                    continue;
                }
                env.reviser().delete(h, &[n])?;
            } else if descended(n) {
                if env.mode.0 == MODE_DIRECT
                    && !holds_any(n, keep)
                    && !into.is_some_and(|into| within(into, n))
                {
                    // Directly, the wrapper goes with its content; its markers
                    // (a bookmark inside a link, or inside a wrapper in it)
                    // and content outside a run (B89) stay, in its place.
                    for m in stray_in(n) {
                        h.put_before(m, n)?;
                    }
                    h.remove_node(n)?;
                    continue;
                }
                if is_w(n, "fldSimple") {
                    // Tracked, a deleted simple field is its complex field
                    // runs (a w:del holds runs).
                    expand_simple_field(h, n)?;
                    continue 'again;
                }
                delete_live(env, h, n, keep, into)?;
            } else if is_w(n, "sdt")
                || is_w(n, "ruby")
                || is_local(n, "AlternateContent")
                || classify(n) == LeafKind::KindUnknown
            {
                h.remove_node(n)?;
            }
        }
        return Ok(());
    }
}

/// descended reports whether n is a wrapper deleteLive goes into: a
/// hyperlink, a simple field, a smart tag, custom XML, a bidi wrapper or
/// an insertion.
fn descended(n: Node) -> bool {
    [
        "hyperlink",
        "fldSimple",
        "smartTag",
        "customXml",
        "dir",
        "bdo",
        "ins",
    ]
    .iter()
    .any(|local| is_w(n, local))
}

/// strayIn returns the markers and the content outside a run in wrapper n
/// and in the wrappers in it (descended), in document order.
fn stray_in(n: Node) -> Vec<Node> {
    let mut out = Vec::new();
    n.walk(&mut |m| {
        if m == n {
            return true;
        }
        if classify(m) == LeafKind::KindMarker
            || docx_model::shown_as(m, false) == docx_model::Shown::ShownStray
        {
            out.push(m);
            return false;
        }
        descended(m)
    });
    out
}

/// holdsAny reports whether n holds one of the kept nodes.
pub(crate) fn holds_any(n: Node, keep: &HashMap<Node, bool>) -> bool {
    let mut found = false;
    n.walk(&mut |c| {
        found = found || keep.get(&c) == Some(&true);
        !found
    });
    found
}

/// fieldCode reports whether run r holds a complex field's character
/// (w:fldChar) or code (w:instrText): it is part of a field, and goes
/// when the field does.
pub(crate) fn field_code(r: Node) -> bool {
    child_w(r, "fldChar").is_some() || child_w(r, "instrText").is_some()
}

/// onlyProps reports whether run r holds nothing but properties and
/// markers (a bookmark's run, a field's code): it is not content.
pub(crate) fn only_props(r: impl Into<Option<Node>>) -> bool {
    let Some(r) = r.into().filter(|&r| is_w(r, "r")) else {
        return false;
    };
    r.elements()
        .into_iter()
        .all(|ch| matches!(classify(ch), LeafKind::KindProps | LeafKind::KindMarker))
}

/// replaceParagraphProperties gives p the style and paragraph CSS of the
/// html's block element where they differ from what it has, as one
/// tracked property change. A property p does not set directly whose
/// value is the one it inherits under that style is not written
/// (withoutInherited); one read shows on p that the block element leaves
/// out is removed, so p inherits it (omittedProperties, rulings B10). styles
/// are the document's, loaded once for the operation.
pub(crate) fn replace_paragraph_properties(
    env: &Env,
    h: &Rc<ooxml_edit::Handle>,
    p: Node,
    a: &docx_html::ParaAttrs,
    style: &str,
    styles: &docx_view::Styles,
) -> std::result::Result<(), gostd::Error> {
    let current = held_style(p);
    let mut style = style.to_string();
    if style.is_empty()
        && !current.is_empty()
        && styles.default_paragraph_style() == Some(current.as_str())
    {
        // read does not name the default paragraph style: html naming
        // no style leaves a w:pStyle naming it as it is.
        style = current.clone();
    }
    let has = !style.is_empty();
    let mut css = String::new();
    if a.css.ok || a.indent_chars.ok {
        let own = without_inherited(&a.css.v, p, &styles.inherited_paragraph(&style, has));
        let own = without_shown_indent(
            &own,
            &styles.resolved_paragraph(&style, has, child_w(p, "pPr")),
        );
        let chars = without_shown_chars(
            a.indent_chars.v,
            &styles.resolved_indent_chars(&style, has, child_w(p, "pPr")),
        );
        // The CSS was checked before any change.
        css = docx_html::paragraph_properties_with(
            &own,
            chars,
            Some(&|n: &str| docx_model::side(p, n).to_string()),
        )
        .unwrap_or_default();
    }
    let omitted = omitted_properties(a, p, styles, &style, has);
    if style == current && css.is_empty() && omitted.is_empty() {
        return Ok(());
    }
    let ppr = h.ensure_in(p, &docx_edit::w("pPr"))?;
    env.reviser().property(h, ppr, &mut || {
        remove_properties(h, ppr, &omitted)?;
        if style != current {
            if style.is_empty() {
                if let Some(ps) = child_w(ppr, "pStyle") {
                    h.remove_node(ps)?;
                }
            } else {
                set_style(h, p, &style)?;
            }
        }
        if css.is_empty() {
            return Ok(());
        }
        let ns = BTreeMap::from([("w".to_string(), docx_model::NSW.to_string())]);
        let nodes = h.workspace().parse(ppr, css.as_bytes(), &ns)?;
        let chars = styles.inherited_indent_chars(&style, has);
        for n in nodes {
            if let Some(old) = child_w(ppr, n.local()) {
                merge_attrs(h, old, n, &chars)?;
                continue;
            }
            h.place_new(ppr, n)?;
            docx_build::class_lengths(h, n)?;
            if is_w(n, "ind") {
                for local in ["left", "right", "start", "end", "firstLine", "hanging"] {
                    if attr(n, local).is_some() {
                        written_indent_form(h, n, local, &chars)?;
                    }
                }
            }
        }
        Ok(())
    })?;
    env.sync_adoption(h.part(), p)
}

/// heldStyle returns the style id paragraph p's own w:pStyle names, or
/// "" when it names none.
pub(crate) fn held_style(p: Node) -> String {
    docx_model::paragraph_style(p)
        .unwrap_or_default()
        .into_owned()
}

/// mergeAttrs gives the existing property element old the attribute
/// values of n that differ from its own, keeping its other attributes: an
/// echo of read's CSS changes nothing. An exact line height read shows
/// in points is the same as an at-least one of the same height (read
/// writes both as points). An indent n holds is one whose shown value
/// changes (withoutShownIndent), so it is written even where old's twips
/// attribute already holds it (a character unit overrode them); it
/// replaces the attributes that state it another way and cancels a
/// character unit the paragraph inherits (writtenIndentForm, chars from
/// view.InheritedIndentChars). A length (build.ParagraphLength) is compared
/// by value, not text: one held as "18pt" is the 360 twips the html
/// gives, and stays as stored; a changed one is written in the form old
/// holds it in (model.FormatTwips). An alignment of start is left's other
/// name, as read shows it, and end right's (model.SideOf), so either
/// stays. A multiple (a w:line with no rule) drops
/// a rule other than auto, so the element never says two things about
/// one property.
pub(crate) fn merge_attrs(
    h: &ooxml_edit::Handle,
    old: Node,
    n: Node,
    chars: &[String],
) -> std::result::Result<(), gostd::Error> {
    let ind = is_w(old, "ind");
    for a in n.attrs() {
        let local = a.name.split_once(':').map_or(a.name, |(_, local)| local);
        let mut value = a.value.to_string();
        let held = attr(old, local);
        let v = held.as_deref().unwrap_or("");
        if docx_build::paragraph_length(old.local(), local)
            && let Some(t) = docx_model::twips_measure(&a.value)
        {
            value = docx_model::format_twips(v, held.is_some(), docx_model::is_strict(old), t);
        }
        let same = held.is_some() && v == value;
        if held.is_some()
            && !ind
            && (same
                || local == "lineRule" && v != "auto"
                || is_w(old, "jc") && docx_model::side_of(v) == docx_model::side_of(&value))
        {
            continue;
        }
        if !same {
            h.set_node_attr(old, &qname(old, local), &value)?;
        }
        if ind {
            written_indent_form(h, old, local, chars)?;
        }
    }
    if !is_w(old, "spacing") || attr(n, "line").is_none() || attr(n, "lineRule").is_some() {
        return Ok(());
    }
    if attr(old, "lineRule").is_some_and(|v| v != "auto") {
        return h.remove_node_attr(old, &qname(old, "lineRule"));
    }
    Ok(())
}
