use crate::*;
use docx_build as build;
use docx_build::Para;
use docx_html as html;
use docx_model as model;
use ooxml_ctypes as ctypes;
use ooxml_tree::Node;
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;

/// LinkFn gives the relationship id of an external hyperlink to a target
/// (build.Options.Link).
pub(crate) type LinkFn = docx_build::LinkFn;

/// MakeFn adds a new paragraph with a Para's content to a story, before a
/// node or at the end, and returns it and the groups of its content that
/// one revision may hold.
pub(crate) type MakeFn<'a> =
    &'a mut dyn FnMut(Option<Node>, &Para) -> gostd::Result<(Node, Vec<Vec<Node>>)>;

impl Env {
    /// setStory is header.set and footer.set (headers.rs set_chrome_typed):
    /// the section's story of kind gets html's paragraphs as its whole
    /// content, in an existing story or a new one. The html accounts for the
    /// story's equations and placeholders (contract section 7, addresses
    /// counted across the story); kept ones move into the new paragraphs
    /// (equations are copied in track mode, the old one deleted with its
    /// paragraph). kind first turns the section's title page on (a tracked
    /// section property change); kind even turns the document's even and odd
    /// headers on, direct only (Word records no revision for a setting).
    ///
    /// Direct mode replaces the story's content. Track mode lays the change
    /// out so that accept-all leaves exactly the new content and reject-all
    /// the old (docxdriver's tracked_story): old paragraphs' content deleted
    /// and every old mark but the last; new paragraphs inserted before the
    /// last old one, the last new one's content joined into it with its
    /// properties recorded in a w:pPrChange. A new story's reference cannot
    /// be tracked, so rejecting leaves it empty (KeepsAdditions).
    pub(crate) fn set_story(
        self: &Rc<Self>,
        c: &Chrome,
        at: Option<&SectionAddress>,
        k: Option<&ChromeKind>,
        src: &str,
        del: &[String],
    ) -> gostd::Result<()> {
        let kind = kind_of(k);
        let word = c.word;
        let (sect, n) = self.story_section(at)?;
        let not_read = |err: gostd::Error| {
            unreadable(
                "at",
                format!("section {n}'s {kind} {word} cannot be read"),
                fault_text(&err),
            )
        };
        // read's own markup of the story sent back as it is writes nothing
        // (rulings R2, R4), whatever it holds that the html input does not
        // build in a story (a table and its style attribute): it is compared
        // with what read shows before it is parsed.
        let (mut read, read_part, same) = self.sent_back_as_read(sect, c, kind, src, del);
        if same {
            return Ok(());
        }
        // A table read shows of the story is sent back as read shows it and
        // kept whole; the html around it is the story's paragraphs (ruling
        // B40).
        let op = format!("{word}.set");
        let (mut paras, tables) = split_story_tables(&op, &read.html, src)?;
        if paras.is_empty() && tables.gaps.is_empty() {
            paras = vec![Para {
                attrs: html::ParaAttrs {
                    tag: "p".into(),
                    ..Default::default()
                },
                ..Default::default()
            }];
        }
        let track = self.mode.0 == MODE_TRACK;
        if track && kind == "even" && !self.settings_on("evenAndOddHeaders") {
            return Err(reject(
                "refused_in_mode",
                "kind",
                format!(
                    "{op} kind even cannot be tracked while even and odd headers are off: turning them on changes a document setting (w:evenAndOddHeaders) that Word records no revision for; run document.set_even_odd_headers in a direct plan first"
                ),
            ));
        }
        let mut part = None;
        let ref_ = story_ref(sect, c, kind);
        if let Some(ref_) = ref_ {
            part = self.story_part(ref_)?;
            if part.is_none() {
                return Err(reject(
                    "unreadable_target",
                    "at",
                    format!(
                        "section {n}'s {kind} {word} reference does not resolve to a part of the package"
                    ),
                ));
            }
        }

        // What the old story holds, and what the html sends back.
        let mut id = build::Existing::default();
        let mut have = Vec::new();
        // shown are the addresses read shows for the story's equations and
        // placeholders (readStory); a new story has none.
        let mut shown = BTreeMap::new();
        // untracked names the first story child the tracked layout cannot
        // hold (a table, a content control).
        let mut untracked = None;
        // keptRefs are the equations and placeholders of the tables the html
        // sent back, kept with them.
        let mut kept_refs = Vec::new();
        if let Some(part) = &part {
            let root = self.story_root(part).map_err(not_read)?;
            if read_part.as_ref() != Some(part) {
                read = self.read_story(part).map_err(not_read)?;
            }
            shown = read.refs;
            let (eqs, phs, order) = story_content_refs(root, &shown);
            if !tables.gaps.is_empty() {
                kept_refs = kept_table_refs(&eqs, &phs, &order);
            }
            have = order;
            for (ref_, e) in eqs {
                let (latex, _, _) = docx_math::omml_to_la_te_x(e);
                id.equations.0.insert(
                    ref_,
                    build::Equation {
                        node: e,
                        la_te_x: latex,
                    },
                );
            }
            id.placeholders = phs;
            // A table sent back is kept, not tracked (ruling B40).
            let kept_table = |ch| model::is_w(ch, "tbl") && !tables.gaps.is_empty();
            untracked = root
                .elements_seq()
                .find(|ch| !is_paragraph_or_marker(*ch) && !kept_table(*ch))
                .map(|ch| ch.local());
        }
        let mut sent = kept_refs.clone();
        sent.extend(kept_atoms(&paras).map(ref_of));
        // delete names content by the address read shows (ruling B42).
        let given = del;
        let del = story_deletes(&op, del, &shown, &kept_refs)?;
        account_for(&have, &sent, &del, "html")?;
        // An image sent back is named by the src read gave it (ruling B41).
        let mut imgs = self.kept_images_in(part.as_deref().unwrap_or(""));
        for a in kept_atoms(&paras) {
            imgs.check(
                a,
                id.placeholders
                    .get(&ref_of(a))
                    .unwrap_or(&Default::default()),
            )?;
        }
        let mut lists = self.story_lists(&paras, None)?;
        // A new equation takes the formatting of the story's first.
        let eq_template = have
            .iter()
            .find_map(|ref_| id.equations.0.get(ref_))
            .map(|e| docx_math::run_properties(e.node))
            .unwrap_or_default();
        let env = self.clone();
        let mut opt = build::Options {
            character_style: Some(Rc::new(move |id: &str| env.character_style(id))),
            identity: Some(Rc::new(id)),
            equation_run_properties: eq_template,
            complex_fields: track,
            ..Default::default()
        };
        if track {
            // Tracked, a story that the html leaves as it is records nothing, as
            // directly (rulings B21, R2): read's own markup sent back is a no-op,
            // its kept placeholders and content controls included.
            if let Some(part) = &part
                && del.is_empty()
                && (kind != "first" || title_page_on(sect))
                && self.story_unchanged(part, &paras, &opt, &shown, &tables)
            {
                return Ok(());
            }
            if let Some(untracked) = untracked {
                return Err(reject(
                    "refused_in_mode",
                    "html",
                    format!(
                        "{op} cannot be tracked here: the current story holds a {untracked}, and only paragraphs are tracked in a header or footer; use a direct plan"
                    ),
                ));
            }
        }
        if !track
            && let Some(part) = &part
            && del.is_empty()
            && (kind != "first" || title_page_on(sect))
            && self.story_revised(part)
            && self.story_unchanged(part, &paras, &opt, &shown, &tables)
        {
            return Ok(());
        }
        // The op names this section's story: a part another reference names
        // too is copied for it before anything in it changes.
        if let (Some(ref_), Some(part)) = (ref_, &part)
            && self.shared_story(ref_, part)?
            && (!del.is_empty() || !self.story_unchanged(part, &paras, &opt, &shown, &tables))
        {
            return self.on_own_story(c, sect, ref_, part, || self.set_story(c, at, k, src, given));
        }

        self.story_styles(&paras, part.as_deref())?;
        let sh = self.section_handle(sect)?;
        if kind == "first" {
            self.title_page(&sh, sect)?;
        }
        if kind == "even" && !track {
            self.even_and_odd()?;
        }
        let part = match part {
            Some(part) => part,
            None => self.new_story(&sh, sect, c, kind)?,
        };
        let root = self.story_root(&part)?;
        opt.link = Some(self.story_link(&part));
        opt.link_anchor = Some(build::link_splitter(self.work(), &part));
        self.fill_story(
            &self.story(&part, root),
            &part,
            root,
            &paras,
            &opt,
            &mut lists,
            track,
            None,
            &shown,
            &tables,
        )?;
        self.story_ids(&part, root)?;
        self.deleted.borrow_mut().extend(del);
        Ok(())
    }

