use crate::*;
use ooxml_tree::Node;
use std::rc::Rc;

impl TextReplaceSpec {
    /// Run implements text.replace: it replaces exact text in a shape's
    /// plain text (at a shape) or in every shape of a page in paint order
    /// (at a page), keeping the formatting of the run where a match starts.
    /// With occurrence it replaces that one match (1-based, across the
    /// scope in order), with all it replaces every match, and with neither
    /// a scope with more than one match is ambiguous and a scope with none
    /// is not_found at select. Only the shape's Text changes, and in it
    /// only the matched spans (replaceInStored). A shape showing its
    /// master's text gains a local Text only, the master's stored Text
    /// with the spans replaced, and no local Character or Paragraph rows;
    /// a replace that gives back the text the input showed puts the
    /// input's own Text back (none, for a shape that showed its
    /// master's). A match crossing a paragraph or line break or touching
    /// a field is operation_failed at select. Changed: the shapes written.
    pub fn run(
        &self,
        ws: &Rc<vsdx_edit::Workspace>,
        aliases: &std::collections::BTreeMap<String, String>,
        _arg2: &str,
        _arg3: Rc<dyn ids::Source>,
    ) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        let fail = |code: &str, path: &str, message: String| {
            Err(cli::Error::new(code, path, message).into())
        };
        if self.select.is_empty() {
            return fail(
                cli::CODE_INVALID_OPERATION,
                "select",
                "select must not be empty".into(),
            );
        }
        if self.occurrence < 0 {
            return fail(
                cli::CODE_INVALID_OPERATION,
                "occurrence",
                "occurrence is 1 or more".into(),
            );
        }
        if self.occurrence > 0 && self.all {
            return fail(
                cli::CODE_INVALID_OPERATION,
                "all",
                "occurrence and all exclude each other".into(),
            );
        }
        for c in self.with.chars() {
            if c == '\n' || c == '\r' || c == '\u{2028}' || !ooxml_xmlscan::is_xml_char(c) {
                return fail(
                    cli::CODE_OPERATION_FAILED,
                    "with",
                    format!(
                        "character {} cannot be stored in a text run",
                        gostd::fmt::U(c)
                    ),
                );
            }
        }
        let (resolved, a) = replace_address(&self.at, aliases)?;
        let page = load_replace_page(ws, &a, &resolved)?;
        if a.kind == vsdx_vsd::KIND_SHAPE {
            return self.replace_shape(ws, &page, &a, &resolved);
        }
        self.replace_page(ws, &page)
    }
}

/// replaceAddress resolves s.At through aliases to a shape or page
/// address (with what may follow them, $p/s5): an unknown alias is
/// not_found at at, a master address is operation_failed at at, and
/// anything else is not a shape or page address at at.
pub(crate) fn replace_address(
    at: &str,
    aliases: &std::collections::BTreeMap<String, String>,
) -> std::result::Result<(String, vsdx_vsd::Address), gostd::Error> {
    let resolved = resolve_alias(at, aliases, "at")?;
    let a = match vsdx_vsd::parse(&resolved) {
        Ok(a) if a.kind == vsdx_vsd::KIND_SHAPE || a.kind == vsdx_vsd::KIND_PAGE => a,
        _ => {
            return Err(cli::err!(
                cli::CODE_OPERATION_FAILED,
                "at",
                "{resolved} is not a shape or page address"
            )
            .into());
        }
    };
    if a.in_master {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "at",
            "{resolved} is a master shape: masters cannot be edited"
        )
        .into());
    }
    Ok((resolved, a))
}

/// replacePage is the loaded page a text.replace scans: the document
/// and resolver opened once for the whole scan, and the working tree
/// of the page part, so a scan costs one open and one page walk per
/// pass instead of one per shape.
#[derive(Clone)]
pub(crate) struct ReplacePage {
    pub(crate) res: Rc<vsdx_inherit::Resolver>,
    pub(crate) part: String,
    pub(crate) root: Node,
    pub(crate) addr: String,
}

/// loadReplacePage returns, through the workspace's document (ws.Doc,
/// which has the pages earlier ops added), the page
/// of address a (a shape's container, or the page itself) from the
/// working tree: a stencil is operation_failed at at, a missing page
/// is not_found at at, and a page with no part or a part that is not
/// PageContents is unreadable_target.
pub(crate) fn load_replace_page(
    ws: &vsdx_edit::Workspace,
    a: &vsdx_vsd::Address,
    resolved: &str,
) -> std::result::Result<ReplacePage, gostd::Error> {
    // The workspace's document has the pages earlier operations added; a
    // document opened from the package does not.
    let d = ws.doc();
    if d.kind.get() == vsdx_doc::STENCIL {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "at",
            "{resolved} is in a stencil: stencils cannot be edited"
        )
        .into());
    }
    let (part, root) = page_contents(ws, a)?;
    Ok(ReplacePage {
        res: vsdx_inherit::new(&d),
        part,
        root,
        addr: vsdx_vsd::page_id(a.container, a.page_dup),
    })
}

