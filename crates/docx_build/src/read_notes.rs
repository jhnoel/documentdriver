use crate::*;
use docx_html::{AtomKind, ItemKind};
use gostd::fmt::q;
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

/// NoteError refuses read's notes markup as a whole, at At: the path
/// after the html field, "<aside>" for a note, "<sup>" for a reference.
/// It is a refusal of the content (errors.Is ErrContent).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NoteError {
    pub at: String,
    pub msg: String,
}

impl gostd::ErrorValue for NoteError {
    fn message(&self) -> String {
        self.msg.clone()
    }
    fn is_target(&self, target: &gostd::Error) -> bool {
        target.same(&err_content())
    }
}

/// aside refuses a note, at the aside.
fn aside(msg: String) -> gostd::Error {
    gostd::Error::of(NoteError {
        at: "<aside>".into(),
        msg,
    })
}

/// sup refuses a reference, at the reference.
fn sup(msg: String) -> gostd::Error {
    gostd::Error::of(NoteError {
        at: "<sup>".into(),
        msg,
    })
}

/// InNoteError is a refusal of the content of one note of read's notes
/// markup, Err, which keeps its own path (an element, an attribute); its
/// message names the note.
#[derive(Clone, Debug)]
pub struct InNoteError {
    pub kind: NoteKind,
    pub id: String,
    pub err: gostd::Error,
}

impl gostd::ErrorValue for InNoteError {
    fn message(&self) -> String {
        format!("{}{}", self.prefix(), self.err)
    }
    fn unwrap_errors(&self) -> Vec<gostd::Error> {
        vec![self.err.clone()]
    }
}

impl InNoteError {
    /// Prefix is what the message of a refusal in the note starts with.
    pub fn prefix(&self) -> String {
        format!("{} {} in <aside data-notes>: ", self.kind.name(), self.id)
    }
}

/// noteKey names a note of read's markup: its kind and data-note-id.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct NoteKey {
    pub(crate) kind: NoteKind,
    pub(crate) id: String,
}

impl NoteKey {
    /// refuse is err, a refusal of the note's content, naming the note.
    fn refuse(&self, err: gostd::Error) -> gostd::Error {
        gostd::Error::of(InNoteError {
            kind: self.kind,
            id: self.id.clone(),
            err,
        })
    }
}

/// ParaCheckFn checks the properties of a note's paragraph.
pub type ParaCheckFn = Rc<dyn Fn(&docx_html::ParaAttrs) -> std::result::Result<(), gostd::Error>>;

/// FreshFn makes a note paragraph's atoms new content.
pub type FreshFn =
    Rc<dyn Fn(&[docx_html::Atom]) -> std::result::Result<Vec<docx_html::Atom>, gostd::Error>>;

/// ReadNotesOptions are what the caller of NewReadNotes checks.
#[derive(Clone, Default)]
pub struct ReadNotesOptions {
    /// Para checks the properties of a note's paragraph (in its tables'
    /// cells too), the style above all: nil accepts any.
    pub para: Option<ParaCheckFn>,
    /// Fresh makes a note paragraph's atoms new content (dropping read's
    /// addresses, refusing what cannot be new); nil leaves them as they
    /// are, for AddBlocks to check.
    pub fresh: Option<FreshFn>,
    /// NoTables, when set, refuses writing a note that holds a table,
    /// with this message (at the aside).
    pub no_tables: String,
}

/// ReadNotes are the notes of read's <aside data-notes>, by kind and id,
/// each written once where its reference stands (Write).
#[derive(Clone, Default)]
pub struct ReadNotes {
    pub(crate) by_id: HashMap<NoteKey, ReadNote>,
    pub(crate) order: Vec<NoteKey>,
    pub(crate) no_tables: String,
}

/// readNote is one note to write: its blocks (the first paragraph's
/// content after the note mark), and whether a reference has written it.
#[derive(Clone, Default)]
pub(crate) struct ReadNote {
    pub(crate) blocks: Vec<NoteBlock>,
    pub(crate) used: Cell<bool>,
}