    /// story_ids gives the paragraphs the plan made in story root of part the
    /// ids they lack, by which find lists them and later operations name them.
    fn story_ids(&self, part: &str, root: Node) -> gostd::Result<()> {
        let ws = self.work();
        let made: Vec<Node> = model::descendants(root, &mut |n| model::is_w(n, "p"))
            .into_iter()
            .filter(|&p| ws.core().created(p) && model::attr(p, "paraId").is_none())
            .collect();
        if made.is_empty() {
            return Ok(());
        }
        let w14 = docx_edit::w14();
        ws.core()
            .ensure_root_namespace(part, w14.prefix, w14.uris[0], true)?;
        let ids = ws.para_ids(part, self.index, 1, made.len() as i64)?;
        for (&p, id) in made.iter().zip(&ids) {
            ws.core()
                .set_created_attr(p, &format!("{}:paraId", w14.prefix), id)?;
        }
        Ok(())
    }

    /// story_styles gives the document the built-in styles paras names and it
    /// lacks (provide_style). Another style it does not define is refused,
    /// unless a paragraph of the story in part names it already.
    fn story_styles(&self, paras: &[Para], part: Option<&str>) -> gostd::Result<()> {
        let (styles, _) = self.read_styles();
        // The styles that need no more looking at: those the document
        // defines, "" and those seen here.
        let mut known: HashSet<String> = paragraph_styles(styles.as_deref())
            .into_iter()
            .map(|s| model::attr_or(s, "styleId").into_owned())
            .collect();
        known.insert(String::new());
        // The styles the story's paragraphs name, collected when first asked.
        let mut named: Option<HashSet<String>> = None;
        for p in paras {
            let id = build::style_of(&p.attrs);
            if !known.insert(id.to_string()) || self.provide_style("html", &id, "paragraph")? {
                continue;
            }
            let named = match &mut named {
                Some(named) => named,
                none => none.insert(self.story_style_names(part)?),
            };
            if !named.contains(&*id) {
                return Err(self.undeclared("html", &id, &format!(" (from <{}>)", p.attrs.tag)));
            }
        }
        Ok(())
    }

