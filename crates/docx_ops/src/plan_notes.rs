use crate::*;
use docx_html::{Atom, AtomObject, Item};
use gostd::ErrorValue;
use gostd::strconv::quote;
use ooxml_tree::Node;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// errNoteTables refuses a table in a note a plan writes: track mode
/// cannot record one, and direct mode leaves what track mode then
/// accept leaves (R9).
pub(crate) const ERR_NOTE_TABLES: &str =
    "a note a plan writes holds paragraphs only (create writes notes with tables)";

/// parseNotesForm is parseParagraph for an html value that may carry
/// notes in read's form: its content, with references to new notes
/// (html.ParseFragmentNoteRefs), and its trailing asides' notes.
pub(crate) fn parse_notes_form(
    s: &str,
    inline: &mut InlineFn<'_>,
) -> std::result::Result<ParagraphHTML, gostd::Error> {
    let (content, asides) = docx_html::split_notes(s)?;
    let mut c = parse_paragraph(&content, inline, &|s, _| {
        docx_html::parse_fragment_note_refs(s, Some(&docx_math::la_te_x_to_omml))
    })?;
    if !asides.is_empty() {
        c.notes = docx_html::parse_notes(&asides, Some(&docx_math::la_te_x_to_omml))?;
    }
    Ok(c)
}

/// keptNote is the note of a reference the html keeps (a placeholder).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct KeptNote {
    pub(crate) kind: docx_build::NoteKind,
    pub(crate) id: String,
    /// ref is the reference's address, data-ref.
    pub(crate) ref_: String,
}

/// keptNoteOf returns the note of placeholder ph, sent back as ref, when
/// it is a note reference.
pub(crate) fn kept_note_of(ph: &docx_model::Placeholder, ref_: &str) -> Option<KeptNote> {
    let key = ph.key?;
    if ph.kind != "footnote" && ph.kind != "endnote" {
        return None;
    }
    Some(KeptNote {
        kind: docx_build::kind_of(ph.kind == "endnote"),
        id: docx_model::attr_or(key, "id").into_owned(),
        ref_: ref_.into(),
    })
}

/// keptNoteReference refuses, at field, a note reference with read's
/// data-ref among the atoms of a new paragraph (ruling B35): it names a
/// note of the document, which a new paragraph would either reference a
/// second time or copy, and the agent asked for neither. A new note is
/// asked for in plan terms: the reference without data-ref and the
/// note's paragraphs in the value's aside.
pub(crate) fn kept_note_reference(
    atoms: &[docx_html::Atom],
    field: &str,
) -> std::result::Result<(), gostd::Error> {
    for o in atoms
        .iter()
        .filter(|a| a.kind == docx_html::AtomKind::AtomOpaque)
        .filter_map(|a| a.atom_object.as_ref())
    {
        if !o.ref_.is_empty()
            && (o.placeholder_kind == "footnote" || o.placeholder_kind == "endnote")
        {
            return Err(reject(
                "invalid_operation",
                field,
                format!(
                    "data-ref {}: a note reference with data-ref names a note of the document; for a new note leave out data-ref and give the note in an aside",
                    o.ref_
                ),
            ));
        }
    }
    Ok(())
}

