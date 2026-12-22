//! Notes in plan HTML (paragraph.insert and paragraph.replace; ruling
//! B11): a plan takes read's form of a note, as create does. The
//! reference is <sup data-note="footnote" data-note-id="N"> in the
//! paragraph, with no data-ref (a <sup data-note> with read's data-ref is
//! a placeholder for an existing note), and the note's paragraphs are in
//! a trailing <aside data-notes="footnote"> of the same html value, one
//! <div data-note-body data-note-id="N"> per note, after the paragraph's
//! content. split_notes takes the asides off a value,
//! parse_fragment_note_refs parses its content and parse_notes its asides.

use crate::*;

/// aside_options are the parse options of a value that may hold asides.
fn aside_options() -> htmlx::Options {
    htmlx::Options {
        document: false,
        self_closing: EMPTY_MARKERS.clone(),
        strict: true,
        aside: true,
        ..Default::default()
    }
}

/// asideTag finds an <aside> start tag's opening, in any case: the first
/// match of (?i)<aside[\s/>], whose s folding also takes U+017F.
pub(crate) fn aside_tag(input: &str) -> Option<usize> {
    input.match_indices('<').map(|(at, _)| at).find(|at| {
        let mut rest = input[at + 1..].chars();
        "aside".chars().all(|want| {
            rest.next()
                .is_some_and(|r| r.to_ascii_lowercase() == want || want == 's' && r == '\u{17f}')
        }) && matches!(
            rest.next(),
            Some('\t' | '\n' | '\x0c' | '\r' | ' ' | '/' | '>')
        )
    })
}

/// SplitNotes splits a paragraph's html value into its content and the
/// <aside data-notes> elements that follow it, as read writes notes after
/// the content they belong to; asides is "" when there are none. An aside
/// followed by other content is refused. A value that is not HTML a
/// fragment parse accepts is returned whole as content, for the content's
/// parse to refuse.
pub fn split_notes(input: &str) -> gostd::Result<(String, String)> {
    let whole = || Ok((input.to_string(), String::new()));
    if document(input) {
        return whole();
    }
    let Ok(root) = htmlx::parse_html(input, &aside_options()) else {
        return whole();
    };
    let mut seen = false;
    for k in kids(&root) {
        let tag = tag_of(&k);
        if tag == "aside" {
            seen = true;
        } else if seen && (!tag.is_empty() || !is_blank_text(&k)) {
            gostd::bail!(
                "<aside data-notes> comes after the paragraph's content, as read shows it: nothing but notes may follow it"
            );
        }
    }
    if !seen {
        return whole();
    }
    // The first aside start tag is the first top-level aside: one inside
    // content would not be top-level, and markup in an attribute value
    // or a raw text element is refused by the parses of the two halves.
    match aside_tag(input) {
        Some(at) => Ok((input[..at].to_string(), input[at..].to_string())),
        None => whole(),
    }
}

/// ParseFragmentNoteRefs is ParseFragment for a paragraph whose html may
/// carry notes in read's form: a <sup data-note data-note-id> without
/// data-ref is a reference to a new note (an AtomNote with NoteID), whose
/// content the value's <aside data-notes> holds (ParseNotes).
pub fn parse_fragment_note_refs(input: &str, eq: LatexToOMML<'_>) -> gostd::Result<Vec<Item>> {
    let root = parse_html(input, false)?;
    let mut l = Lower {
        eq,
        plan_notes: true,
        ..Lower::default()
    };
    parse_events(&l.children(&root, false)?)
}

/// ParseNotes parses the <aside data-notes> elements SplitNotes took off
/// a paragraph's html into their notes, in order, each with its content
/// as blocks (or its dialect error). Anything but an aside is refused.
pub fn parse_notes(asides: &str, eq: LatexToOMML<'_>) -> gostd::Result<Vec<Note>> {
    let root = htmlx::parse_html(asides, &aside_options())
        .map_err(|err| html_error("invalid HTML: ", err))?;
    // A note is lowered as create lowers read's notes (document HTML).
    let mut l = Lower {
        eq,
        document: true,
        ..Lower::default()
    };
    let mut notes = Vec::new();
    for k in kids(&root) {
        let tag = tag_of(&k);
        if tag.is_empty() && is_blank_text(&k) {
            continue;
        }
        if tag != "aside" {
            gostd::bail!(
                "<aside data-notes> comes after the paragraph's content, as read shows it: nothing but notes may follow it"
            );
        }
        check_attrs(&k, true)?;
        let mut evs = l.notes(&k, false)?;
        if let Some((open, rest)) = evs.split_first_mut() {
            notes.extend(take_notes(open, rest).0);
        }
    }
    Ok(notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aside_tags() {
        for (input, want) in [
            ("a<aside>", Some(1)),
            ("é<asides><ASIDE\n", Some(10)),
            ("<a\u{17f}ide/", Some(0)),
            ("<aside", None),
            ("<", None),
        ] {
            assert_eq!(aside_tag(input), want, "{input}");
        }
    }

    #[test]
    fn split_and_parse_notes() {
        let aside = r#"<aside data-notes="footnote"><div data-note-body="footnote" data-note-id="1"><p>x</p></div></aside>"#;
        let input = format!(r#"<p>a<sup data-note="footnote" data-note-id="1">1</sup></p>{aside}"#);
        let (content, asides) = split_notes(&input).expect("splits");
        assert_eq!(asides, aside);
        let items = parse_fragment_note_refs(&content, None).expect("parses");
        assert!(items.iter().any(|it| {
            it.atom
                .atom_object
                .as_ref()
                .is_some_and(|o| o.note_id == some("1".to_string()))
        }));
        let notes = parse_notes(&asides, None).expect("parses");
        assert_eq!(notes.len(), 1);
        assert!(
            notes[0].id == "1"
                && !notes[0].endnote
                && notes[0].err.is_none()
                && notes[0].items.len() == 3
        );
        assert!(split_notes(&format!("{aside}<p>b</p>")).is_err());
    }
}