    /// story_style_names are the paragraph styles the story in part names;
    /// none without a part.
    fn story_style_names(&self, part: Option<&str>) -> gostd::Result<HashSet<String>> {
        let mut names = HashSet::new();
        if let Some(part) = part {
            self.story_root(part)?.walk(&mut |n| {
                if model::is_w(n, "pStyle") {
                    names.insert(model::attr_or(n, "val").into_owned());
                }
                true
            });
        }
        Ok(names)
    }

    /// fillStory gives story root of part (held by h) paras as its whole
    /// content (setStory): paragraph by paragraph where the story pairs with
    /// the html (keepStory, which link serves), else through the tracked
    /// layout, or, directly, outright when the layout cannot hold the story.
    /// shown are the addresses read shows for the story's equations and
    /// placeholders (readStory).
    /// tables are the story's tables the html sent back (splitStoryTables),
    /// which keepStory keeps whole or refuses. A story written anew that had
    /// a text direction reports it lost (lostDirection).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn fill_story(
        self: &Rc<Self>,
        h: &Rc<ooxml_edit::Handle>,
        part: &str,
        root: Node,
        paras: &[Para],
        opt: &docx_build::Options,
        lists: &mut docx_build::Lists,
        track: bool,
        link: Option<LinkFn>,
        shown: &BTreeMap<String, String>,
        tables: &StoryTables,
    ) -> gostd::Result<()> {
        // Directly, the story's tracked changes go with it, as it is replaced
        // whole. It is then written anew where track mode, which leaves them,
        // has to: a paragraph that held one is not edited in place.
        let anew = !track && settle_story(h, root)? && trackable(&root.elements(), paras);
        if !anew && self.keep_story(h, part, root, paras, lists, link, shown, Some(tables))? {
            return Ok(());
        }
        // A story that pairs keeps its placeholders where they are, in either
        // mode (keepStory); the tracked layout below would move them into new
        // paragraphs, which cannot be tracked (rulings R9, B40).
        if track && let Some(ref_) = kept_placeholder_in(paras) {
            return Err(reject(
                "refused_in_mode",
                "html",
                format!(
                    "{} keeps placeholder {ref_} in a story it cannot edit paragraph by paragraph: moving existing content into a new paragraph cannot be tracked; use a direct plan, or list it in delete",
                    tables.name()
                ),
            ));
        }
        if let Some(lost) = lost_direction(tables.name(), part, root) {
            self.hazards.borrow_mut().push(lost);
        }
        let olds = root.elements();
        let ns = BTreeMap::from([("w".to_string(), model::NSW.to_string())]);
        let mut make = |before: Option<Node>, para: &Para| {
            let p = one_parsed(
                h.workspace().parse(root, b"<w:p/>", &ns),
                "ops: a new paragraph did not parse",
            )?;
            h.place_at(root, p, before).map_err(|err| {
                if !err.is(&ooxml_edit::err_not_a_child()) {
                    return err;
                }
                let msg = format!("{} cannot write the story", tables.name());
                unreadable("", msg, root_fault(part, None, "root element"))
            })?;
            let refused = |err: gostd::Error| build_rejection(&err, "html");
            build::properties(h, p, &para.attrs).map_err(refused)?;
            lists.apply(h, p, &para.attrs).map_err(refused)?;
            let content = build::inline(h, p, None, &para.atoms, opt).map_err(refused)?;
            Ok((p, content.groups))
        };
        // The tracked layout serves direct mode too (the Reviser accepts what
        // it authored), so others' pending revisions in the story stay as
        // they are; only a story the layout cannot hold (a table, a content
        // control, a kept placeholder) is replaced outright, direct only.
        if !track && !trackable(&olds, paras) {
            for para in paras {
                make(None, para)?;
            }
            for o in olds {
                h.remove_node(o)?;
            }
            return Ok(());
        }
        self.track_story(h, &olds, paras, Some(&mut make))
    }

    /// story_revised reports whether the content of story part holds a tracked
    /// change.
    fn story_revised(&self, part: &str) -> bool {
        self.story_root(part).is_ok_and(|root| {
            root.elements()
                .into_iter()
                .any(|p| !docx_revise::content_revisions(p).is_empty())
        })
    }

    /// storyUnchanged reports whether setting story part's content to paras
    /// directly leaves the story's bytes as they are: it makes the
    /// replacement on a private copy of the part's root (core.Private, a
    /// direct revise.Reviser, links only to relationships the part has, no
    /// new list definition), as paragraph.replace's unchanged does. A
    /// refusal or failure there is false: the real run decides. shown
    /// are the addresses read shows (readStory); tables the tables the html
    /// sent back (splitStoryTables).
    pub(crate) fn story_unchanged(
        self: &Rc<Self>,
        part: &str,
        paras: &[Para],
        opt: &docx_build::Options,
        shown: &BTreeMap<String, String>,
        tables: &StoryTables,
    ) -> bool {
        let Ok(root) = self.story_root(part) else {
            return false;
        };
        let orig = root.bytes();
        let Some(copy) = ooxml_tree::parse(&orig).ok().and_then(|doc| doc.root()) else {
            return false;
        };
        let h = ooxml_edit::private(&docx_edit::format(), copy);
        let orig = match self.mode.0 == MODE_TRACK || settle_story(&h, copy).is_err() {
            true => orig,
            // Its tracked changes alone are not what the html changes.
            false => copy.bytes(),
        };
        let Ok(mut lists) = self.story_lists(
            paras,
            Some(Rc::new(|_, _| {
                Err(gostd::errorf!("ops: a new list is never unchanged"))
            })),
        ) else {
            return false;
        };
        let private = Rc::new(Env {
            mode: ChangeMode(MODE_DIRECT.into()),
            rev: Some(docx_revise::new(
                &self.author,
                self.now,
                docx_revise::Mode::Direct,
            )),
            deleted: Default::default(),
            renamed: Default::default(),
            hazards: Default::default(),
            created: Default::default(),
            ..(**self).clone()
        });
        let link = self.existing_link(part);
        let opt = build::Options {
            complex_fields: false,
            link: Some(link.clone()),
            link_anchor: Some(build::link_splitter(self.work(), part)),
            ..opt.clone()
        };
        private
            .fill_story(
                &h,
                part,
                copy,
                paras,
                &opt,
                &mut lists,
                false,
                Some(link),
                shown,
                tables,
            )
            .is_ok()
            && private.reviser().finish().is_ok()
            && copy.bytes() == orig
    }

    /// trackStory lays a tracked story replacement out (see setStory); make
    /// may be None when paras is empty.
    pub(crate) fn track_story(
        &self,
        h: &Rc<ooxml_edit::Handle>,
        olds: &[Node],
        paras: &[Para],
        make: Option<MakeFn>,
    ) -> gostd::Result<()> {
        let old_ps: Vec<Node> = olds
            .iter()
            .copied()
            .filter(|o| model::is_w(*o, "p"))
            .collect();
        for (i, &o) in old_ps.iter().enumerate() {
            expand_simple_fields(h, o)?;
            if let Err(err) = self.reviser().delete_content(h, o) {
                if err.is(&docx_revise::err_structured_tag()) {
                    return Err(reject(
                        "refused_in_mode",
                        "html",
                        "a paragraph of the current story holds a content control, which a tracked deletion cannot hold; use a direct plan",
                    ));
                }
                return Err(err);
            }
            self.reviser().settle_mark(h, o)?;
            if i + 1 < old_ps.len() && model::paragraph_mark_del(o).is_none() {
                self.reviser().mark_paragraph(h, o, "del")?;
            }
        }
        let Some(make) = make else { return Ok(()) };
        let last = old_ps.last().copied();
        for (i, para) in paras.iter().enumerate() {
            let (p, groups) = make(last, para)?;
            for g in &groups {
                self.reviser().insert(h, g)?;
            }
            if i + 1 < paras.len() {
                self.reviser().mark_paragraph(h, p, "ins")?;
            } else if let Some(last) = last {
                // The last new paragraph's content joins the last old one,
                // which takes its properties (its own in a w:pPrChange).
                for ch in p.elements() {
                    if !model::is_w(ch, "pPr") {
                        h.append(last, ch)?;
                    }
                }
                if !self.reviser().adopt_properties(h, last, p)? {
                    return Err(reject_pending(
                        "html",
                        "the last paragraph of the current story has another author's pending property change (w:pPrChange); accept or reject it first",
                    ));
                }
                h.remove_node(p)?;
            }
        }
        Ok(())
    }

    /// titlePage turns section sect's title page on (w:titlePg), a tracked
    /// section property change in track mode; nothing when it is on. A
    /// w:titlePg it makes is marked implied (dropTitlePage).
    pub(crate) fn title_page(&self, h: &Rc<ooxml_edit::Handle>, sect: Node) -> gostd::Result<()> {
        if title_page_on(sect) {
            return Ok(());
        }
        let made = model::child_w(sect, "titlePg").is_none();
        self.reviser().property(h, sect, &mut || {
            let t = h.ensure_in(sect, &docx_edit::w("titlePg"))?;
            if made {
                self.work().mark_implied(t);
            }
            if model::attr(t, "val").is_some() {
                return h.set_node_attr(t, &qname(t, "val"), "1");
            }
            Ok(())
        })?;
        Ok(())
    }

    /// dropTitlePage takes away section sect's w:titlePg when a header or
    /// footer op made it (titlePage) and the section has no first-page
    /// header or footer left, through h (a tracked section property change
    /// in track mode, which goes again with the one that made it).
    pub(crate) fn drop_title_page(
        &self,
        h: &Rc<ooxml_edit::Handle>,
        sect: Node,
    ) -> gostd::Result<()> {
        let Some(t) = model::child_w(sect, "titlePg") else {
            return Ok(());
        };
        if !self.work().implied(t)
            || story_ref(sect, &header_story(), "first").is_some()
            || story_ref(sect, &footer_story(), "first").is_some()
        {
            return Ok(());
        }
        self.reviser().property(h, sect, &mut || h.remove_node(t))?;
        Ok(())
    }
}