/// replaceShape is one shape a text.replace may write: its address,
/// its node in the working tree, its resolver shape and the page's
/// resolver, and the shown body and formats.
#[derive(Clone)]
pub(crate) struct ReplaceShape {
    pub(crate) addr: String,
    pub(crate) node: Node,
    pub(crate) shape: Rc<vsdx_inherit::Shape>,
    pub(crate) res: Rc<vsdx_inherit::Resolver>,
    pub(crate) body: vsdx_text::Body,
    pub(crate) form: vsdx_text::Formats,
    pub(crate) matches: Vec<ReplaceMatch>,
    /// stored is the shown Text element as stored (replaceInStored):
    /// the shape's own, or its master's when it can be copied into
    /// the page (portableText); else nil.
    pub(crate) stored: Option<Node>,
}

/// storedText returns the shown Text eff of page shape node, of origin
/// origin, as replaceInStored edits it: the shape's own Text, or its
/// master's when portableText allows the copy; otherwise nil.
pub(crate) fn stored_text(eff: Node, origin: &str, node: Node) -> Option<Node> {
    (origin == vsdx_inherit::LOCAL || origin == vsdx_inherit::MASTER && portable_text(eff, node))
        .then_some(eff)
}

/// buildReplaceShape builds the replaceShape of node at address addr
/// from the page's resolver r: the shown body parsed once, the shown
/// formats of the shape (textSetFormats, as read shows them), and the
/// shown Text as stored (storedText).
pub(crate) fn build_replace_shape(
    node: Node,
    addr: &str,
    r: &Rc<vsdx_inherit::Resolver>,
) -> ReplaceShape {
    let shape = text_shape_of(node);
    let mut st = ReplaceShape {
        addr: addr.to_string(),
        node,
        shape: shape.clone(),
        res: r.clone(),
        body: Default::default(),
        form: Default::default(),
        matches: Vec::new(),
        stored: None,
    };
    if let (Some(eff), origin) = r.text(Some(&shape)) {
        st.stored = stored_text(eff, origin, node);
        st.body = vsdx_text::parse(eff).0;
        st.form = text_set_formats(r, &shape);
    }
    st
}

impl TextReplaceSpec {
    /// replaceShape runs text.replace at one shape: count the matches in
    /// its plain text, choose them, and write the one shape when a match
    /// is chosen.
    pub(crate) fn replace_shape(
        &self,
        ws: &vsdx_edit::Workspace,
        page: &ReplacePage,
        a: &vsdx_vsd::Address,
        resolved: &str,
    ) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        let Some(node) = ws.shape_in(&page.part, page.root, a.shape, a.dup) else {
            return Err(cli::err!(cli::CODE_NOT_FOUND, "at", "no {resolved}: not found").into());
        };
        node_refusal(&page.res, node, resolved, "at", false)?;
        if let Some(typ) = foreign_or_guide(node) {
            return Err(cli::err!(
                cli::CODE_OPERATION_FAILED,
                "at",
                "{resolved} is a {typ} shape: text cannot be replaced"
            )
            .into());
        }
        let st = build_replace_shape(node, resolved, &page.res);
        let matches = replace_matches(&st.body, &self.select)
            .map_err(|e| cli::err!(cli::CODE_OPERATION_FAILED, "select", "{e}"))?;
        let choice = replace_choice_for(
            matches.len() as i64,
            self.occurrence,
            self.all,
            &self.select,
        )?;
        if self.select == self.with {
            return Ok(Default::default());
        }
        st.write(ws, &replace_selected(&matches, 0, choice), &self.with)?;
        Ok((
            String::new(),
            vec![resolved.to_string()],
            Vec::new(),
            String::new(),
        ))
    }

    /// replacePage runs text.replace at a page: a first walk counts the
    /// matches of every shape in paint order without writing anything, a
    /// second walk collects the shapes the choice picks, and only then
    /// are they written, so an ambiguous or missing match writes nothing.
    /// A container, list or callout is skipped in both walks (chunk CC6),
    /// like a Foreign or guide shape, and never counted.
    pub(crate) fn replace_page(
        &self,
        ws: &vsdx_edit::Workspace,
        page: &ReplacePage,
    ) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        let mut total = 0;
        page.scan(&self.select, &mut |_, _, _, matches| {
            total += matches.len() as i64
        })?;
        let choice = replace_choice_for(total, self.occurrence, self.all, &self.select)?;
        if self.select == self.with {
            return Ok(Default::default());
        }
        let mut targets = Vec::new();
        let mut cumulative = 0;
        page.scan(&self.select, &mut |n, id, seen, matches| {
            let selected = replace_selected(&matches, cumulative, choice);
            cumulative += matches.len() as i64;
            if selected.is_empty() {
                return;
            }
            let mut st =
                build_replace_shape(n, &vsdx_vsd::shape_id(&page.addr, id, seen), &page.res);
            st.matches = selected;
            targets.push(st);
        })?;
        let mut changed = Vec::with_capacity(targets.len());
        for st in targets {
            st.write(ws, &st.matches, &self.with)?;
            changed.push(st.addr);
        }
        Ok((String::new(), changed, Vec::new(), String::new()))
    }
}

