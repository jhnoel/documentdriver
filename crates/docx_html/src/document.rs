//! Document HTML (docx create): the lowered event stream is split into
//! sections and their leading header/footer slots, and each piece is
//! parsed on its own. Compiling the pieces into WordprocessingML is the
//! build side's; it raises the err fields in the order they stand: each
//! slot's as the split meets it, then each body's.

use crate::*;
use gostd::unicode::is_space as white;
use std::rc::Rc;

/// Chrome is a header or footer slot authored at the start of a section.
#[derive(Clone, Default)]
pub struct Chrome {
    /// "hdr" or "ftr"
    pub scope: String,
    /// "default", "first" or "even"
    pub kind: String,
    /// empty for an empty slot
    pub items: Vec<Item>,
    /// the slot's dialect error, if any
    pub err: Option<gostd::Error>,
}

/// Section is one section of document HTML.
#[derive(Clone, Default)]
pub struct Section {
    /// <section first-page>
    pub title_page: bool,
    pub slots: Vec<Chrome>,
    pub body: Vec<Item>,
    /// the body's dialect error, if any
    pub body_err: Option<gostd::Error>,
    /// BodyBlank reports a body with no content at all (whitespace only).
    pub body_blank: bool,
}

/// Note is one note of read's <aside data-notes>: its kind, its id (the
/// data-note-id its references carry) and its content as blocks.
#[derive(Clone, Default)]
pub struct Note {
    pub endnote: bool,
    pub id: String,
    pub items: Vec<Item>,
    /// the note's dialect error, if any
    pub err: Option<gostd::Error>,
}

/// ParseDocument is ParseDocumentNotes for a caller that takes no notes:
/// a document holding <aside data-notes> is refused.
pub fn parse_document(input: &str, eq: LatexToOMML<'_>) -> gostd::Result<Vec<Section>> {
    let (sections, notes) = parse_document_notes(input, eq)?;
    if !notes.is_empty() {
        gostd::bail!("<aside data-notes> is not accepted here");
    }
    Ok(sections)
}

/// ParseDocumentNotes lowers document HTML and splits it into sections and
/// the notes of its <aside data-notes> elements, in document order. A
/// lowering error fails the whole document; the dialect errors of each
/// piece are returned with the piece.
pub fn parse_document_notes(
    input: &str,
    eq: LatexToOMML<'_>,
) -> gostd::Result<(Vec<Section>, Vec<Note>)> {
    let mut evs = lower_html(input, true, eq)?;
    let mut notes = Vec::new();
    let mut sections = Vec::new();
    let mut cur = Section::default();
    let mut body: Vec<Ev> = Vec::new();
    let mut saw_marker = false;
    let mut rest = evs.as_mut_slice();
    loop {
        rest = trim_events(rest, &white, false);
        let Some(e) = rest.first() else {
            break;
        };
        let opens = |name: &str| e.kind == EvKind::Open && e.name == name;
        if opens("section") {
            let title = has_tag_attr(&e.attrs, "first-page");
            rest = &mut rest[1..];
            if !body.is_empty() || !cur.slots.is_empty() || saw_marker || cur.title_page {
                sections.push(close_section(
                    std::mem::take(&mut cur),
                    &std::mem::take(&mut body),
                ));
            }
            cur.title_page = title;
            saw_marker = true;
            continue;
        }
        if opens("header") || opens("footer") {
            let Some(end) = rest
                .iter()
                .position(|x| x.kind == EvKind::Close && x.name == e.name)
            else {
                gostd::bail!("unclosed <{}>", e.name);
            };
            let scope = if e.name == "footer" { "ftr" } else { "hdr" };
            let kind = if has_tag_attr(&e.attrs, "first") {
                "first"
            } else if has_tag_attr(&e.attrs, "even") {
                "even"
            } else {
                "default"
            };
            let (slot, after) = rest.split_at_mut(end);
            let inner = trim_events(
                trim_events(&mut slot[1..], &is_newline, false),
                &is_newline,
                true,
            );
            let (items, err) = split_result(parse_events(inner));
            cur.slots.push(Chrome {
                scope: scope.to_string(),
                kind: kind.to_string(),
                items,
                err,
            });
            rest = &mut after[1..];
            continue;
        }
        if opens("notes") {
            let Some((open, after)) = rest.split_first_mut() else {
                break;
            };
            let (taken, after) = take_notes(open, after);
            notes.extend(taken);
            rest = after;
            continue;
        }
        let next = rest
            .iter()
            .position(|x| x.kind == EvKind::Open && (x.name == "section" || x.name == "notes"));
        let next = next.unwrap_or(rest.len());
        let (chunk, after) = rest.split_at_mut(next);
        let chunk = trim_events(trim_events(chunk, &white, false), &white, true);
        if !chunk.is_empty() {
            if !body.is_empty() {
                body.push(text_ev("\n"));
            }
            body.extend(chunk.iter_mut().map(std::mem::take));
        }
        rest = after;
    }
    sections.push(close_section(cur, &body));
    if let [only] = sections.as_mut_slice()
        && only.body_blank
        && !only.slots.is_empty()
    {
        let para = ParaAttrs {
            tag: "p".to_string(),
            ..ParaAttrs::default()
        };
        only.body = vec![
            Item {
                kind: ItemKind::ItemParaOpen,
                para: Some(Rc::new(para)),
                ..Item::default()
            },
            Item {
                kind: ItemKind::ItemParaClose,
                ..Item::default()
            },
        ];
        only.body_err = None;
        only.body_blank = false;
    }
    Ok((sections, notes))
}