/// settle_story settles the tracked changes in the content of the paragraphs
/// of story root, as what read shows of it. It reports whether there was one.
fn settle_story(h: &Rc<ooxml_edit::Handle>, root: Node) -> gostd::Result<bool> {
    let mut any = false;
    for p in root.elements() {
        any |= docx_revise::settle_content(h, p)?;
    }
    Ok(any)
}

/// emptySettings is a settings part without settings.
pub(crate) const EMPTY_SETTINGS: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:settings xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"/>";

impl Env {
    /// evenAndOdd turns the document's even and odd headers on, adding the
    /// settings part when there is none. A w:evenAndOddHeaders it makes is
    /// marked implied (dropEvenAndOdd).
    pub(crate) fn even_and_odd(&self) -> gostd::Result<()> {
        if self.settings_on("evenAndOddHeaders") {
            return Ok(());
        }
        let ws = self.work();
        let part = match self.settings_part() {
            Some(part) => part,
            None => {
                let part = "/word/settings.xml";
                ws.add_part(
                    ctypes::REL_SETTINGS,
                    ctypes::CT_WORDPROCESSINGML_SETTINGS,
                    part,
                    EMPTY_SETTINGS,
                )?;
                part.to_string()
            }
        };
        let h = ws.core().part(&part)?;
        let root = self.settings_root(&part)?;
        let made = model::child_w(root, "evenAndOddHeaders").is_none();
        let e = h.ensure_in(root, &docx_edit::w("evenAndOddHeaders"))?;
        if made {
            ws.mark_implied(e);
        }
        if model::attr(e, "val").is_some() {
            return h.set_node_attr(e, &qname(e, "val"), "1");
        }
        Ok(())
    }