impl ReplacePage {
    /// scan is one walk of replacePage: it calls visit for every shape
    /// of the page that shows text and may be written, in paint order,
    /// with its node, its ID, which shape of that ID it is and the
    /// matches of sel in its text. A match replacing cannot keep stops
    /// the walk with operation_failed at select.
    fn scan(
        &self,
        sel: &str,
        visit: &mut dyn FnMut(Node, u32, i64, Vec<ReplaceMatch>),
    ) -> std::result::Result<(), gostd::Error> {
        let mut walk_err = None;
        let mut seen = std::collections::HashMap::<u32, i64>::new();
        self.root.walk(&mut |n| {
            if walk_err.is_some() {
                return false;
            }
            if !replace_is_shape(n) {
                return true;
            }
            if vsdx_vsd::deleted(n) {
                return false;
            }
            let Some(id) = shape_id_of(n) else {
                return true;
            };
            let count = seen.entry(id).or_default();
            *count += 1;
            if foreign_or_guide(n).is_some() || is_container_shape(&self.res, n) {
                return true;
            }
            let Some(eff) = self.res.text(Some(&text_shape_of(n))).0 else {
                return true;
            };
            match replace_matches(&vsdx_text::parse(eff).0, sel) {
                Ok(matches) => visit(n, id, *count, matches),
                Err(e) => walk_err = Some(e),
            }
            walk_err.is_none()
        });
        match walk_err {
            Some(e) => Err(cli::err!(cli::CODE_OPERATION_FAILED, "select", "{e}").into()),
            None => Ok(()),
        }
    }
}

/// replaceIsShape reports whether n is a Shape element in a Visio
/// main namespace.
pub(crate) fn replace_is_shape(n: Node) -> bool {
    n.kind() == ooxml_tree::Kind::ElementNode
        && n.local() == vsdx_vsd::ELEM_SHAPE
        && vsdx_vsd::is_main(n.space())
}

/// replaceMatch is one occurrence of the selection in a body, as
/// (para, ks, os, ke, oe): the paragraph, the run where it starts and
/// the byte offset in that run, and the run where it ends and the byte
/// offset past it in that run.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ReplaceMatch {
    pub(crate) para: usize,
    pub(crate) ks: usize,
    pub(crate) os: usize,
    pub(crate) ke: usize,
    pub(crate) oe: usize,
}

/// replaceChoice is which matches of a scope are replaced: all of
/// them, or the one at index (0-based) in scope order.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ReplaceChoice {
    pub(crate) all: bool,
    pub(crate) index: i64,
}

/// replaceChoiceFor returns the choice for a scope of total matches: no
/// match is not_found at select, an occurrence past the matches is
/// not_found at select, more than one match without occurrence or all
/// is ambiguous at select with Matches set to total, and otherwise
/// the scope's one or all matches are chosen.
pub(crate) fn replace_choice_for(
    total: i64,
    occurrence: i64,
    all: bool,
    sel: &str,
) -> std::result::Result<ReplaceChoice, gostd::Error> {
    let quoted = gostd::fmt::q(sel);
    if total == 0 {
        return Err(cli::err!(cli::CODE_NOT_FOUND, "select", "{quoted} not found").into());
    }
    if occurrence > total {
        return Err(cli::err!(
            cli::CODE_NOT_FOUND,
            "select",
            "{quoted} occurs {total} times, not {occurrence}"
        )
        .into());
    }
    if occurrence > 0 {
        return Ok(ReplaceChoice {
            all: false,
            index: occurrence - 1,
        });
    }
    if all {
        return Ok(ReplaceChoice {
            all: true,
            index: 0,
        });
    }
    if total > 1 {
        let mut e = cli::err!(
            cli::CODE_AMBIGUOUS,
            "select",
            "{quoted} occurs {total} times"
        )
        .with_hint("give occurrence (1-based) or all");
        e.matches = total;
        return Err(e.into());
    }
    Ok(ReplaceChoice::default())
}