impl Env {
    /// planNotes checks the notes of html value c (field) before anything is
    /// written: create's refusals of the notes themselves (build.NewReadNotes),
    /// a paragraph style the document does not declare, and, for each note of
    /// a reference the html keeps (kept), content other than what read shows
    /// for that note. It returns the notes the html's references write (nil
    /// for none).
    pub(crate) fn plan_notes(
        &self,
        c: &ParagraphHTML,
        field: &str,
        kept: &[KeptNote],
    ) -> std::result::Result<Option<Rc<docx_build::ReadNotes>>, gostd::Error> {
        if c.notes.is_empty() {
            return Ok(None);
        }
        let (styles, fault) = self.read_styles();
        let at = field.to_string();
        let para = move |a: &docx_html::ParaAttrs| {
            let id = docx_build::style_of(a);
            if id.is_empty() {
                return Ok(());
            }
            let attr = a.style_attr();
            let at = format!("{at}@{attr}");
            if !fault.is_empty() {
                return Err(style_unreadable(&at, &id, &fault));
            }
            if !paragraph_style_declared(styles.as_deref(), &id) {
                return Err(reject(
                    "not_found",
                    &at,
                    format!(
                        "{attr} {} is not a declared paragraph style of the document",
                        quote(&id)
                    ),
                ));
            }
            Ok(())
        };
        let aside = format!("{field}<aside>");
        // A kept note's content is only compared with read's, never built:
        // what a plan cannot write (revision marks, a table) may be in it.
        let key = |kind, id: &str| KeptNote {
            kind,
            id: id.into(),
            ref_: String::new(),
        };
        let keep: BTreeMap<KeptNote, &str> = kept
            .iter()
            .map(|k| (key(k.kind, &k.id), k.ref_.as_str()))
            .collect();
        let mut fresh = Vec::new();
        let mut shown = None;
        let mut seen = BTreeSet::new();
        for n in &c.notes {
            let k = key(docx_build::kind_of(n.endnote), &n.id);
            let Some(ref_) = keep.get(&k) else {
                fresh.push(n.clone());
                continue;
            };
            let kind = k.kind.name();
            if !seen.insert(k.clone()) {
                return Err(reject(
                    "invalid_operation",
                    &aside,
                    format!(
                        "two notes in <aside data-notes> have data-note-id {} ({kind}s)",
                        quote(&n.id)
                    ),
                ));
            }
            if shown.is_none() {
                let notes = self.shown_notes();
                shown = Some(notes.map_err(|err| {
                    reject(
                        "invalid_operation",
                        &aside,
                        format!("the document's notes cannot be compared with the html's: {err}"),
                    )
                })?);
            }
            // A note read does not show compares as an empty one.
            let none = docx_html::Note::default();
            if !same_note(shown.as_ref().and_then(|s| s.get(&k)).unwrap_or(&none), n) {
                return Err(reject(
                    "invalid_operation",
                    &aside,
                    format!(
                        "{kind} {} in <aside data-notes> is the note of {ref_}, a reference the html keeps, and its content differs from what read shows: edit a note's paragraphs with the text operations and paragraph.format at their ids, or leave the note out",
                        k.id
                    ),
                ));
            }
        }
        let opt = docx_build::ReadNotesOptions {
            para: Some(Rc::new(para)),
            no_tables: ERR_NOTE_TABLES.into(),
            ..Default::default()
        };
        docx_build::new_read_notes(&fresh, &opt)
            .map(Some)
            .map_err(|err| note_rejection(&err, field))
    }
}

/// sameNote reports whether note b, as the html sends it, is note a as
/// read shows it: the same content, or the same fault of its markup.
pub(crate) fn same_note(a: &docx_html::Note, b: &docx_html::Note) -> bool {
    let same_fault = match (&a.err, &b.err) {
        (None, None) => true,
        (Some(a), Some(b)) => a.to_string() == b.to_string(),
        _ => false,
    };
    same_fault && a.endnote == b.endnote && a.id == b.id && same_items(&a.items, &b.items)
}

/// same_items reports whether two lists of items are equal (Go's
/// reflect.DeepEqual).
fn same_items(a: &[Item], b: &[Item]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(a, b)| {
            a.kind == b.kind
                && a.para == b.para
                && a.struct_ == b.struct_
                && a.table == b.table
                && same_atom(&a.atom, &b.atom)
        })
}

/// same_atom reports whether two atoms are equal; a note's body holds
/// atoms in turn, as deep as the parser nested them.
fn same_atom(a: &Atom, b: &Atom) -> bool {
    a.kind == b.kind
        && a.fmt == b.fmt
        && a.fmt_pending == b.fmt_pending
        && a.br == b.br
        && a.ins == b.ins
        && a.del == b.del
        && a.link == b.link
        && a.field == b.field
        && a.text == b.text
        && a.seed == b.seed
        && match (&a.atom_object, &b.atom_object) {
            (Some(a), Some(b)) => same_object(a, b),
            (None, None) => true,
            _ => false,
        }
}

