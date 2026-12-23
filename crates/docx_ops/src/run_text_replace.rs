use crate::*;
use std::rc::Rc;

/// ReplaceText is text.replace (docxdriver's replace_text).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct ReplaceText {
    #[tag(
        json = "at",
        doc = "The paragraph: its id as read shows it (0A1B2C3D), a cell that holds one paragraph (table:1/row:2/cell:1), or $name."
    )]
    pub at: ParagraphAddress,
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
        doc = "Which match of select, counting from 1; needed when select is there more than once."
    )]
    pub occurrence: Option<Whole>,
    #[tag(
        json = "all,omitzero",
        doc = "Replace every match of `select` in the paragraph. Not with `occurrence`.",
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
    /// Run replaces the selected text of a paragraph's final view (typed.rs
    /// replace_text_typed; with all, every non-overlapping match, as
    /// revise_text's all does) through the text engine (span_text.go): word by
    /// word, a tracked deletion and insertion per changed word, the new text
    /// wearing the run properties of what it replaces: the new text takes the
    /// place of the first selected character, its formatting and, when that
    /// character is in a link, the link (rulings B8; a link the replacement
    /// leaves without content is removed, Reviser.Finish). A selection crossing a
    /// comment, field, drawing, note or content control is refused; in direct
    /// mode so is one overlapping a tracked change or a comment range.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        env.use_redline(self.redline.as_ref());
        let t = env.text_target_of(&self.at)?;
        check_with("with", &self.with)?;
        let edit = |cs, ce| TextEditInner {
            cs,
            ce,
            with: self.with.clone(),
            sel: "select".into(),
            field: "with".into(),
        };
        let edits: Vec<TextEditInner> = if self.all {
            let ms = span_find(t.p, &self.select);
            if ms.is_empty() {
                select_one(t.p, &t.id, &self.select, None)?;
                return Ok(());
            }
            ms.iter().map(|m| edit(m.start, m.end)).collect()
        } else {
            let (cs, ce, _) = select_one(t.p, &t.id, &self.select, self.occurrence.as_ref())?;
            vec![edit(cs, ce)]
        };
        env.edit_text(&t, &edits)
    }
}
