//! text.replace at "document": the texts pptx find searches, as one text.
use crate::*;
use gostd::{Result, errorf, fmt::q};
use pptx_ops_edit::{SlideText, slide_name};
use pptx_ops_text as text;
use std::collections::HashSet;
use std::rc::Rc;

/// DocumentReplace is text.replace of every text of the deck, in find's
/// order: the slides in theirs, on each the shapes and table cells in paint
/// order and then the speaker notes. A match is counted through all of them.
/// Its slide, target and cell are not used.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DocumentReplace(pub TextReplace);

/// Found is a text that holds matches, and where it is.
struct Found {
    text: SlideText,
    /// The part of the slide it is on.
    slide: String,
    notes: bool,
    matches: i64,
}

impl Op for DocumentReplace {
    fn name(&self) -> String {
        self.0.name()
    }

    /// apply finds every match before it writes the first.
    fn apply(&mut self, t: &Rc<Tx>) -> Result<()> {
        let s = &self.0;
        let mut found = t.texts_with(&s.find)?;
        let total = found.iter().map(|f| f.matches).sum();
        let mut occurrence = s.occurrence;
        let refused = if total == 0 {
            let e = text::err_no_match();
            Some(errorf!(wrap e; "{e}: {}", q(&s.find)))
        } else if occurrence > total {
            Some(gostd::Error::of(text::OccurrenceError {
                find: s.find.clone(),
                matches: total,
                want: occurrence,
            }))
        } else if occurrence == 0 && total > 1 && !s.all {
            Some(gostd::Error::of(text::ManyError {
                find: s.find.clone(),
                matches: total,
            }))
        } else {
            None
        };
        if let Some(err) = refused {
            return Err(replace_err(plan::DOCUMENT, err));
        }
        if occurrence > 0 {
            // The one text that holds it, and which of its matches it is.
            let i = found.iter().position(|f| {
                let here = occurrence <= f.matches;
                occurrence -= if here { 0 } else { f.matches };
                here
            });
            found = i.map(|i| found.swap_remove(i)).into_iter().collect();
        }
        for of_part in found.chunk_by(|a, b| a.text.ref_.part() == b.text.ref_.part()) {
            let texts: Vec<SlideText> = of_part.iter().map(|f| f.text.clone()).collect();
            let handles =
                t.ws.text_handles(&texts)
                    .map_err(|err| refuse_at("at", "", err))?;
            for (f, h) in of_part.iter().zip(handles) {
                let slide = slide_name(&f.slide);
                let write =
                    || text::replace_text(&*h, &s.find, &s.with, s.all, occurrence).map(|_| ());
                if f.notes {
                    write().map_err(|err| replace_err(&format!("{slide} notes"), err))?;
                    t.noted_slides.borrow_mut().push(slide);
                    continue;
                }
                let at = f.text.address();
                t.note_stale_picture(&h, &at, write)
                    .map_err(|err| replace_err(&at, err))?;
                let mut slides = t.replaced_slides.borrow_mut();
                if slides.last() != Some(&slide) {
                    slides.push(slide);
                }
            }
        }
        Ok(())
    }
}

impl Tx {
    /// texts_with returns the texts of the deck that hold select, in find's
    /// order. A slide, table or notes slide that cannot be read is left out,
    /// as find leaves it out with a note.
    fn texts_with(&self, select: &str) -> Result<Vec<Found>> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for slide in self.ws.slides()? {
            if !seen.insert(slide.clone()) {
                continue;
            }
            let Ok(texts) = self.ws.text_places(&slide) else {
                continue;
            };
            let notes = self.notes_text_of(&slide);
            let texts = texts.into_iter().map(|t| (t, false));
            for (text, notes) in texts.chain(notes.map(|t| (t, true))) {
                let matches = text::count(text.body, select);
                if matches > 0 {
                    out.push(Found {
                        text,
                        slide: slide.clone(),
                        notes,
                        matches,
                    });
                }
            }
        }
        Ok(out)
    }

    /// notes_text_of returns the text of the slide's speaker notes, None
    /// when it has none or they cannot be read.
    fn notes_text_of(&self, slide: &str) -> Option<SlideText> {
        let rels = self.pkg.rels(slide).ok()?;
        let notes = self.notes_slide_of(slide, &rels).ok()?;
        if notes.is_empty() {
            return None;
        }
        self.ws.notes_text(&notes).ok()?
    }

    /// replaced_slides returns the addresses of the slides on which a
    /// text.replace over the document wrote a text, in order (a slide may
    /// repeat).
    pub fn replaced_slides(&self) -> Vec<String> {
        self.replaced_slides.borrow().clone()
    }
}