    /// storyLink returns the hyperlink allocator of a story part: an existing
    /// external hyperlink relationship to the target, else a new one, with
    /// the relationships prefix declared on the part's root.
    pub(crate) fn story_link(&self, part: &str) -> LinkFn {
        let (env, part) = (self.clone(), part.to_string());
        Rc::new(move |target: &str| {
            if let Some(id) = env.find_link(&part, target)? {
                env.declare_rel_prefix(&part)?;
                return Ok(id);
            }
            let ws = env.work();
            let rels = ws.package().rels(&part)?;
            ws.core().declare_part(&rels.name());
            let id = rels.add(&ws.rel_type(ctypes::REL_HYPERLINK), target, true)?;
            env.declare_rel_prefix(&part)?;
            Ok(id)
        })
    }

    /// findLink returns the id of part's external hyperlink relationship to
    /// target, or None when it has none.
    pub(crate) fn find_link(&self, part: &str, target: &str) -> gostd::Result<Option<String>> {
        Ok(self.work().package().rels(part)?.hyperlink_to(target))
    }

    /// existingLink returns a Link that names the external hyperlink
    /// relationship of part to a target only if the part already has one,
    /// changing nothing; another target is an error.
    pub(crate) fn existing_link(&self, part: &str) -> LinkFn {
        let (env, part) = (self.clone(), part.to_string());
        Rc::new(move |target: &str| {
            env.find_link(&part, target)?
                .ok_or_else(|| gostd::errorf!("ops: no relationship to {target}"))
        })
    }
}

