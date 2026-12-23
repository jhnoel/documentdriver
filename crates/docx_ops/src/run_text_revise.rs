use crate::*;
use ooxml_tree::Node;
use std::rc::Rc;

/// ReviseText is text.revise (docxdriver's revise_text).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct ReviseText {
    #[tag(
        json = "at",
        default_ = "null",
        doc = "The paragraph: its id as read shows it (0A1B2C3D), a cell that holds one paragraph (table:1/row:2/cell:1), or $name."
    )]
    pub at: Option<ParagraphAddress>,
    #[tag(
        json = "all,omitzero",
        doc = "The whole body, in place of at.",
        default_ = "false"
    )]
    pub all: bool,
    #[tag(
        json = "within",
        default_ = "null",
        doc = "The text to look in: only matches inside it count. Left out: all of at."
    )]
    pub within: Option<String>,
    #[tag(
        json = "occurrence",
        default_ = "null",
        doc = "Which match of within, counting from 1."
    )]
    pub occurrence: Option<Whole>,
    #[tag(
        json = "edits",
        doc = "The replacements, all found in the text as it was before the operation."
    )]
    pub edits: Vec<TextEdit>,
    #[tag(
        json = "redline",
        default_ = "null",
        doc = "How a tracked replacement is marked: diff compares the old and the new text word by word, a punctuation mark being a word of its own, and marks only what differs (from 4.50 to 4.75 it marks 50 and 75); exact marks the whole old text deleted and the whole new text inserted. Default: the plan's redline, diff without one. Refused in direct mode."
    )]
    pub redline: Option<Redline>,
}

impl Spec for ReviseText {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opTextRevise is text.revise's entry in the operation table.
pub(crate) fn op_text_revise() -> OpDef {
    OpDef {
        name: "text.revise".into(),
        new: Some(Rc::new(|| Box::new(ReviseText::default()))),
        rules: revise_text_rules(),
        direct_guards: TEXT_GUARD.iter().map(|s| s.to_string()).collect(),
        ..Default::default()
    }
}

/// reviseRegion is one paragraph region the scope covers, in final-view
/// characters of the paragraph as the operation found it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ReviseRegion {
    pub(crate) part: String,
    pub(crate) p: Node,
    pub(crate) id: String,
    pub(crate) text: Rc<[char]>,
    pub(crate) start: i64,
    pub(crate) end: i64,
}

/// reviseSpan is one edit's match: region, final-view range, edit index.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ReviseSpan {
    pub(crate) region: i64,
    pub(crate) start: i64,
    pub(crate) end: i64,
    pub(crate) edit: i64,
}

/// preview quotes text, cut at 240 characters (typed.rs preview).
pub(crate) fn preview(text: &str) -> String {
    if gostd::unicode::utf8::rune_count_in_string(text) <= 240 {
        return gostd::fmt::q(text);
    }
    gostd::fmt::q(&text.chars().take(240).collect::<String>()) + "…"
}

/// charMatches are the non-overlapping matches of needle in text, in
/// characters.
pub(crate) fn char_matches(text: &[char], needle: &str) -> Vec<[i64; 2]> {
    if needle.is_empty() {
        return Vec::new();
    }
    let s: String = text.iter().collect();
    let n = needle.chars().count() as i64;
    let mut out = Vec::new();
    let (mut from, mut chars) = (0, 0);
    for (i, _) in s.match_indices(needle) {
        chars += s[from..i].chars().count() as i64;
        out.push([chars, chars + n]);
        chars += n;
        from = i + needle.len();
    }
    out
}

impl ReviseText {
    /// candidates are the paragraphs the operation may edit: at's, or (all)
    /// every paragraph of the main document part with its address (typed.rs
    /// addressable_paragraphs), the stored copies of text boxes apart.
    pub(crate) fn candidates(
        &self,
        env: &Env,
    ) -> std::result::Result<Vec<ReviseRegion>, gostd::Error> {
        let region = |part: String, p, id| ReviseRegion {
            part,
            p,
            id,
            text: Rc::default(),
            start: 0,
            end: 0,
        };
        if let Some(at) = &self.at {
            let (part, p, id) = env.text_paragraph(at)?;
            return Ok(vec![region(part, p, id)]);
        }
        let (main, x) = env.main()?;
        let mut out = Vec::new();
        for p in x.shown_paragraphs() {
            if let Some(id) = env.work().para_id(p) {
                out.push(region(main.clone(), p, id.id));
            } else if let Some(v) =
                docx_model::attr(p, "paraId").filter(|v| docx_model::is_stored_para_id(v))
            {
                // A paragraph an earlier operation created.
                out.push(region(main.clone(), p, gostd::strings::to_upper(&v)));
            }
        }
        Ok(out)
    }

