use crate::*;
use std::rc::Rc;

/// InsertText is text.insert (the contract's own; docxdriver has no counterpart).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct InsertText {
    #[tag(
        json = "at",
        default_ = "null",
        doc = "The paragraph: its id as find shows it (0A1B2C3D), a cell that holds one paragraph (table:1/row:2/cell:1), or $name. Left out: the one place in the document where select is; needed without select."
    )]
    pub at: Option<ParagraphAddress>,
    #[tag(
        json = "select",
        doc = "Insert just before or after this text; omitted, at the start (`before`) or end (`after`) of the paragraph.",
        default_ = "null"
    )]
    pub select: Option<String>,
    #[tag(
        json = "occurrence",
        default_ = "null",
        doc = "Which match of select, counting from 1; needed when select is there more than once."
    )]
    pub occurrence: Option<Whole>,
    #[tag(
        json = "position",
        doc = "Before or after select, or the paragraph's start or end."
    )]
    pub position: InsertPosition,
    #[tag(
        json = "with",
        doc = "Plain text: a tab is \\t, a line break \\n; no U+FFFC. One of with and html.",
        default_ = "null"
    )]
    pub with: Option<String>,
    #[tag(
        json = "html",
        doc = "Instead of with: inline HTML of text, <footnote> and <endnote> elements (a <br> is a line break). Each <footnote> or <endnote>, whose content is the note's inline content, is a new note with its reference there. Text takes the run properties with's would.",
        default_ = "null"
    )]
    pub html: Option<String>,
}

impl Spec for InsertText {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opTextInsert is text.insert's entry in the operation table.
pub(crate) fn op_text_insert() -> OpDef {
    OpDef {
        name: "text.insert".into(),
        new: Some(Rc::new(|| Box::new(InsertText::default()))),
        rules: insert_text_rules(),
        ..Default::default()
    }
}

impl InsertText {
    /// Run inserts plain text at an insertion point of the paragraph's final
    /// view (docs/contract.md, section 6): just before or after the selected
    /// text, or at the start or end of the paragraph. The new text is one run
    /// wearing the run properties of the text before the point (else after
    /// it; breaks passed over, typingRPr), recorded as a tracked insertion; inside or beside the author's own
    /// pending insertion it joins that insertion. It is text.replace of an
    /// empty range: the text around the point is never rewritten, so the
    /// direct-mode guard of a replacement does not apply. Beside text in a
    /// direction wrapper the new text goes into it (anchorDirection). With html, the text
    /// and the references of new footnotes and endnotes (insertPieces) go in
    /// at the point as one insertion, the notes into their notes parts.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let (at, occurrence) = env.text_place(
            self.at.as_ref(),
            self.select.as_deref(),
            self.occurrence.as_ref(),
        )?;
        let mut t = env.text_target_of(&at)?;
        t.beside = true;
        t.anchor_after = self.position.0 == "after";
        t.edge = match (t.anchor_after, &self.select) {
            (false, _) => Edge::Before,
            (true, Some(_)) => Edge::After,
            (true, None) => Edge::Last,
        };
        if let Some(with) = &self.with {
            check_with("with", with)?;
        }
        let pieces = match &self.html {
            Some(html) => Some(insert_pieces(html)?),
            None => None,
        };
        let mut point = 0;
        if let Some(select) = &self.select {
            let (cs, ce, _) = select_one(t.p, &t.id, select, occurrence.as_ref())?;
            point = if self.position.0 == "after" { ce } else { cs };
        } else if self.position.0 == "after" {
            point = docx_span::read(t.p)
                .text(docx_model::View::Current)
                .chars()
                .count() as i64;
        }
        let field = anchor_field(self.select.as_ref());
        if let Some(pieces) = pieces {
            return env.insert_pieces(&t, point, &pieces, &field);
        }
        // The rules require one of with and html.
        let with = self.with.clone().unwrap_or_default();
        env.edit_text(
            &t,
            &[TextEditInner {
                cs: point,
                ce: point,
                with,
                sel: field,
                field: "with".into(),
            }],
        )
    }
}