/// isParagraphOrMarker reports whether a story child is a paragraph or a
/// range marker: the content a tracked story change can hold.
pub(crate) fn is_paragraph_or_marker(ch: Node) -> bool {
    model::is_w(ch, "p") || model::classify(ch) == model::LeafKind::KindMarker
}

/// trackable reports whether a story replacement fits the tracked layout:
/// the old story holds paragraphs and markers only, without content
/// controls, and the html keeps no placeholder.
pub(crate) fn trackable(olds: &[Node], paras: &[Para]) -> bool {
    olds.iter().all(|&o| {
        is_paragraph_or_marker(o)
            && !(model::is_w(o, "p") && docx_revise::content_blocker(o).is_err())
    }) && paras
        .iter()
        .flat_map(|p| &p.atoms)
        .all(|a| a.kind != html::AtomKind::AtomOpaque)
}

impl Env {
    /// dropEvenAndOdd takes away the document's w:evenAndOddHeaders when a
    /// header or footer op made it (evenAndOdd) and no section has an
    /// even-page header or footer left. Direct only: the setting is not
    /// tracked.
    pub(crate) fn drop_even_and_odd(&self) -> gostd::Result<()> {
        let Some(part) = self.settings_part() else {
            return Ok(());
        };
        let Ok(root) = self.settings_root(&part) else {
            // A part that does not parse holds no element an operation made.
            return Ok(());
        };
        let Some(e) = model::child_w(root, "evenAndOddHeaders").filter(|e| self.work().implied(*e))
        else {
            return Ok(());
        };
        let (_, x) = self.main()?;
        let even = |s, c: &Chrome| story_ref(s, c, "even").is_some();
        if docx_view::sect_pr_nodes(&x)
            .into_iter()
            .any(|s| even(s, &header_story()) || even(s, &footer_story()))
        {
            return Ok(());
        }
        self.work().core().part(&part)?.remove_node(e)
    }