/// replaceSelected returns the matches of one shape, whose matches
/// start at cumulative in scope order, that choice picks.
pub(crate) fn replace_selected(
    matches: &[ReplaceMatch],
    cumulative: i64,
    choice: ReplaceChoice,
) -> Vec<ReplaceMatch> {
    if choice.all {
        return matches.to_vec();
    }
    usize::try_from(choice.index - cumulative)
        .ok()
        .and_then(|i| matches.get(i))
        .copied()
        .into_iter()
        .collect()
}

/// replaceSegment maps a byte range of the plain text to its source:
/// a run, a line break or a paragraph separator.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ReplaceSegment {
    pub(crate) kind: i64,
    pub(crate) start: usize,
    pub(crate) para: usize,
    pub(crate) item: usize,
    pub(crate) n: usize,
}

/// segment kinds of replaceSegment.
pub(crate) const SEGMENT_RUN: i64 = 0;

pub(crate) const SEGMENT_BREAK: i64 = 1;

pub(crate) const SEGMENT_PARA: i64 = 2;

gostd::sentinel! {
    /// errReplaceCrossing is reported when a match crosses a paragraph or
    /// line break or touches a field, which replacing text in the run
    /// where it starts cannot keep.
    pub(crate) fn err_replace_crossing = "text.replace: match crosses a paragraph or line break or touches a field"
}

/// replaceMatches returns every non-overlapping occurrence of sel in
/// body's plain text (text.Plain) in order, as run ranges, or
/// errReplaceCrossing when one crosses a break or a field.
pub(crate) fn replace_matches(
    body: &vsdx_text::Body,
    sel: &str,
) -> std::result::Result<Vec<ReplaceMatch>, gostd::Error> {
    let plain = vsdx_text::plain(body);
    let mut segs = Vec::new();
    let mut offset = 0;
    for (pi, para) in body.paras.iter().enumerate() {
        if pi > 0 {
            segs.push(ReplaceSegment {
                kind: SEGMENT_PARA,
                start: offset,
                para: pi,
                item: 0,
                n: 1,
            });
            offset += 1;
        }
        for (ri, run) in para.runs.iter().enumerate() {
            let (kind, n) = if run.br {
                (SEGMENT_BREAK, 1)
            } else {
                (SEGMENT_RUN, run.text.len())
            };
            segs.push(ReplaceSegment {
                kind,
                start: offset,
                para: pi,
                item: ri,
                n,
            });
            offset += n;
        }
    }
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = gostd::strings::index(&plain[from..], sel) {
        let (a, z) = (from + i, from + i + sel.len());
        out.push(replace_locate(body, &segs, a, z)?);
        from = z;
    }
    Ok(out)
}

/// replaceLocate maps the plain-text byte range [a, z) to a
/// replaceMatch, failing with errReplaceCrossing when it covers a
/// paragraph or line break or a field run.
pub(crate) fn replace_locate(
    body: &vsdx_text::Body,
    segs: &[ReplaceSegment],
    a: usize,
    z: usize,
) -> std::result::Result<ReplaceMatch, gostd::Error> {
    let k = segs.partition_point(|s| s.start + s.n <= a);
    let mut m: Option<ReplaceMatch> = None;
    for sg in segs[k..].iter().take_while(|s| s.start < z) {
        if sg.n == 0 {
            continue;
        }
        if sg.kind != SEGMENT_RUN || body.paras[sg.para].runs[sg.item].field >= 0 {
            return Err(err_replace_crossing());
        }
        let m = m.get_or_insert_with(|| ReplaceMatch {
            para: sg.para,
            ks: sg.item,
            os: a - sg.start,
            ke: 0,
            oe: 0,
        });
        (m.ke, m.oe) = (sg.item, z.min(sg.start + sg.n) - sg.start);
    }
    m.ok_or_else(err_replace_crossing)
}