/// close_section completes section cur with its body's events.
fn close_section(mut cur: Section, body: &[Ev]) -> Section {
    (cur.body, cur.body_err) = split_result(parse_events_in(body, true));
    cur.body_blank = blank(body);
    cur
}

/// split_result is the items and the error a piece carries.
fn split_result(r: gostd::Result<Vec<Item>>) -> (Vec<Item>, Option<gostd::Error>) {
    match r {
        Ok(items) => (items, None),
        Err(err) => (Vec::new(), Some(err)),
    }
}

/// takeNotes takes the notes of a lowered <aside data-notes> (open, then
/// rest up to its close) and returns them and the events after it. The
/// lowering emits the aside whole, with no aside inside it.
pub(crate) fn take_notes<'a>(open: &Ev, mut rest: &'a mut [Ev]) -> (Vec<Note>, &'a mut [Ev]) {
    let endnote = open
        .attrs
        .iter()
        .any(|a| a.name == "kind" && a.value.v == "endnote");
    let mut notes = Vec::new();
    while let Some((e, after)) = std::mem::take(&mut rest).split_first_mut() {
        rest = after;
        if e.kind == EvKind::Close && e.name == "notes" {
            break;
        }
        if e.kind != EvKind::Open || e.name != "note" {
            continue;
        }
        let id = e
            .attrs
            .iter()
            .rfind(|a| a.name == "id")
            .map(|a| a.value.v.clone())
            .unwrap_or_default();
        let end = rest
            .iter()
            .position(|x| x.kind == EvKind::Close && x.name == "note")
            .unwrap_or(rest.len());
        let (body, after) = rest.split_at_mut(end);
        let (items, err) = split_result(parse_events(trim_events(
            trim_events(body, &white, false),
            &white,
            true,
        )));
        notes.push(Note {
            endnote,
            id,
            items,
            err,
        });
        rest = after.get_mut(1..).unwrap_or_default();
    }
    (notes, rest)
}

/// isNewline reports whether r is a newline.
pub(crate) fn is_newline(r: char) -> bool {
    r == '\n'
}

/// hasTagAttr reports whether attrs contains an attribute named name.
pub(crate) fn has_tag_attr(attrs: &[TagAttr], name: &str) -> bool {
    attrs.iter().any(|a| a.name == name)
}

/// trimEvents trims runes matching cut from the start (or, with end, the
/// end) of the text at that edge of the stream, as str::trim_start_matches
/// would on the serialised form. The text is trimmed in place.
pub(crate) fn trim_events<'a>(
    mut evs: &'a mut [Ev],
    cut: &dyn Fn(char) -> bool,
    end: bool,
) -> &'a mut [Ev] {
    loop {
        let Some(e) = (if end { evs.last_mut() } else { evs.first_mut() }) else {
            return evs;
        };
        if e.kind != EvKind::Text {
            return evs;
        }
        let kept = if end {
            e.text.trim_end_matches(cut)
        } else {
            e.text.trim_start_matches(cut)
        };
        if !kept.is_empty() {
            if kept.len() != e.text.len() {
                e.text = kept.to_string();
            }
            return evs;
        }
        let n = evs.len();
        evs = if end {
            &mut evs[..n - 1]
        } else {
            &mut evs[1..]
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(body: &str) -> Vec<Section> {
        parse_document(
            &format!("<!DOCTYPE html><html><body>{body}</body></html>"),
            None,
        )
        .expect(body)
    }

    #[test]
    fn sections_and_slots() {
        let secs = parse(
            "<header><p>h</p></header><p>x</p><section first-page/><footer even><p>f</p></footer><p>y</p>",
        );
        assert_eq!(secs.len(), 2);
        assert!(!secs[0].title_page && secs[1].title_page);
        assert!(
            secs[0].slots.len() == 1
                && secs[0].slots[0].scope == "hdr"
                && secs[0].slots[0].kind == "default"
        );
        assert!(
            secs[1].slots.len() == 1
                && secs[1].slots[0].scope == "ftr"
                && secs[1].slots[0].kind == "even"
        );
    }

    #[test]
    fn header_after_content_stays_in_the_body() {
        let secs = parse("<p>x</p><header><p>h</p></header>");
        let err = secs[0].body_err.as_ref().expect("refused");
        assert!(
            secs.len() == 1
                && err
                    .to_string()
                    .starts_with("<header> is a document-surface element")
        );
    }

    #[test]
    fn only_chrome_has_one_empty_paragraph() {
        let secs = parse("<header><p>h</p></header>");
        assert!(secs.len() == 1 && secs[0].body.len() == 2 && !secs[0].body_blank);
    }

    #[test]
    fn trims_text_at_the_edges() {
        let mut evs = [text_ev(" "), text_ev("\n a "), close_ev("p"), text_ev("\t")];
        let evs = trim_events(trim_events(&mut evs, &white, false), &white, true);
        assert!(evs.len() == 2 && evs[0].text == "a " && evs[1].name == "p");
    }
}