    /// storyLists is the list builder of a story's paragraphs (ruling B21):
    /// a list whose data-list names a list the document defines joins it, as
    /// read shows it, and writes no definition; the others are planned as
    /// create plans them (data-list the new w:numId where it is free, the
    /// lists of one data-list one definition). A list attribute that cannot
    /// hold is refused at it (html@<attribute>). newList writes a definition
    /// (nil: build.NewListIn of the workspace).
    pub(crate) fn story_lists(
        &self,
        paras: &[Para],
        new_list: Option<Rc<docx_build::NewListFn>>,
    ) -> gostd::Result<docx_build::Lists> {
        let story: Vec<html::ParaAttrs> = paras
            .iter()
            .filter(|p| p.attrs.list.ok)
            .map(|p| p.attrs.clone())
            .collect();
        let mut lists = build::Lists::default();
        lists.new = Some(new_list.unwrap_or_else(|| build::new_list_in(self.work())));
        if story.is_empty() {
            return Ok(lists);
        }
        let planned = lists
            .join(&story, &model::load_numbering(&self.read_model()))
            .and_then(|rest| lists.plan(&[rest]));
        match planned {
            Ok(()) => Ok(lists),
            Err(err) => Err(
                match err.with_as(|at: &build::AttributeError| at.attr.clone()) {
                    Some(attr) => reject(
                        "invalid_operation",
                        &format!("html@{attr}"),
                        err.to_string(),
                    ),
                    None => build_rejection(&err, "html"),
                },
            ),
        }
    }
}

/// titlePageOn reports whether section sect's title page is on: a
/// w:titlePg that is not off.
pub(crate) fn title_page_on(sect: Node) -> bool {
    model::child_w(sect, "titlePg").is_some_and(is_on)
}

/// storyDeletes checks del, the delete field of header.set or footer.set
/// (op), against the story (ruling B42) and returns its entries with
/// the paragraph part upper-cased, as read writes them. An entry names
/// an equation or placeholder by the address read shows: shown maps
/// each story-wide address (equation:N, opaque:N) to read's, and a
/// story-wide address read shows another way (<paragraph>/opaque:N in a
/// paragraph read addresses) is not_found at its index, the message
/// giving read's form. An entry of tabled, the content of a table the
/// html sends back (keptTableRefs), is invalid_operation: the table is
/// kept as sent. Any other entry is left for accountFor.
pub(crate) fn story_deletes(
    op: &str,
    del: &[String],
    shown: &BTreeMap<String, String>,
    tabled: &[String],
) -> gostd::Result<Vec<String>> {
    let mut out = Vec::with_capacity(del.len());
    for (i, d) in del.iter().enumerate() {
        let d = canonical_content_ref(d);
        let field = format!("delete[{i}]");
        if let Some(ref_) = shown.get(&d).filter(|r| **r != d) {
            return Err(reject(
                "not_found",
                &field,
                format!(
                    "delete lists {d}, which read shows as {ref_}: name each equation and placeholder as read shows it"
                ),
            ));
        }
        if tabled.contains(&d) {
            return Err(reject(
                "invalid_operation",
                &field,
                format!(
                    "delete lists {d}, which is inside a table the html sends back: {op} keeps a table as read shows it, its content included, and does not change it; leave {d} out of delete"
                ),
            ));
        }
        out.push(d);
    }
    Ok(out)
}

