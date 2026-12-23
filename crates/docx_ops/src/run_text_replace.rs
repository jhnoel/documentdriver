use crate::*;
use std::rc::Rc;

/// ReplaceText is text.replace (docxdriver's replace_text).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct ReplaceText {
    #[tag(
        json = "at",
        doc = "The paragraph: its id as read shows it (0A1B2C3D), a cell that holds one paragraph (table:1/row:2/cell:1), or $name. \"document\" is the whole document: all the text find searches, in its order: the body with its tables, text boxes, headers and footers, then notes; not comments."
    )]
    pub at: TextPlace,
    #[tag(json = "select", doc = "The exact text, as read shows it.")]
    pub select: String,
    #[tag(
        json = "with",
        doc = "Plain text: a tab is \\t, a line break \\n. An equation or other object in the selection (U+FFFC in select) must stay U+FFFC in `with`; one cannot be made or removed here."
    )]
    pub with: String,
    #[tag(
        json = "occurrence",
        default_ = "null",
        doc = "Which match of select in at, counting from 1; needed when select is there more than once."
    )]
    pub occurrence: Option<Whole>,
    #[tag(
        json = "all,omitzero",
        doc = "Replace every match of `select` in `at`. Not with `occurrence`.",
        default_ = "false"
    )]
    pub all: bool,
    #[tag(
        json = "redline",
        default_ = "null",
        doc = "How a tracked replacement is marked: diff compares the old and the new text word by word, a punctuation mark being a word of its own, and marks only what differs (from 4.50 to 4.75 it marks 50 and 75); exact marks the whole old text deleted and the whole new text inserted. Default: the plan's redline, diff without one. Refused in direct mode."
    )]
    pub redline: Option<Redline>,
}

impl Spec for ReplaceText {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opTextReplace is text.replace's entry in the operation table.
pub(crate) fn op_text_replace() -> OpDef {
    OpDef {
        name: "text.replace".into(),
        new: Some(Rc::new(|| Box::new(ReplaceText::default()))),
        rules: replace_text_rules(),
        direct_guards: TEXT_GUARD.iter().map(|s| s.to_string()).collect(),
        ..Default::default()
    }
}

impl ReplaceText {
    /// edit is the replacement of the characters cs to ce of a paragraph.
    fn edit(&self, cs: i64, ce: i64) -> TextEditInner {
        TextEditInner {
            cs,
            ce,
            with: self.with.clone(),
            sel: "select".into(),
            field: "with".into(),
        }
    }

    /// everywhere replaces the matches in every paragraph of the document,
    /// counted in the order of its parts: the body, the headers, the footers
    /// and the notes. Text in a paragraph without an address is refused, so
    /// that no match is passed by in silence.
    fn everywhere(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let mut found = Vec::new();
        let paragraphs = env.document_paragraphs()?;
        for s in &paragraphs {
            let matches = span_find(s.paragraph, &self.select);
            let Some(id) = &s.address else {
                if matches.is_empty() {
                    continue;
                }
                return Err(reject(
                    "operation_failed",
                    "at",
                    format!(
                        "{} has select in a paragraph without an id, which text.replace cannot reach: nothing is replaced — replace the text paragraph by paragraph, and a header or footer whole with header.set or footer.set",
                        docx_model::rooted(&s.part)
                    ),
                ));
            };
            found.extend(matches.into_iter().map(|m| (s, id, m)));
        }
        let n = found.len();
        match self.occurrence {
            _ if n == 0 => {
                return Err(reject(
                    "not_found",
                    "select",
                    "select is nowhere in the document's current text; it must lie within one paragraph and match exactly, capitals included",
                ));
            }
            Some(k) if k.0 > n as u64 => {
                return Err(reject(
                    "not_found",
                    "occurrence",
                    format!(
                        "occurrence {} is out of range: the document has select {n} times",
                        k.0
                    ),
                ));
            }
            Some(k) => found = vec![found.swap_remove((k.0 - 1) as usize)],
            None if n > 1 && !self.all => {
                return Err(Rejection {
                    code: "ambiguous".into(),
                    field: "select".into(),
                    matches: n as i64,
                    msg: format!(
                        "the document has select {n} times: write \"all\": true to replace each, or the occurrence, from 1"
                    ),
                    ..Default::default()
                }
                .into());
            }
            None => {}
        }
        for same in found.chunk_by(|a, b| a.1 == b.1) {
            let (s, id, _) = &same[0];
            outside_body(s.paragraph, id)?;
            let t = env.text_target(s.part.to_string(), s.paragraph, id.to_string())?;
            let edits: Vec<_> = same
                .iter()
                .map(|(_, _, m)| self.edit(m.start, m.end))
                .collect();
            env.edit_text(&t, &edits)?;
        }
        Ok(())
    }

    /// Run replaces the selected text of a paragraph's final view (typed.rs
    /// replace_text_typed; with all, every non-overlapping match, as
    /// revise_text's all does) through the text engine (span_text.go): word by
    /// word, a tracked deletion and insertion per changed word, the new text
    /// wearing the run properties of what it replaces: the new text takes the
    /// place of the first selected character, its formatting and, when that
    /// character is in a link, the link (rulings B8; a link the replacement
    /// leaves without content is removed, Reviser.Finish). A selection crossing a
    /// comment, field, drawing, note or content control is refused; in direct
    /// mode so is one overlapping a tracked change, and one that holds a
    /// comment's whole range is not: the comment stays on the new text.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        env.use_redline(self.redline.as_ref());
        check_with("with", &self.with)?;
        if self.at.is_document() {
            return self.everywhere(env);
        }
        let t = env.text_target_of(&ParagraphAddress(self.at.0.clone()))?;
        outside_body(t.p, &t.id)?;
        let edits: Vec<TextEditInner> = if self.all {
            let ms = span_find(t.p, &self.select);
            if ms.is_empty() {
                select_one(t.p, &t.id, &self.select, None)?;
                return Ok(());
            }
            ms.iter().map(|m| self.edit(m.start, m.end)).collect()
        } else {
            let (cs, ce, _) = select_one(t.p, &t.id, &self.select, self.occurrence.as_ref())?;
            vec![self.edit(cs, ce)]
        };
        env.edit_text(&t, &edits)
    }
}