/// NewReadNotes checks and lowers the notes of read's <aside
/// data-notes>: footnotes and endnotes of one or more paragraphs, the
/// first opening with its note mark. A note's dialect error, a second
/// note of a kind with an id, a note with no paragraph or opening with a
/// table, a note whose first paragraph does not open with its mark
/// (NoteError) and content that cannot be built (InNoteError) are
/// refused.
pub fn new_read_notes(
    notes: &[docx_html::Note],
    opt: &ReadNotesOptions,
) -> std::result::Result<Rc<ReadNotes>, gostd::Error> {
    let mut r = ReadNotes {
        no_tables: opt.no_tables.clone(),
        ..Default::default()
    };
    for n in notes {
        let k = NoteKey {
            kind: kind_of(n.endnote),
            id: n.id.clone(),
        };
        let name = k.kind.name();
        if let Some(err) = &n.err {
            return Err(aside(format!(
                "{name} {} in <aside data-notes>: {err}",
                n.id
            )));
        }
        if r.by_id.contains_key(&k) {
            return Err(aside(format!(
                "two notes in <aside data-notes> have data-note-id {} ({name}s)",
                q(&n.id)
            )));
        }
        mark_in_revision(&k, &n.items)?;
        let blocks = blocks(&n.items).map_err(|err| k.refuse(err))?;
        let blocks = note_blocks(&k, blocks, opt)?;
        r.by_id.insert(
            k.clone(),
            ReadNote {
                blocks,
                used: Cell::new(false),
            },
        );
        r.order.push(k);
    }
    Ok(Rc::new(r))
}

/// noteBlocks returns the blocks of note k: the first is a paragraph that
/// opens with its note mark, which is dropped (the note writer writes
/// it); the paragraphs after it, in the note or in its tables' cells,
/// hold no mark.
pub(crate) fn note_blocks(
    k: &NoteKey,
    blocks: Vec<Block>,
    opt: &ReadNotesOptions,
) -> std::result::Result<Vec<NoteBlock>, gostd::Error> {
    let note = format!("{} {} in <aside data-notes>", k.kind.name(), k.id);
    if blocks.is_empty() {
        return Err(aside(
            note + " has no paragraph; a note is written as one or more paragraphs and tables",
        ));
    }
    let mut out = Vec::with_capacity(blocks.len());
    for (i, b) in blocks.into_iter().enumerate() {
        if let Some(t) = b.table {
            if i == 0 {
                let why = " has a table before its first paragraph; a note opens with a paragraph holding its note mark, so a mark in a table cell is not written";
                return Err(aside(note + why));
            }
            note_table(k, &t, opt)?;
            out.push(NoteBlock {
                table: Some(t),
                ..Default::default()
            });
            continue;
        }
        let Para { attrs, atoms } = b.para.unwrap_or_default();
        note_para(k, &attrs, opt)?;
        let mut atoms = &atoms[..];
        if i == 0 {
            atoms = match atoms {
                [mark, rest @ ..] if is_note_mark(mark) => rest,
                _ => {
                    let why = ": its first paragraph must open with its note mark (<opaque data-kind=\"note-mark\">), as read shows it";
                    return Err(aside(note + why));
                }
            };
        }
        second_mark(k, atoms)?;
        out.push(NoteBlock {
            attrs,
            body: fresh(k, atoms, opt)?,
            table: None,
        });
    }
    Ok(out)
}

/// notePara checks the properties of a paragraph of note k (opt.Para).
pub(crate) fn note_para(
    k: &NoteKey,
    a: &docx_html::ParaAttrs,
    opt: &ReadNotesOptions,
) -> std::result::Result<(), gostd::Error> {
    match &opt.para {
        Some(para) => para(a).map_err(|err| k.refuse(err)),
        None => Ok(()),
    }
}

/// fresh is a paragraph's atoms of note k as new content (opt.Fresh).
pub(crate) fn fresh(
    k: &NoteKey,
    atoms: &[docx_html::Atom],
    opt: &ReadNotesOptions,
) -> std::result::Result<Vec<docx_html::Atom>, gostd::Error> {
    match &opt.fresh {
        Some(fresh) => fresh(atoms).map_err(|err| k.refuse(err)),
        None => Ok(atoms.to_vec()),
    }
}

/// noteTable checks the cells of a table in note k, nested tables
/// included, as the note's own paragraphs are checked.
pub(crate) fn note_table(
    k: &NoteKey,
    t: &Table,
    opt: &ReadNotesOptions,
) -> std::result::Result<(), gostd::Error> {
    for b in t.rows.iter().flat_map(|r| &r.cells).flat_map(|c| &c.blocks) {
        if let Some(t) = &b.table {
            note_table(k, t, opt)?;
        } else if let Some(p) = &b.para {
            note_para(k, &p.attrs, opt)?;
            second_mark(k, &p.atoms)?;
            fresh(k, &p.atoms, opt)?;
        }
    }
    Ok(())
}