/// applyReplace returns a copy of body with matches replaced by with:
/// each match's replacement goes in the run where it starts, keeping
/// that run's formatting, and the runs it spans into are merged into
/// it, keeping what follows the match in the last one.
pub(crate) fn apply_replace(
    body: &vsdx_text::Body,
    matches: &[ReplaceMatch],
    with: &str,
) -> vsdx_text::Body {
    let mut out = body.clone();
    for m in matches.iter().rev() {
        let runs = &mut out.paras[m.para].runs;
        let text = format!(
            "{}{with}{}",
            &runs[m.ks].text[..m.os],
            &runs[m.ke].text[m.oe..]
        );
        runs[m.ks].text = text;
        if m.ke > m.ks {
            runs.drain(m.ks + 1..=m.ke);
        }
    }
    out
}

impl ReplaceShape {
    /// write replaces the shown text of st with matches replaced by with,
    /// changing only the shape's Text (edit.ReplaceText: its Character and
    /// Paragraph sections stay where and as stored). When the new text is
    /// the input's (replaceRestore), the input's own Text is put back
    /// instead (R2(b)), which for a shape that showed its master's text
    /// takes the local Text away. Otherwise the stored Text (its own or its
    /// master's) changes only in the matched spans (replaceInStored);
    /// failing that, the Text element is emitted from the new body under
    /// the shown formats (so cp and pp markers are kept).
    pub(crate) fn write(
        &self,
        ws: &vsdx_edit::Workspace,
        matches: &[ReplaceMatch],
        with: &str,
    ) -> std::result::Result<(), gostd::Error> {
        let body = apply_replace(&self.body, matches, with);
        if self.restore(ws, &body).map_err(replace_write_err)? {
            return Ok(());
        }
        let text_el = match replace_in_stored(self.stored, &self.body, matches, with) {
            Some(el) => el,
            None => {
                vsdx_emit::text_xml(&body, &self.form)
                    .map_err(|e| cli::err!(cli::CODE_OPERATION_FAILED, "select", "{e}"))?
                    .1
            }
        };
        ws.replace_text(&self.addr, &text_el)
            .map_err(replace_write_err)
    }

    /// restore puts back the input's own Text and Character and Paragraph
    /// sections of st (edit.RestoreText) and reports true when body, the
    /// text after the replace, is the body the input showed (the same
    /// paragraphs, runs, cp, pp and field markers) and the shape's
    /// Character and Paragraph sections are still the input's: then the
    /// input's bytes read exactly as the text would. A shape the plan made,
    /// or whose input text the edit layer did not record, reports false.
    pub(crate) fn restore(
        &self,
        ws: &vsdx_edit::Workspace,
        body: &vsdx_text::Body,
    ) -> std::result::Result<bool, gostd::Error> {
        let Some(orig) = ws.input_text_shape(&self.addr)? else {
            return Ok(false);
        };
        let in_ = (*self.shape).clone();
        *in_.sheet.borrow_mut() = Some(vsdx_sheet::index(orig).0);
        let Some(eff) = self.res.text(Some(&in_)).0 else {
            return Ok(false);
        };
        if !same_body(&vsdx_text::parse(eff).0, body)
            || text_sections(orig) != text_sections(self.node)
        {
            return Ok(false);
        }
        match ws.restore_text(&self.addr) {
            Ok(()) => Ok(true),
            Err(e) if e.is(&vsdx_edit::err_no_input_text()) => Ok(false),
            Err(e) => Err(e),
        }
    }
}

/// sameBody reports whether a and b hold the same paragraphs with the
/// same pp markers and the same runs (text, cp, breaks and fields).
pub(crate) fn same_body(a: &vsdx_text::Body, b: &vsdx_text::Body) -> bool {
    a == b
}

/// textSections returns the bytes of node's own Character and Paragraph
/// Sections in document order.
pub(crate) fn text_sections(node: Node) -> Vec<u8> {
    let mut out = Vec::new();
    for c in node.elements_seq() {
        if c.local() != vsdx_vsd::ELEM_SECTION || !vsdx_vsd::is_main(c.space()) {
            continue;
        }
        if c.attr("N")
            .is_some_and(|n| n == vsdx_vsd::SECTION_CHARACTER || n == vsdx_vsd::SECTION_PARAGRAPH)
        {
            out.extend(c.bytes());
        }
    }
    out
}

/// replaceWriteErr returns err of an edit-layer call of text.replace
/// in the contract's terms: a missing shape is not_found at at, an
/// unreadable part stays unreadable_target, anything else is
/// operation_failed at at.
pub(crate) fn replace_write_err(err: gostd::Error) -> gostd::Error {
    if err.is(&vsdx_edit::err_not_found()) {
        return cli::err!(cli::CODE_NOT_FOUND, "at", "{err}").into();
    }
    if err.find::<vsdx_edit::Unreadable>().is_some() {
        return err;
    }
    cli::err!(cli::CODE_OPERATION_FAILED, "at", "{err}").into()
}
