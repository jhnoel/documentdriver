use crate::*;
use ooxml_tree::Node;
use std::borrow::Cow;
use std::collections::HashMap;

/// wrapper is a revision wrapper as rendered: its number (the w:id, with
/// "~k" when the id repeats, renderer.numbers) and author.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Wrapper {
    pub(crate) set: bool,
    pub(crate) id: Cow<'static, str>,
    pub(crate) author: Cow<'static, str>,
}

impl Emitter<'_> {
    /// number returns the number the markup shows revision rev under
    /// (renderer.numbers).
    fn number(&self, rev: Node) -> Cow<'static, str> {
        let numbers = self.c.r.numbers.borrow().clone();
        numbers.of(rev).into()
    }

    /// wrapperOf returns the revision wrapper for n, unset when n is nil.
    pub(crate) fn wrapper_of(&self, n: Option<Node>) -> Wrapper {
        let Some(n) = n else {
            return Wrapper::default();
        };
        Wrapper {
            set: true,
            id: self.number(n),
            author: docx_model::attr_or(n, "author"),
        }
    }
}

impl Wrapper {
    /// revisionAttr is the data-revision attribute of a wrapper.
    pub(crate) fn revision_attr(&self) -> String {
        format!("data-revision=\"{}\" ", escape_attr(&self.id))
    }
}

/// pending is a run's tracked property change (w:rPrChange) identity.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Pending {
    pub(crate) set: bool,
    pub(crate) id: Cow<'static, str>,
    pub(crate) author: Cow<'static, str>,
    pub(crate) has_id: bool,
    pub(crate) has_author: bool,
}

/// emitter streams paragraph content with minimal tag transitions
/// (docxdriver's render.rs Emitter): revision wrappers nest outside
/// formatting tags, formatting nests span, b, i, u, s, sup or sub and keeps
/// the longest common prefix open; milestones go in place.
pub(crate) struct Emitter<'a> {
    pub(crate) direct: bool,
    pub(crate) out: &'a mut String,
    pub(crate) c: &'a PartCtx,
    pub(crate) view: View,
    pub(crate) inherited: InheritFmt,
    pub(crate) ins: Wrapper,
    pub(crate) del: Wrapper,
    pub(crate) fmt: FmtState,
    pub(crate) pending: Pending,
    pub(crate) neutral_open: bool,
    pub(crate) field_instr: HashMap<Node, String>,
    pub(crate) field_depth: i64,
    pub(crate) field_active: String,
    /// para is the paragraph being emitted and eqIndex its current
    /// equations' positions, computed on first use.
    pub(crate) para: Option<Node>,
    pub(crate) eq_index: Option<HashMap<Node, i64>>,
    /// phIndex are the current paragraph's placeholders by key, 1-based,
    /// computed on first use.
    pub(crate) ph_index: Option<HashMap<Node, i64>>,
}

impl Emitter<'_> {
    /// fieldBegin opens a field span for a field beginning at begin, nesting deeper begins.
    pub(crate) fn field_begin(&mut self, begin: Node) {
        self.field_depth += 1;
        if self.field_depth == 1 {
            let instr = self.field_instr.get(&begin).cloned().unwrap_or_default();
            self.finish();
            self.open_field(&instr, begin);
            self.field_active = instr;
        }
    }

    /// openField writes the opening tag of the span of the field whose
    /// instruction is instr and whose placeholder key is key.
    fn open_field(&mut self, instr: &str, key: Node) {
        let field = self.c.field_attr(instr, self.para);
        let ref_ = self.ref_attr(key);
        put(self.out, &["<span", &field, &ref_, self.c.editable(), ">"]);
    }

    /// fieldEnd closes the outermost field span when its field ends.
    pub(crate) fn field_end(&mut self) {
        if self.field_depth == 0 {
            return;
        }
        self.field_depth -= 1;
        if self.field_depth == 0 {
            self.finish();
            self.out.push_str("</span>");
        }
    }
}

/// fmtStack returns the formatting tag stack for f, outermost first.
pub(crate) fn fmt_stack(f: &FmtState) -> Vec<&'static str> {
    let mut s = Vec::new();
    if !f.character_style.is_empty() || has_inline_css(f) {
        s.push("span");
    }
    if f.bold {
        s.push("b");
    }
    if f.italic {
        s.push("i");
    }
    if f.underline {
        s.push("u");
    }
    if f.strike {
        s.push("s");
    }
    if f.vert != VertAlign::Baseline {
        s.push(f.vert.tag());
    }
    s
}

