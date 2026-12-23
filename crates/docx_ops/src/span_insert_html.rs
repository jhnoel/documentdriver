use crate::*;
use docx_html::{AtomKind, BrKind};

/// htmlPiece is one piece of text.insert's html: text (tabs and line
/// breaks as "\t" and "\n") or a new note's body and kind.
#[derive(Clone, Default)]
pub(crate) struct HtmlPiece {
    pub(crate) text: String,
    pub(crate) note: Vec<docx_html::Atom>,
    pub(crate) kind: docx_build::NoteKind,
    /// isNote tells an empty note from text.
    pub(crate) is_note: bool,
}

/// insertPieces parses text.insert's html into pieces, refusing whatever
/// is not text, a line break, a tab, a footnote or an endnote.
pub(crate) fn insert_pieces(s: &str) -> std::result::Result<Vec<HtmlPiece>, gostd::Error> {
    let c = parse_paragraph_html(s).map_err(|err| parse_rejection(&err, "html"))?;
    if let Some(attrs) = &c.attrs {
        return Err(reject(
            "invalid_operation",
            "html",
            format!(
                "text.insert html is inline content: text, <footnote> and <endnote>, not a <{}>; paragraph.insert adds a paragraph",
                attrs.tag
            ),
        ));
    }
    let mut out = Vec::new();
    let mut text = String::new();
    let flush = |text: &mut String, out: &mut Vec<HtmlPiece>| {
        if !text.is_empty() {
            out.push(HtmlPiece {
                text: std::mem::take(text),
                ..Default::default()
            });
        }
    };
    for a in &c.atoms {
        match a.kind {
            _ if a.link.ok => {
                return Err(reject(
                    "invalid_operation",
                    "html<a>",
                    "text.insert html holds text, <footnote> and <endnote> only; write a link with paragraph.replace",
                ));
            }
            AtomKind::AtomChar if a.fmt == docx_html::Fmt::default() => text.push_str(&a.text),
            AtomKind::AtomChar => {
                return Err(reject(
                    "invalid_operation",
                    "html",
                    "text.insert html holds text, <footnote> and <endnote> only: its text takes the formatting with's would; format it with text.format, or write formatted content with paragraph.replace",
                ));
            }
            AtomKind::AtomTab => text.push('\t'),
            AtomKind::AtomBr if a.br == BrKind::BrLine => text.push('\n'),
            AtomKind::AtomNote => {
                flush(&mut text, &mut out);
                let object = a.atom_object.as_deref();
                out.push(HtmlPiece {
                    text: String::new(),
                    note: object.map(|o| o.body.clone()).unwrap_or_default(),
                    kind: docx_build::kind_of(object.is_some_and(|o| o.endnote)),
                    is_note: true,
                });
            }
            _ => {
                return Err(reject(
                    "invalid_operation",
                    "html",
                    "text.insert html holds text, line breaks, <footnote> and <endnote> only; write an equation, a page or column break or other content with paragraph.replace",
                ));
            }
        }
    }
    flush(&mut text, &mut out);
    for p in &out {
        check_with("html", &p.text)?;
    }
    Ok(out)
}

impl Env {
    /// insertPieces inserts pieces at final-view character point of t's
    /// paragraph: the text wearing the run properties of the text before the
    /// point (else after it), as insertText gives them, and each new note's
    /// reference, as one insertion. No pieces write nothing. A point that
    /// cannot be isolated is refused at field, the field that placed it.
    pub(crate) fn insert_pieces(
        &self,
        t: &TextTarget,
        point: i64,
        pieces: &[HtmlPiece],
        field: &str,
    ) -> std::result::Result<(), gostd::Error> {
        if pieces.is_empty() {
            return Ok(());
        }
        if pieces
            .iter()
            .any(|p| p.text.contains(docx_model::OBJECT_CHAR))
        {
            return Err(reject(
                "operation_failed",
                "html",
                format!(
                    "blocked in paragraph {}: html holds U+FFFC, which stands for an equation or other object — text.insert cannot create one",
                    t.id
                ),
            ));
        }
        let para = docx_span::read(t.p);
        let like = typing_r_pr(&para, point, false);
        let off = para.point(docx_model::View::Current, point)?;
        ruby_guard(
            &para,
            &t.id,
            docx_span::Span {
                para: t.p,
                start: off,
                end: off,
            },
            field,
        )?;
        let stay = self.anchor_direction(t, &para, point);
        let write = self.note_writer(&t.part, t.p, &t.id);
        let mut runs = Vec::with_capacity(pieces.len());
        for p in pieces {
            if !p.is_note {
                runs.push(RunPiece {
                    text: p.text.clone(),
                    note: None,
                });
                continue;
            }
            let note = write(p.kind, &p.note).map_err(|err| build_rejection(&err, "html"))?;
            runs.push(RunPiece {
                text: String::new(),
                note: Some(note),
            });
        }
        let mut reading = docx_span::Reading::new(docx_span::read(t.p));
        self.insert_runs(t, &mut reading, off, stay, &runs, like, true, field)
    }
}