/// same_object reports whether two atoms' object fields are equal.
fn same_object(a: &AtomObject, b: &AtomObject) -> bool {
    a.start == b.start
        && a.id == b.id
        && a.endnote == b.endnote
        && a.note_id == b.note_id
        && a.inner == b.inner
        && a.omml == b.omml
        && a.ref_ == b.ref_
        && a.placeholder_kind == b.placeholder_kind
        && a.display == b.display
        && a.src == b.src
        && a.rid == b.rid
        && a.image == b.image
        && a.width == b.width
        && a.height == b.height
        && a.alt == b.alt
        && a.body.len() == b.body.len()
        && a.body.iter().zip(&b.body).all(|(a, b)| same_atom(a, b))
}

impl Env {
    /// shownNotes returns the content of each note of the document as read
    /// shows it now (the working package, earlier operations included), as
    /// ParseNotes lowers read's asides: what a kept note's content is
    /// compared with.
    pub(crate) fn shown_notes(
        &self,
    ) -> std::result::Result<BTreeMap<KeptNote, docx_html::Note>, gostd::Error> {
        let d = docx_model::new_document(&self.read_model(), [0; 32])?;
        let opt = docx_view::Options {
            equation: Some(Rc::new(|n: Node| docx_math::omml_to_la_te_x(n))),
            stories_once: true,
            ..Default::default()
        };
        let mut out = BTreeMap::new();
        let r = docx_view::render_agent(&d, docx_view::View::Markup, &opt)?;
        let Some(at) = r.html.find("\n<aside data-notes=") else {
            return Ok(out);
        };
        for n in docx_html::parse_notes(&r.html[at..], Some(&docx_math::la_te_x_to_omml))? {
            out.insert(
                KeptNote {
                    kind: docx_build::kind_of(n.endnote),
                    id: n.id.clone(),
                    ref_: String::new(),
                },
                n,
            );
        }
        Ok(out)
    }
}

/// noteRejection maps a refusal of an html value's notes, or of the
/// content written with them, to the operation's refusal at field: a
/// refusal of the notes as a whole at field<aside> or field<sup>, one of
/// a note's content at its own path with the note named, a reference that
/// cannot stand in the paragraph at field<sup>, anything else as
/// buildRejection maps it.
pub(crate) fn note_rejection(err: &gostd::Error, field: &str) -> gostd::Error {
    if let Some((at, msg)) = err.with_as(|e: &docx_build::NoteError| (e.at.clone(), e.msg.clone()))
    {
        return reject("invalid_operation", &format!("{field}{at}"), msg);
    }
    if let Some((prefix, err)) =
        err.with_as(|e: &docx_build::InNoteError| (e.prefix(), e.err.clone()))
    {
        return amend_rejection(note_content_rejection(&err, field), |r| {
            r.msg = format!("{prefix}{}", r.msg)
        });
    }
    if let Some(msg) = err
        .with_as(|e: &docx_build::ElementError| (e.element == "sup").then(|| e.msg.clone()))
        .flatten()
    {
        return reject("invalid_operation", &format!("{field}<sup>"), msg);
    }
    build_rejection(err, field)
}

/// noteContentRejection maps a refusal of a note's content to the
/// operation's: an element at field<element>, an attribute's value at
/// field@attribute, an operation's own refusal as it is, and the rest as
/// buildRejection maps it.
pub(crate) fn note_content_rejection(err: &gostd::Error, field: &str) -> gostd::Error {
    if is_rejection(err) {
        return err.clone();
    }
    if let Some((element, msg)) =
        err.with_as(|e: &docx_build::ElementError| (e.element.clone(), e.message()))
    {
        return reject("invalid_operation", &format!("{field}<{element}>"), msg);
    }
    if let Some((attr, msg)) =
        err.with_as(|e: &docx_build::AttributeError| (e.attr.clone(), e.message()))
    {
        return reject("invalid_operation", &format!("{field}@{attr}"), msg);
    }
    build_rejection(err, field)
}