impl Env {
    /// sentBackAsRead reports whether html src, with delete field del, is
    /// read's own markup of section sect's existing story of c and kind
    /// sent back as it is, so that header.set or footer.set leaves the
    /// document as it is (same): nothing deleted, and kind first or even
    /// already in effect (a title page, even and odd headers). It also
    /// returns what read shows of the story and its part (readStory), None
    /// when the section has no story of that kind or it cannot be read; the
    /// operation then goes on as without this check.
    pub(crate) fn sent_back_as_read(
        &self,
        sect: Node,
        c: &Chrome,
        kind: &str,
        src: &str,
        del: &[String],
    ) -> (docx_view::Story, Option<String>, bool) {
        let nothing = || (docx_view::Story::default(), None, false);
        let Some(part) =
            story_ref(sect, c, kind).and_then(|ref_| self.story_part(ref_).ok().flatten())
        else {
            return nothing();
        };
        let Ok(read) = self.read_story(&part) else {
            return nothing();
        };
        let same = del.is_empty()
            && !read.blank
            && src == read.html
            && (kind != "first" || title_page_on(sect))
            && (kind != "even" || self.settings_on("evenAndOddHeaders"));
        (read, Some(part), same)
    }
}

/// kept_atoms are the atoms of paras that send existing content back
/// (isKept), in order.
fn kept_atoms(paras: &[Para]) -> impl Iterator<Item = &html::Atom> {
    paras.iter().flat_map(|p| &p.atoms).filter(|a| is_kept(a))
}

/// ref_of is the address of the existing content atom a sends back.
fn ref_of(a: &html::Atom) -> String {
    a.atom_object
        .as_ref()
        .map(|o| o.ref_.clone())
        .unwrap_or_default()
}

/// keptPlaceholderIn returns the address of the first placeholder paras
/// send back (an existing one kept by its data-ref), None for none.
pub(crate) fn kept_placeholder_in(paras: &[Para]) -> Option<String> {
    kept_atoms(paras)
        .find(|a| a.kind == html::AtomKind::AtomOpaque)
        .map(ref_of)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// delete names a story's content as read shows it (ruling B42).
    #[test]
    fn deletes_as_read_shows() {
        let shown = BTreeMap::from([
            ("opaque:1".to_string(), "0000000A/opaque:1".to_string()),
            ("opaque:2".to_string(), "opaque:2".to_string()),
        ]);
        let tabled = ["opaque:2".to_string()];
        let del = |d: &str, tabled: &[String]| {
            story_deletes("header.set", &[d.to_string()], &shown, tabled)
                .map_err(|e| Box::new(rejection(&e).unwrap()))
        };
        assert_eq!(
            del("0000000a/opaque:1", &[]).unwrap(),
            ["0000000A/opaque:1"]
        );
        assert_eq!(del("opaque:2", &[]).unwrap(), ["opaque:2"]);
        assert_eq!(del("opaque:9", &[]).unwrap(), ["opaque:9"]);
        let wide = del("opaque:1", &[]).unwrap_err();
        assert_eq!(
            (wide.code.as_str(), wide.field.as_str()),
            ("not_found", "delete[0]")
        );
        assert_eq!(
            wide.msg,
            "delete lists opaque:1, which read shows as 0000000A/opaque:1: name each equation and placeholder as read shows it"
        );
        assert_eq!(
            del("opaque:2", &tabled).unwrap_err().code,
            "invalid_operation"
        );
    }
}
