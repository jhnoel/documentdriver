use crate::*;
use docx_model::View;
use ooxml_tree::Node;

/// CONTEXT is how many characters a listed match shows on each side.
const CONTEXT: usize = 30;

/// MOST_LISTED is the most matches a refusal lists.
const MOST_LISTED: usize = 50;

/// Found is one match of a text looked for in the whole document.
#[derive(Clone)]
pub(crate) struct Found {
    pub(crate) part: String,
    pub(crate) p: Node,
    pub(crate) id: String,
    /// Its characters in the paragraph's final view.
    pub(crate) start: i64,
    pub(crate) end: i64,
    /// Which match in its paragraph it is, from 1.
    pub(crate) nth: u64,
}

impl Found {
    /// line is the match as a refusal lists it: its number in the document,
    /// its paragraph's address and the text around it.
    fn line(&self, number: usize) -> String {
        let text: Vec<char> = docx_span::read(self.p)
            .text(View::Current)
            .chars()
            .collect();
        let (start, end) = (self.start as usize, self.end as usize);
        let (from, to) = (
            start.saturating_sub(CONTEXT),
            end.saturating_add(CONTEXT).min(text.len()),
        );
        let around = text.get(from..to).unwrap_or_default().iter();
        let around: String = around
            .map(|c| if c.is_control() { ' ' } else { *c })
            .collect();
        let more = |cut| if cut { "\u{2026}" } else { "" };
        format!(
            "{number}: {} {}{}{}",
            self.id,
            more(from > 0),
            around,
            more(to < text.len())
        )
    }
}

impl Env {
    /// find_everywhere are the matches of select in every paragraph find
    /// looks in, in its order: the body, its text boxes, the headers and
    /// footers, and the notes.
    fn find_everywhere(&self, select: &str) -> std::result::Result<Vec<Found>, gostd::Error> {
        let mut found = Vec::new();
        for s in self.document_paragraphs()? {
            let matches = span_find(s.paragraph, select);
            if matches.is_empty() {
                continue;
            }
            let id = self.work().story_address(s.paragraph);
            found.extend((1..).zip(matches).map(|(nth, m)| Found {
                part: s.part.to_string(),
                p: s.paragraph,
                id: id.to_string(),
                start: m.start,
                end: m.end,
                nth,
            }));
        }
        Ok(found)
    }

    /// find_unique is find_everywhere with one match picked: the only one,
    /// or occurrence's, counted through the document. all keeps every match.
    /// A refusal of several lists each with its paragraph's address; ways
    /// says what else the operation takes than a longer select.
    pub(crate) fn find_unique(
        &self,
        select: &str,
        occurrence: Option<&Whole>,
        all: bool,
        ways: &str,
    ) -> std::result::Result<Vec<Found>, gostd::Error> {
        let mut found = self.find_everywhere(select)?;
        let n = found.len();
        match occurrence {
            _ if n == 0 => Err(reject(
                "not_found",
                "select",
                "select is nowhere in the document's current text; it must lie within one paragraph and match exactly, capitals included",
            )),
            Some(k) if k.0 > n as u64 => Err(reject(
                "not_found",
                "occurrence",
                format!(
                    "occurrence {} is out of range: the document has select {n} times",
                    k.0
                ),
            )),
            Some(k) => Ok(vec![found.swap_remove((k.0 - 1) as usize)]),
            None if n > 1 && !all => {
                let listed = found.iter().take(MOST_LISTED);
                let mut lines: Vec<String> = (1..).zip(listed).map(|(i, m)| m.line(i)).collect();
                if n > MOST_LISTED {
                    lines.push(format!("and {} more", n - MOST_LISTED));
                }
                Err(Rejection {
                    code: "ambiguous".into(),
                    field: "select".into(),
                    matches: n as i64,
                    msg: format!(
                        "the document has select {n} times, listed in detail: make select longer, or give at, the address of the paragraph, or occurrence, the number of the match{ways}"
                    ),
                    detail: lines.join("\n"),
                    ..Default::default()
                }
                .into())
            }
            None => Ok(found),
        }
    }

    /// text_place is the paragraph an operation's at names and the
    /// occurrence of select meant in it. Without at, select is looked for in
    /// the whole document (find_unique).
    pub(crate) fn text_place(
        &self,
        at: Option<&ParagraphAddress>,
        select: Option<&str>,
        occurrence: Option<&Whole>,
    ) -> std::result::Result<(ParagraphAddress, Option<Whole>), gostd::Error> {
        if let Some(at) = at {
            return Ok((at.clone(), occurrence.cloned()));
        }
        // The rules require select where at is left out.
        let found = self.find_unique(select.unwrap_or_default(), occurrence, false, "")?;
        let one = &found[0];
        Ok((ParagraphAddress(one.id.clone()), Some(Whole(one.nth))))
    }
}