    /// Run makes several exact replacements inside one scope (typed.rs
    /// revise_text_typed): a paragraph (at), a match of within (in at, or in
    /// the document, with all), or the whole document (all); every edit's select is matched
    /// in the scope as it stands when the operation starts, so earlier edits
    /// never shift later ones, and edits may not overlap. Each replacement
    /// goes through the text engine as text.replace's does.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        env.use_redline(self.redline.as_ref());
        for (i, e) in self.edits.iter().enumerate() {
            check_with(&format!("edits[{i}].with"), &e.with)?;
        }
        let mut cands = self.candidates(env)?;
        // The paragraph refusals name, "" when the scope is the document.
        let at = match (&self.at, cands.first()) {
            (Some(_), Some(c)) => c.id.clone(),
            _ => String::new(),
        };
        let fail = |code: &str, field: &str, msg: String| {
            let msg = if at.is_empty() {
                msg
            } else {
                format!("blocked in paragraph {at}: {msg}")
            };
            reject(code, field, msg)
        };
        for c in &mut cands {
            c.text = docx_span::read(c.p)
                .text(docx_model::View::Current)
                .chars()
                .collect();
        }
        let regions = self.regions(cands, &at, &fail)?;
        let scope = match (&self.within, &self.at, regions.first()) {
            (Some(within), _, _) => format!("within {}", gostd::fmt::q(within)),
            (None, Some(_), Some(r)) => {
                format!(
                    "this paragraph (current visible text: {})",
                    preview(&r.text.iter().collect::<String>())
                )
            }
            _ => "the document".into(),
        };
        let mut spans: Vec<ReviseSpan> = Vec::new();
        for (i, e) in self.edits.iter().enumerate() {
            let mut ms = Vec::new();
            for (r, reg) in regions.iter().enumerate() {
                for m in char_matches(&reg.text[reg.start as usize..reg.end as usize], &e.select) {
                    ms.push(ReviseSpan {
                        region: r as i64,
                        start: reg.start + m[0],
                        end: reg.start + m[1],
                        edit: i as i64,
                    });
                }
            }
            let field = format!("edits[{i}]");
            let n = ms.len();
            let select = gostd::fmt::q(&e.select);
            if n == 0 {
                return Err(fail(
                    "not_found",
                    &(field + ".select"),
                    format!("edits[{i}].select {select} matched nothing in {scope}"),
                ));
            } else if e.all {
                spans.append(&mut ms);
            } else if let Some(Whole(occurrence)) = e.occurrence {
                // The rules require an occurrence of at least 1.
                match ms.get(usize::try_from(occurrence).unwrap_or(0).wrapping_sub(1)) {
                    Some(m) => spans.push(*m),
                    None => {
                        return Err(fail(
                            "not_found",
                            &(field + ".occurrence"),
                            format!(
                                "edits[{i}].occurrence {occurrence} is out of range: select {select} matched {n} times in {scope}"
                            ),
                        ));
                    }
                }
            } else if n == 1 {
                spans.push(ms[0]);
            } else {
                let err = fail(
                    "ambiguous",
                    &(field + ".select"),
                    format!(
                        "edits[{i}].select {select} matched {n} times in {scope} — narrow the scope with within, lengthen select, or pass occurrence or all"
                    ),
                );
                return Err(with_matches(err, n as i64));
            }
        }
        spans.sort_by_key(|s| (s.region, s.start, s.end));
        for pair in spans.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if a.region == b.region && b.start < a.end {
                return Err(reject(
                    "operation_failed",
                    "edits",
                    format!(
                        "blocked in paragraph {}: edits[{}] and edits[{}] select overlapping text; combine them into one edit",
                        regions[a.region as usize].id,
                        a.edit.min(b.edit),
                        a.edit.max(b.edit)
                    ),
                ));
            }
        }
        let mut story: Option<Rc<ooxml_edit::Handle>> = None;
        for of in spans.chunk_by(|a, b| a.region == b.region) {
            let reg = &regions[of[0].region as usize];
            let edits: Vec<TextEditInner> = of
                .iter()
                .map(|s| TextEditInner {
                    cs: s.start,
                    ce: s.end,
                    with: self.edits[s.edit as usize].with.clone(),
                    sel: format!("edits[{}].select", s.edit),
                    field: format!("edits[{}].with", s.edit),
                })
                .collect();
            // One handle for the operation: the Reviser finishes every
            // revision it authored through the handle of the first.
            let h = match &story {
                Some(h) => h.clone(),
                None if self.at.is_some() => env.work().core().range(
                    &reg.part,
                    &format!("paragraph {}", reg.id),
                    reg.p,
                    reg.p,
                )?,
                None => env.body_story()?,
            };
            story = Some(h.clone());
            let (ws, part) = (env.work().clone(), reg.part.clone());
            let t = TextTarget {
                part: reg.part.clone(),
                p: reg.p,
                id: reg.id.clone(),
                h,
                ids: Rc::new(move || ws.revision_id(&part)),
                beside: false,
                anchor_after: false,
                edge: Edge::Joined,
            };
            env.edit_text(&t, &edits)?;
        }
        Ok(())
    }

    /// regions resolves the scope: within's one match (occurrence picks one of
    /// several), or each candidate paragraph whole.
    pub(crate) fn regions(
        &self,
        mut cands: Vec<ReviseRegion>,
        at: &str,
        fail: &dyn Fn(&str, &str, String) -> gostd::Error,
    ) -> std::result::Result<Vec<ReviseRegion>, gostd::Error> {
        let Some(within) = &self.within else {
            for c in &mut cands {
                c.start = 0;
                c.end = c.text.len() as i64;
            }
            return Ok(cands);
        };
        let mut found = Vec::new();
        for c in &cands {
            for m in char_matches(&c.text, within) {
                found.push(ReviseRegion {
                    start: m[0],
                    end: m[1],
                    ..c.clone()
                });
            }
        }
        let place = if at.is_empty() {
            "the document"
        } else {
            "this paragraph"
        };
        let n = found.len();
        if n == 0 {
            let detail = match cands.first() {
                Some(c) if !at.is_empty() => {
                    format!(
                        " (current visible text: {})",
                        preview(&c.text.iter().collect::<String>())
                    )
                }
                _ => String::new(),
            };
            let clause = cands
                .iter()
                .map(|c| hidden_clause(&docx_span::read(c.p), within, false))
                .find(|clause| !clause.is_empty())
                .unwrap_or_default();
            let within = gostd::fmt::q(within);
            return Err(fail(
                "not_found",
                "within",
                format!("within {within} matched nothing in {place}{detail}{clause}"),
            ));
        }
        if let Some(Whole(occurrence)) = self.occurrence {
            // The rules require an occurrence of at least 1.
            let i = usize::try_from(occurrence).unwrap_or(0).wrapping_sub(1);
            if i < n {
                return Ok(vec![found.swap_remove(i)]);
            }
            return Err(fail(
                "not_found",
                "occurrence",
                format!(
                    "occurrence {occurrence} is out of range: within matched {n} times in {place}"
                ),
            ));
        }
        if n == 1 {
            return Ok(found);
        }
        let mut ids: Vec<&str> = found.iter().map(|f| f.id.as_str()).collect();
        ids.dedup();
        ids.truncate(8);
        let err = fail(
            "ambiguous",
            "within",
            format!(
                "within {} matched {n} times in {place} (paragraphs {}) — lengthen it, pass at, or pass occurrence (1-based)",
                gostd::fmt::q(within),
                ids.join(", ")
            ),
        );
        Err(with_matches(err, n as i64))
    }
}

impl Env {
    /// bodyStory opens a region over the main document's body (its root when
    /// it has none).
    pub(crate) fn body_story(&self) -> std::result::Result<Rc<ooxml_edit::Handle>, gostd::Error> {
        let (main, x) = self.main()?;
        match x.body().or_else(|| x.root()) {
            Some(root) => Ok(self.story(&main, root)),
            None => Err(gostd::errors::new(
                "text.revise: the main document has no root element",
            )),
        }
    }
}