impl Emitter<'_> {
    /// closeFmtTo closes formatting tags until only keep remain open.
    pub(crate) fn close_fmt_to(&mut self, keep: usize) {
        for tag in fmt_stack(&self.fmt).iter().skip(keep).rev() {
            put(self.out, &["</", tag, ">"]);
        }
    }

    /// closeNeutral closes the neutral format-change span when open.
    pub(crate) fn close_neutral(&mut self) {
        if self.neutral_open {
            self.out.push_str("</span>");
            self.neutral_open = false;
        }
    }

    /// writeRevision writes pending p's revision id and author attributes.
    pub(crate) fn write_revision(&mut self, p: &Pending) {
        if p.has_id {
            put(self.out, &[" data-revision=\"", &escape_attr(&p.id), "\""]);
        }
        if p.has_author {
            put(
                self.out,
                &[" data-author=\"", &escape_attr(&p.author), "\""],
            );
        }
    }

    /// openNeutral opens a neutral format-change span carrying p's revision attributes.
    pub(crate) fn open_neutral(&mut self, p: &Pending) {
        self.out.push_str("<span data-format-change=\"true\"");
        self.write_revision(p);
        self.out.push('>');
        self.neutral_open = true;
    }

    /// transition moves the emitter to ins, del and formatting f for the next content.
    pub(crate) fn transition(&mut self, ins: &Wrapper, del: &Wrapper, f: &FmtState, p: &Pending) {
        let f = without_inherited_css(f.clone(), &self.inherited);
        if self.view != View::Markup {
            self.transition_fmt(f, &Pending::default());
            return;
        }
        if self.ins != *ins || self.del != *del {
            self.close_fmt_to(0);
            self.close_neutral();
            self.fmt = FmtState::default();
            self.pending = Pending::default();
            if self.del.set {
                self.out.push_str("</del>");
            }
            if self.ins != *ins {
                if self.ins.set {
                    self.out.push_str("</ins>");
                }
                if ins.set {
                    put(
                        self.out,
                        &[
                            "<ins ",
                            &ins.revision_attr(),
                            "data-author=\"",
                            &escape_attr(&ins.author),
                            "\">",
                        ],
                    );
                }
                self.ins = ins.clone();
            }
            if del.set {
                put(
                    self.out,
                    &[
                        "<del ",
                        &del.revision_attr(),
                        "data-author=\"",
                        &escape_attr(&del.author),
                        "\">",
                    ],
                );
            }
            self.del = del.clone();
        }
        self.transition_fmt(f, p);
    }

    /// openFmtTag writes the opening tag for formatting tag with its attributes.
    pub(crate) fn open_fmt_tag(&mut self, tag: &str, p: &Pending, outermost: bool, f: &FmtState) {
        put(self.out, &["<", tag]);
        if tag == "span" {
            if !f.character_style.is_empty() {
                put(
                    self.out,
                    &[" data-style=\"", &escape_attr(&f.character_style), "\""],
                );
                if self.c.r.agent {
                    self.c.name_class(&f.character_style);
                }
            }
            if !f.highlight.is_empty() {
                put(self.out, &[" data-highlight=\"", &f.highlight, "\""]);
            }
            if has_inline_css(f) {
                put(self.out, &[" style=\"", &escape_attr(&inline_css(f)), "\""]);
            }
        }
        if outermost && p.set {
            self.out.push_str(" data-format-change=\"true\"");
            self.write_revision(p);
        }
        self.out.push('>');
    }

    /// transitionFmt adjusts open formatting tags to match f and pending p.
    pub(crate) fn transition_fmt(&mut self, f: FmtState, p: &Pending) {
        let pending_eq = self.pending == *p;
        if self.fmt == f && pending_eq {
            return;
        }
        let target = fmt_stack(&f);
        if p.set && target.is_empty() {
            self.close_fmt_to(0);
            self.close_neutral();
            self.open_neutral(p);
            self.fmt = f;
            self.pending = p.clone();
            return;
        }
        self.close_neutral();
        if !pending_eq {
            self.close_fmt_to(0);
            for (i, tag) in target.iter().enumerate() {
                self.open_fmt_tag(tag, p, i == 0, &f);
            }
            self.fmt = f;
            self.pending = p.clone();
            return;
        }
        let mut keep = fmt_stack(&self.fmt)
            .iter()
            .zip(&target)
            .take_while(|(a, b)| a == b)
            .count();
        let e = &self.fmt;
        if e.character_style != f.character_style
            || e.highlight != f.highlight
            || e.resets != f.resets
            || e.color != f.color
            || e.has_color != f.has_color
            || e.size != f.size
            || e.has_size != f.has_size
            || e.font != f.font
            || e.has_font != f.has_font
            || inline_css(e) != inline_css(&f)
        {
            // The span's style changes (a reset shows only while its
            // property is off), so it is reopened.
            keep = 0;
        }
        self.close_fmt_to(keep);
        for (i, tag) in target.iter().enumerate().skip(keep) {
            self.open_fmt_tag(tag, p, i == 0 && keep == 0, &f);
        }
        self.fmt = f;
    }

    /// text writes s as escaped text under the given wrappers and formatting.
    /// Empty text shows nothing, so it opens no wrapper or formatting
    /// (rulings B17, B24: a run without content contributes nothing to its
    /// paragraph's markup).
    pub(crate) fn text(
        &mut self,
        s: &str,
        ins: &Wrapper,
        del: &Wrapper,
        f: &FmtState,
        p: &Pending,
    ) {
        if s.is_empty() {
            return;
        }
        self.transition(ins, del, f, p);
        self.out.push_str(&escape_text(s));
    }

    /// tab writes a tab character as a marked span under the given state.
    pub(crate) fn tab(&mut self, ins: &Wrapper, del: &Wrapper, f: &FmtState, p: &Pending) {
        self.transition(ins, del, f, p);
        self.out.push_str("<span data-tab=\"true\">\t</span>");
    }

    /// keep moves to the wrappers without changing formatting.
    pub(crate) fn keep(&mut self, ins: &Wrapper, del: &Wrapper) {
        let (f, p) = (self.fmt.clone(), self.pending.clone());
        self.transition(ins, del, &f, &p);
    }

    /// br writes a line, page or column break under the given wrappers.
    pub(crate) fn br(&mut self, kind: &str, ins: &Wrapper, del: &Wrapper) {
        self.keep(ins, del);
        match kind {
            "page" | "column" => put(self.out, &["<br data-break=\"", kind, "\">"]),
            _ => self.out.push_str("<br>"),
        }
    }

    /// image writes an img element for info, or an unavailable placeholder when its source is missing.
    pub(crate) fn image(&mut self, info: &ImageInfo, n: Node, ins: &Wrapper, del: &Wrapper) {
        self.keep(ins, del);
        let c = self.c;
        let ref_ = self.ref_attr(n);
        let (width, height) = (info.width.to_string(), info.height.to_string());
        let part = c.image_parts.get(&*info.rid);
        let Some(src) = c.images.get(&*info.rid) else {
            put(
                self.out,
                &[
                    "<span data-image-unavailable=\"true\" data-image-rid=\"",
                    &escape_attr(&info.rid),
                    "\"",
                    &ref_,
                ],
            );
            if let Some(part) = part {
                put(self.out, &[" data-image-part=\"", &escape_attr(part), "\""]);
            }
            if info.has_width {
                put(self.out, &[" data-image-width=\"", &width, "\""]);
            }
            if info.has_height {
                put(self.out, &[" data-image-height=\"", &height, "\""]);
            }
            let mut alt = "[Image]";
            if info.has_alt {
                put(
                    self.out,
                    &[" data-image-alt=\"", &escape_attr(&info.alt), "\""],
                );
                alt = &info.alt;
            }
            put(self.out, &[">", &escape_text(alt), "</span>"]);
            return;
        };
        let src = escape_attr(src);
        put(self.out, &["<img src=\"", &src, "\"", &ref_]);
        c.sink.sources.borrow_mut().insert(src.into_owned(), true);
        if let Some(part) = part {
            put(self.out, &[" data-image-part=\"", &escape_attr(part), "\""]);
        }
        if info.has_width {
            put(self.out, &[" width=\"", &width, "\""]);
        }
        if info.has_height {
            put(self.out, &[" height=\"", &height, "\""]);
        }
        if info.has_alt {
            put(self.out, &[" alt=\"", &escape_attr(&info.alt), "\""]);
        }
        self.out.push('>');
    }

    /// milestone writes a hidden span marking a comment range start or end.
    pub(crate) fn milestone(&mut self, start: bool, id: &str, ins: &Wrapper, del: &Wrapper) {
        self.keep(ins, del);
        let attr = if start {
            "data-comment-start"
        } else {
            "data-comment-end"
        };
        put(
            self.out,
            &["<span ", attr, "=\"", &escape_attr(id), "\" hidden></span>"],
        );
    }

    /// noteRef writes a superscript footnote or endnote reference with its label.
    pub(crate) fn note_ref(
        &mut self,
        n: Node,
        endnote: bool,
        id: &str,
        ins: &Wrapper,
        del: &Wrapper,
    ) {
        self.keep(ins, del);
        let c = self.c;
        let kind = if endnote { "endnote" } else { "footnote" };
        let mut href = String::new();
        if c.r.agent {
            // Agent markup links a note by data-note-id alone.
            c.sink.omitted.set(true);
        } else {
            put(
                &mut href,
                &[" href=\"#", &escape_attr(&c.note_domid(kind, id)), "\""],
            );
        }
        c.sink.refs.borrow_mut().insert(
            NoteKey {
                kind: kind.into(),
                id: id.to_string(),
            },
            true,
        );
        let ref_ = self.ref_attr(n);
        put(
            self.out,
            &[
                "<sup data-note=\"",
                kind,
                "\" data-note-id=\"",
                &escape_attr(id),
                "\"",
                &ref_,
                "><a",
                &href,
                ">",
            ],
        );
        match c.notes.get(endnote, id) {
            Some(note) => self.out.push_str(&escape_text(&note.label)),
            None => self.out.push_str(&escape_text(id)),
        }
        self.out.push_str("</a></sup>");
    }

    /// equation writes an equation as LaTeX in an <equation> element: display
    /// "block" for m:oMathPara, else "inline", data-ref, its address
    /// (<paragraph>/equation:N, N its 1-based position among the paragraph's
    /// current equations, as equation operations take it), when it is one of
    /// them, and data-loss, what the
    /// LaTeX leaves out (ContentLosses, separated by "; "), when there is any.
    pub(crate) fn equation(
        &mut self,
        eq: Node,
        latex: &str,
        lost: &[String],
        ins: &Wrapper,
        del: &Wrapper,
    ) {
        self.keep(ins, del);
        let display = if docx_model::is_local(eq, "oMathPara") {
            "block"
        } else {
            "inline"
        };
        put(self.out, &["<equation display=\"", display, "\""]);
        if let Some(ref_) = self.equation_ref(eq) {
            self.c.shown_ref(eq, &ref_);
            put(self.out, &[" data-ref=\"", &escape_attr(&ref_), "\""]);
        }
        if !lost.is_empty() {
            put(
                self.out,
                &[" data-loss=\"", &escape_attr(&lost.join("; ")), "\""],
            );
        }
        put(self.out, &[">", &escape_text(latex), "</equation>"]);
    }

    /// equationRef is eq's address: <paragraph>/equation:N, N its 1-based
    /// position among the paragraph's current equations, or equation:N
    /// counted across the part where paragraphs have no address (a header's).
    pub(crate) fn equation_ref(&mut self, eq: Node) -> Option<String> {
        let c = self.c;
        let Some(id) = self.para.and_then(|p| c.para_ids.get(&p)) else {
            return c.story_ref(eq).map(|r| r.to_string());
        };
        let n = self.equation_index(eq)?;
        Some(format!("{}/equation:{n}", id.id))
    }

    /// placeholderRef is the address of the placeholder whose key is n
    /// (model.Placeholders): <paragraph>/opaque:N, or opaque:N counted across
    /// the part where paragraphs have no address.
    pub(crate) fn placeholder_ref(&mut self, n: Node) -> Option<String> {
        let c = self.c;
        let para = self.para?;
        let Some(id) = c.para_ids.get(&para) else {
            return c.story_ref(n).map(|r| r.to_string());
        };
        let index = self.ph_index.get_or_insert_with(|| {
            docx_model::placeholders(para)
                .0
                .iter()
                .zip(1..)
                .filter_map(|(x, i)| Some((x.key?, i)))
                .collect()
        });
        Some(format!("{}/opaque:{}", id.id, index.get(&n)?))
    }

    /// refAttr is the data-ref attribute of the placeholder whose key is n,
    /// or "" when it has no address.
    pub(crate) fn ref_attr(&mut self, n: Node) -> String {
        let Some(ref_) = self.placeholder_ref(n) else {
            return String::new();
        };
        self.c.shown_ref(n, &ref_);
        format!(" data-ref=\"{}\"", escape_attr(&ref_))
    }

    /// opaque writes an empty placeholder for content the HTML cannot show
    /// (docs/contract.md, section 7): its address and kind.
    pub(crate) fn opaque(&mut self, n: Node, kind: &str, ins: &Wrapper, del: &Wrapper) {
        self.keep(ins, del);
        let ref_ = self.ref_attr(n);
        put(
            self.out,
            &["<opaque", &ref_, " data-kind=\"", kind, "\"></opaque>"],
        );
    }

    /// wrapped writes placeholder n, a wrapper whose content the HTML shows
    /// but cannot edit (a content control, a ruby, alternate content, an
    /// unknown element), as a span carrying its address and kind around its
    /// content.
    pub(crate) fn wrapped(
        &mut self,
        n: Node,
        content: Option<Node>,
        kind: &str,
        ins: Option<Node>,
        del: Option<Node>,
    ) {
        self.finish();
        let ref_ = self.ref_attr(n);
        put(self.out, &["<span", &ref_, " data-kind=\"", kind, "\">"]);
        if let Some(content) = content {
            self.content(content, ins, del);
        }
        self.finish();
        self.out.push_str("</span>");
    }

    /// equationIndex is eq's 1-based position among the current equations of
    /// the paragraph being emitted.
    pub(crate) fn equation_index(&mut self, eq: Node) -> Option<i64> {
        let para = self.para?;
        let index = self.eq_index.get_or_insert_with(|| {
            docx_model::current_equations(para)
                .into_iter()
                .zip(1..)
                .collect()
        });
        index.get(&eq).copied()
    }

    /// finish closes all open formatting, neutral and revision wrappers.
    pub(crate) fn finish(&mut self) {
        self.close_fmt_to(0);
        self.close_neutral();
        self.fmt = FmtState::default();
        self.pending = Pending::default();
        if self.view == View::Markup {
            if self.del.set {
                self.out.push_str("</del>");
                self.del = Wrapper::default();
            }
            if self.ins.set {
                self.out.push_str("</ins>");
                self.ins = Wrapper::default();
            }
        }
    }

    /// hidden reports whether content under the given wrappers is hidden in
    /// the view: deleted content from the final, inserted from the original.
    pub(crate) fn hidden(&self, ins: Option<Node>, del: Option<Node>) -> bool {
        match self.view {
            View::Final => del.is_some(),
            View::Original => ins.is_some(),
            View::Markup => false,
        }
    }

    /// content emits a paragraph's (or wrapper's) children, each as
    /// model.ShownAs says read shows it (the one decision the paragraph text
    /// takes too, ruling B89). It recurses only over a tree the tokenizer
    /// built.
    pub(crate) fn content(&mut self, n: Node, ins: Option<Node>, del: Option<Node>) {
        for ch in n.children_seq() {
            let start = docx_model::is_w(ch, "commentRangeStart");
            if start || docx_model::is_w(ch, "commentRangeEnd") {
                if self.view == View::Markup {
                    let (iw, dw) = (self.wrapper_of(ins), self.wrapper_of(del));
                    self.milestone(start, &docx_model::attr_or(ch, "id"), &iw, &dw);
                }
                continue;
            }
            match docx_model::shown_as(ch, false) {
                docx_model::Shown::ShownRun => self.run(ch, ins, del),
                docx_model::Shown::ShownObject => {
                    // At paragraph level an object is an equation.
                    let (latex, lost) = self.c.r.latex(ch);
                    if !self.hidden(ins, del) {
                        let (iw, dw) = (self.wrapper_of(ins), self.wrapper_of(del));
                        self.equation(ch, &latex, &lost, &iw, &dw);
                    }
                }
                docx_model::Shown::ShownBranch => {
                    self.wrapped(
                        ch,
                        docx_model::alternate_content_branch(ch),
                        "alternate-content",
                        ins,
                        del,
                    );
                }
                docx_model::Shown::ShownContent => self.wrapper(ch, ins, del),
                // ShownNot and ShownStray (content outside a run, B76 (d)):
                // nothing is shown.
                _ => {}
            }
        }
    }

    /// wrapper emits a paragraph-level wrapper ch (model.ShownContent): a
    /// content control, a ruby, a revision, a hyperlink, a simple field, an
    /// unknown element, or another wrapper whose content shows as it is.
    pub(crate) fn wrapper(&mut self, ch: Node, ins: Option<Node>, del: Option<Node>) {
        if docx_model::is_w(ch, "sdt") {
            self.wrapped(
                ch,
                docx_model::child_w(ch, "sdtContent"),
                "content-control",
                ins,
                del,
            );
        } else if docx_model::is_w(ch, "ruby") {
            self.wrapped(ch, Some(ch), "ruby", ins, del);
        } else if docx_model::is_rev_ins(ch) {
            self.content(ch, Some(ch), del);
        } else if docx_model::is_rev_del(ch) {
            self.content(ch, ins, Some(ch));
        } else if docx_model::is_w(ch, "hyperlink") {
            let href = self.c.links.get(&ch).map_or("", |h| h.as_str());
            self.finish();
            let open = if safe_url(href) {
                "<a href=\""
            } else {
                "<a href=\"#\" data-href=\""
            };
            put(self.out, &[open, &escape_attr(href), "\">"]);
            self.content(ch, ins, del);
            self.finish();
            self.out.push_str("</a>");
        } else if docx_model::is_w(ch, "fldSimple") {
            self.field_depth += 1;
            if self.field_depth == 1 {
                let instr = docx_model::attr_or(ch, "instr");
                self.finish();
                self.open_field(rust_trim(&instr), ch);
            }
            self.content(ch, ins, del);
            if self.field_depth == 1 {
                self.finish();
                self.out.push_str("</span>");
            }
            self.field_depth -= 1;
        } else if docx_model::classify(ch) == docx_model::LeafKind::KindUnknown {
            self.wrapped(ch, Some(ch), "unknown", ins, del);
        } else {
            self.content(ch, ins, del);
        }
    }

    /// runPending is the run's w:rPr/w:rPrChange identity, if it has one,
    /// with the change's number (renderer.numbers).
    pub(crate) fn run_pending(&self, run: Node) -> Pending {
        let change =
            docx_model::child_w(run, "rPr").and_then(|rpr| docx_model::child_w(rpr, "rPrChange"));
        let Some(ch) = change else {
            return Pending::default();
        };
        let mut p = Pending {
            set: true,
            ..Pending::default()
        };
        if docx_model::attr(ch, "id").is_some_and(|v| !v.is_empty()) {
            p.id = self.number(ch);
            p.has_id = true;
        }
        if let Some(v) = docx_model::attr(ch, "author").filter(|v| !v.is_empty()) {
            p.author = v;
            p.has_author = true;
        }
        p
    }

    /// run emits run's children with its formatting and pending revision identity.
    pub(crate) fn run(&mut self, run: Node, ins: Option<Node>, del: Option<Node>) {
        let f = self
            .c
            .r
            .styles
            .project_run(run, self.view == View::Original, self.direct);
        let p = if self.view == View::Markup {
            self.run_pending(run)
        } else {
            Pending::default()
        };
        let (iw, dw) = (self.wrapper_of(ins), self.wrapper_of(del));
        self.run_children(run, ins, del, &iw, &dw, &f, &p);
    }

    /// runChildren emits a run's children, each as model.ShownAs says read
    /// shows it, skipping content hidden in the view; a field character is
    /// structure, not content.
    // The wrappers, format and insertion point are the run's, computed once.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn run_children(
        &mut self,
        n: Node,
        ins: Option<Node>,
        del: Option<Node>,
        iw: &Wrapper,
        dw: &Wrapper,
        f: &FmtState,
        p: &Pending,
    ) {
        let hidden = self.hidden(ins, del);
        for ch in n.children_seq() {
            if docx_model::is_w(ch, "fldChar") {
                if !hidden {
                    match &*docx_model::attr_or(ch, "fldCharType") {
                        "begin" => self.field_begin(ch),
                        "end" => self.field_end(),
                        _ => {}
                    }
                }
                continue;
            }
            let s = docx_model::shown_as(ch, true);
            match s {
                docx_model::Shown::ShownText | docx_model::Shown::ShownChar => {
                    if !hidden {
                        self.char(ch, s, iw, dw, f, p);
                    }
                }
                docx_model::Shown::ShownDeleted => {
                    if self.view == View::Markup || self.view == View::Original && ins.is_none() {
                        self.text(&docx_model::text_content(ch), iw, dw, f, p);
                    }
                }
                docx_model::Shown::ShownObject => {
                    if !hidden {
                        self.object(ch, iw, dw);
                    }
                }
                // A ruby inside a run, where Word puts it: its annotation
                // and base text, as the selectable text has them.
                docx_model::Shown::ShownContent if !hidden => {
                    self.wrapped(ch, Some(ch), "ruby", ins, del);
                }
                // ShownNot and ShownStray (a wrapper or an equation inside a
                // run): nothing is shown.
                _ => {}
            }
        }
    }

    /// char emits a text or character leaf ch of a run (model.ShownText,
    /// model.ShownChar): its text, a tab, or a line break.
    pub(crate) fn char(
        &mut self,
        ch: Node,
        s: docx_model::Shown,
        iw: &Wrapper,
        dw: &Wrapper,
        f: &FmtState,
        p: &Pending,
    ) {
        if docx_model::is_w(ch, "br") {
            self.br(&docx_model::attr_or(ch, "type"), iw, dw);
        } else if docx_model::is_w(ch, "cr") {
            // A carriage return is a line break (B76): the text model
            // counts it as "\\n", as it does a w:br.
            self.br("", iw, dw);
        } else if docx_model::is_w(ch, "tab") || docx_model::is_w(ch, "ptab") {
            // An absolute position tab is one tab character in the
            // selectable text; render it exactly as w:tab does.
            self.tab(iw, dw, f, p);
        } else {
            // w:t, and the hyphens, which the text counts as U+2011 and
            // U+00AD: the markup writes the same characters.
            self.text(&s.text(ch), iw, dw, f, p);
        }
    }

    /// object emits an object of a run (model.ShownObject): a picture, an
    /// opaque drawing or embedded object, a note reference, or an opaque
    /// element of another kind.
    pub(crate) fn object(&mut self, ch: Node, iw: &Wrapper, dw: &Wrapper) {
        if is_image_container(ch) {
            if let Some(info) = picture_info(ch) {
                self.image(&info, ch, iw, dw);
                return;
            }
            let kind = if docx_model::is_w(ch, "object") {
                "object"
            } else {
                "drawing"
            };
            self.opaque(ch, kind, iw, dw);
        } else if docx_model::is_w(ch, "footnoteReference")
            || docx_model::is_w(ch, "endnoteReference")
        {
            self.note_ref(
                ch,
                docx_model::is_w(ch, "endnoteReference"),
                &docx_model::attr_or(ch, "id"),
                iw,
                dw,
            );
        } else if docx_model::classify(ch) == docx_model::LeafKind::KindUnknown {
            self.opaque(ch, "unknown", iw, dw);
        } else {
            self.opaque(ch, docx_model::object_kind(ch), iw, dw);
        }
    }
}