/// markInRevision refuses a note mark of note k inside <del> or <ins>,
/// naming the mark: a new note's mark carries no revision markup, and the
/// note writer, which writes the mark itself, would drop the revision.
pub(crate) fn mark_in_revision(
    k: &NoteKey,
    items: &[docx_html::Item],
) -> std::result::Result<(), gostd::Error> {
    for it in items {
        let a = &it.atom;
        if it.kind != ItemKind::ItemAtom
            || a.kind != AtomKind::AtomOpaque
            || object_of(a).placeholder_kind != "note-mark"
        {
            continue;
        }
        let wrap = match (a.del.ok, a.ins.ok) {
            (true, _) => "del",
            (_, true) => "ins",
            _ => continue,
        };
        let msg = format!(
            "its note mark (<opaque data-kind=\"note-mark\">) is inside <{wrap}>: a new note's mark carries no revision markup"
        );
        return Err(k.refuse(content_err(msg)));
    }
    Ok(())
}

/// secondMark refuses a new note's mark (<opaque data-kind="note-mark">
/// without data-ref, ruling B33) among atoms of note k other than the one
/// opening its first paragraph: a note has one mark. A mark with read's
/// data-ref there is a placeholder, refused as such by the note writer.
pub(crate) fn second_mark(
    k: &NoteKey,
    atoms: &[docx_html::Atom],
) -> std::result::Result<(), gostd::Error> {
    for a in atoms.iter().filter(|a| a.kind == AtomKind::AtomOpaque) {
        let obj = object_of(a);
        if obj.placeholder_kind == "note-mark" && obj.ref_.is_empty() {
            let msg = "a note has one note mark (<opaque data-kind=\"note-mark\">), opening its first paragraph";
            return Err(k.refuse(content_err(msg)));
        }
    }
    Ok(())
}

/// isNoteMark reports whether a is read's placeholder for a note's mark,
/// outside a link or field (a new note's mark is neither).
pub(crate) fn is_note_mark(a: &docx_html::Atom) -> bool {
    a.kind == AtomKind::AtomOpaque
        && object_of(a).placeholder_kind == "note-mark"
        && !a.link.ok
        && !a.field.ok
}

impl ReadNotes {
    /// Writer returns the Options.ReadNote that writes, through w, the note
    /// of the kind a reference names and returns its reference. A reference
    /// naming no note, and a second reference to one note, are refused at
    /// the reference (NoteError); a refusal of the note's content is an
    /// InNoteError.
    pub fn writer(self: &Rc<Self>, w: &Rc<Notes>) -> ReadNoteFn {
        let (r, w) = (self.clone(), w.clone());
        Rc::new(move |kind, id| {
            let name = kind.name();
            let k = NoteKey {
                kind,
                id: id.into(),
            };
            let Some(n) = r.by_id.get(&k) else {
                return Err(sup(format!(
                    "<sup data-note-id={}> names no note in <aside data-notes=\"{name}\">: put the note's content there, or write the note inline as <{name}>",
                    q(id)
                )));
            };
            if n.used.replace(true) {
                return Err(sup(format!(
                    "a second reference to {name} {id}: each note in <aside data-notes> is referenced once"
                )));
            }
            if !r.no_tables.is_empty() && n.blocks.iter().any(|b| b.table.is_some()) {
                return Err(aside(format!(
                    "{name} {id} in <aside data-notes> has a table: {}",
                    r.no_tables
                )));
            }
            w.add_blocks(kind, &n.blocks).map_err(|err| k.refuse(err))
        })
    }

    /// Unreferenced refuses the first note no reference wrote (at the
    /// aside); nil when every note was written.
    pub fn unreferenced(&self) -> std::result::Result<(), gostd::Error> {
        for k in &self.order {
            if self.by_id.get(k).is_some_and(|n| !n.used.get()) {
                let (name, id) = (k.kind.name(), &k.id);
                return Err(aside(format!(
                    "{name} {id} in <aside data-notes> has no reference: no <sup data-note={} data-note-id={}> names it",
                    q(name),
                    q(id)
                )));
            }
        }
        Ok(())
    }
}