/// safeURL reports whether an href may be rendered as a link, the form a
/// plan may write it in (html.SafeURL): white space around it set aside,
/// an internal link (#name, or "" for none) with no control character,
/// or a target linkurl.Allowed takes (http, https, mailto or tel). Any
/// other target, a relative, drive or UNC path included (rulings F3), is
/// rendered as href="#" with the target in data-href.
pub(crate) fn safe_url(v: &str) -> bool {
    let v = rust_trim(v);
    if v.is_empty() || v.starts_with('#') {
        return !v.contains(is_control);
    }
    linkurl::allowed(v)
}

#[cfg(test)]
mod tests {
    use crate::*;

    #[test]
    fn safe_urls() {
        for (v, want) in [
            ("https://x", true),
            (" HTTP:x", true),
            ("#a", true),
            ("rel/x", false),
            ("javascript:x", false),
            ("http://\x01", false),
        ] {
            assert_eq!(safe_url(v), want, "{v:?}");
        }
    }

    #[test]
    fn escapes() {
        assert_eq!(escape_text("é<a> & \"b\""), "é&lt;a&gt; &amp; \"b\"");
        assert_eq!(escape_attr("\"é\"<"), "&quot;é&quot;&lt;");
        assert_eq!(escape_attr("plain"), "plain");
    }

    #[test]
    fn format_tags() {
        let f = FmtState {
            bold: true,
            strike: true,
            resets: RESET_ITALIC,
            vert: VertAlign::Superscript,
            ..FmtState::default()
        };
        assert_eq!(fmt_stack(&f), ["span", "b", "s", "sup"]);
        assert!(fmt_stack(&FmtState::default()).is_empty());
    }
}
