use crate::*;
use gostd::{Result, strings};
use std::collections::{BTreeMap, BTreeSet};
use xlsx_sheet::ThreadedComment;

/// CommentsResult is `xlsx read <file> --kind comments`: every comment
/// of the workbook's worksheets (or of --sheet's), in tab order and, per
/// sheet, in the comments part's order, then the threaded comments no
/// legacy comment stands for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct CommentsResult {
    #[tag(json = "base")]
    pub base: String,
    #[tag(json = "comments")]
    pub comments: Vec<CommentEntry>,
    #[tag(json = "notes")]
    pub notes: Vec<xlsx_model::Note>,
}

/// CommentEntry is one comment, in the form comment.add takes back: at,
/// text, author.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct CommentEntry {
    /// At is the cell, sheet-qualified ("Budget!B2").
    #[tag(json = "at")]
    pub at: String,
    /// Author is the comment's author as the authors list stores it (a
    /// threaded comment's: its person's displayName); left out when the
    /// comment's authorId (personId) names none, with a note.
    #[tag(json = "author,omitempty")]
    pub author: String,
    /// Text is the comment's plain text: its runs joined, formatting
    /// left out (a threaded comment's: its first comment's text).
    #[tag(json = "text")]
    pub text: String,
    /// Threaded is true for a threaded comment (Excel 365's comments,
    /// which the tool does not write); Replies are its replies, in order.
    #[tag(json = "threaded,omitempty")]
    pub threaded: bool,
    #[tag(json = "replies,omitempty")]
    pub replies: Vec<ReplyEntry>,
}

/// ReplyEntry is one reply of a threaded comment.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct ReplyEntry {
    #[tag(json = "author,omitempty")]
    pub author: String,
    #[tag(json = "text")]
    pub text: String,
}

/// Comments is `xlsx read <file> --kind comments [--sheet sheet:Name]`.
///
///   - Every worksheet (or the one sheetName names, ignoring case; an
///     unknown one is not_found at --sheet) in tab order: its comments
///     relationship's part (sheet.ReadComments), each comment whose ref
///     is one cell (others are left out with a NoteComment note), its
///     author from authorId (left out with a note when out of range).
///   - Threaded comments (the sheet's relationships whose type ends in
///     /threadedComment, sheet.ReadThreaded; authors from the workbook's
///     persons part): a legacy comment on a cell with a threaded
///     comment is shown as the thread (threaded, the first comment's text
///     and author, replies); a thread with no legacy comment is listed
///     after the sheet's comments.
///   - A part that is missing or cannot be read is left out with a
///     NotePart note at it (contract section 10).
///
/// Errors: openBook's invalid_document cases and a safety-limit trip.
pub fn comments(
    input: &(impl opc::Input + ?Sized),
    sheet_name: &str,
    opt: &Options,
) -> Result<CommentsResult> {
    let b = open_book(&input.shared(), opt)?;
    let res = b.comments(sheet_name);
    b.close();
    res
}

/// smallPart is a small part's name and text (None when it is not UTF-8,
/// which no reader takes).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct SmallPart {
    pub(crate) name: String,
    pub(crate) text: Option<String>,
}

impl Book {
    /// comments is Comments of the open book.
    pub(crate) fn comments(&self, sheet_name: &str) -> Result<CommentsResult> {
        if !sheet_name.is_empty() && self.sheet(sheet_name).is_none() {
            return Err(not_found("--sheet", &format!("sheet {sheet_name}")));
        }
        let mut res = CommentsResult {
            base: self.base.clone(),
            ..CommentsResult::default()
        };
        let mut persons = None;
        for sh in &self.sheets {
            if !sheet_name.is_empty() && !strings::equal_fold(&sh.name, sheet_name)
                || sh.kind != SheetKind::Worksheet
            {
                continue;
            }
            res.comments
                .append(&mut self.sheet_comments(sh, &mut persons, true));
        }
        res.notes = self.notes.list();
        self.err().map_err(over_limit)?;
        Ok(res)
    }

    /// sheet_comments are the comments of worksheet sh, as comments lists
    /// them. persons are the workbook's, read once for the first sheet with
    /// threads; authors is whether a comment whose author is left out gets a
    /// note, which one that is only counted does not.
    pub(crate) fn sheet_comments(
        &self,
        sh: &SheetInfo,
        persons: &mut Option<BTreeMap<String, String>>,
        authors: bool,
    ) -> Vec<CommentEntry> {
        let note = |kind: &str, at: &str, reason: &str| self.notes.add(kind, at, reason);
        let mut out = Vec::new();
        let rels = match self.pkg.rels(&sh.part) {
            Ok(rels) => rels,
            Err(err) => {
                self.record_limit(&err);
                note(
                    xlsx_model::NOTE_PART,
                    &sh.part,
                    "the sheet's relationships cannot be read; its comments are left out",
                );
                return out;
            }
        };
        let threads = self.threads(&rels);
        if threads.is_some() && persons.is_none() {
            *persons = Some(self.persons());
        }
        let threads = threads.unwrap_or_default();
        let no_one = BTreeMap::new();
        let persons = persons.as_ref().unwrap_or(&no_one);
        let mut legacy = BTreeSet::new();
        for r in rels.all() {
            if r.external() || !ooxml_ctypes::is(&r.type_, ooxml_ctypes::REL_COMMENTS) {
                continue;
            }
            let Some(part) = self.small_text(&rels, &r) else {
                continue;
            };
            let Some(list) = part
                .text
                .and_then(|text| xlsx_sheet::read_comments(&text).ok())
            else {
                note(
                    xlsx_model::NOTE_PART,
                    &part.name,
                    "the comments part cannot be read; its comments are left out",
                );
                continue;
            };
            for c in list.comments {
                if !c.cell_ok {
                    note(
                        xlsx_model::NOTE_COMMENT,
                        &xlsx_model::sheet_id(&sh.name),
                        "a comment whose ref is not one cell is left out",
                    );
                    continue;
                }
                let at = xlsx_model::cell(&sh.name, c.row, c.col);
                let cell = [c.row, c.col];
                legacy.insert(cell);
                if let Some(t) = threads.by.get(&cell) {
                    out.push(self.thread_entry(&at, t, persons));
                    continue;
                }
                let author = usize::try_from(c.author_id)
                    .ok()
                    .filter(|_| c.author_ok)
                    .and_then(|i| list.authors.get(i));
                if author.is_none() && authors {
                    note(
                        xlsx_model::NOTE_COMMENT,
                        &at,
                        "the comment's authorId names no author; author is left out",
                    );
                }
                let author = author.cloned().unwrap_or_default();
                out.push(CommentEntry {
                    at,
                    author,
                    text: c.text,
                    ..CommentEntry::default()
                });
            }
        }
        for t in threads.order.iter().filter(|t| !legacy.contains(*t)) {
            let at = xlsx_model::cell(&sh.name, t[0], t[1]);
            out.push(self.thread_entry(&at, &threads.by[t], persons));
        }
        out
    }

    /// smallText returns the text of relationship r's target part; false,
    /// with a NotePart note, when it is missing or cannot be read.
    pub(crate) fn small_text(&self, rels: &opc::Rels, r: &opc::Relationship) -> Option<SmallPart> {
        let name = rels.target_part(r).ok()?;
        if !self.pkg.has(&name) {
            self.notes
                .add(xlsx_model::NOTE_PART, &name, "the part is missing");
            return None;
        }
        let pt = self.pkg.part(&name).ok()?;
        match pt.text() {
            Ok(data) => Some(SmallPart {
                name,
                text: String::from_utf8(data).ok(),
            }),
            Err(err) => {
                self.record_limit(&err);
                self.notes
                    .add(xlsx_model::NOTE_PART, &name, "the part cannot be read");
                None
            }
        }
    }
}

/// threadMap is a sheet's threads by cell (each the thread's comments,
/// the first comment then its replies, in document order), with the
/// cells in the order their first comments come.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ThreadMap {
    pub(crate) by: BTreeMap<[i64; 2], Vec<ThreadedComment>>,
    pub(crate) order: Vec<[i64; 2]>,
}

impl Book {
    /// threads reads the sheet's threaded comments parts; the bool is
    /// whether it has one that reads.
    pub(crate) fn threads(&self, rels: &opc::Rels) -> Option<ThreadMap> {
        let mut tm = None;
        for r in rels.all() {
            if r.external() || !r.type_.ends_with("/threadedComment") {
                continue;
            }
            let Some(part) = self.small_text(rels, &r) else {
                continue;
            };
            let Some(list) = part
                .text
                .and_then(|text| xlsx_sheet::read_threaded(&text).ok())
            else {
                self.notes.add(xlsx_model::NOTE_PART, &part.name, "the threaded comments part cannot be read; its comments are shown as their legacy notes");
                continue;
            };
            let tm = tm.get_or_insert_with(ThreadMap::default);
            for c in list.into_iter().filter(|c| c.cell_ok) {
                let cell = [c.row, c.col];
                let thread = tm.by.entry(cell).or_default();
                if thread.is_empty() {
                    tm.order.push(cell);
                }
                thread.push(c);
            }
        }
        tm
    }

    /// threadEntry is the entry of the thread list on cell at: the first
    /// comment without a parentId (else the first), its text and author,
    /// and the others as replies.
    pub(crate) fn thread_entry(
        &self,
        at: &str,
        list: &[ThreadedComment],
        persons: &BTreeMap<String, String>,
    ) -> CommentEntry {
        let root = list
            .iter()
            .position(|c| c.parent_id.is_empty())
            .unwrap_or(0);
        let author = |c: &ThreadedComment| persons.get(&c.person_id).cloned().unwrap_or_default();
        let mut e = CommentEntry {
            at: at.into(),
            threaded: true,
            ..CommentEntry::default()
        };
        for (k, c) in list.iter().enumerate() {
            if k == root {
                (e.author, e.text) = (author(c), c.text.clone());
            } else {
                e.replies.push(ReplyEntry {
                    author: author(c),
                    text: c.text.clone(),
                });
            }
        }
        e
    }

    /// persons reads the workbook's persons part (its relationship whose
    /// type is ctypes.RelPerson): person ids to display names; nil, with a
    /// note, when it is missing or cannot be read.
    pub(crate) fn persons(&self) -> BTreeMap<String, String> {
        for r in self.rels.all() {
            if r.external() || !ooxml_ctypes::is(&r.type_, ooxml_ctypes::REL_PERSON) {
                continue;
            }
            let Some(part) = self.small_text(&self.rels, &r) else {
                break;
            };
            match part
                .text
                .and_then(|text| xlsx_sheet::read_persons(&text).ok())
            {
                Some(m) => return m,
                None => {
                    self.notes.add(
                        xlsx_model::NOTE_PART,
                        &part.name,
                        "the persons part cannot be read; threaded comments' authors are left out",
                    );
                    break;
                }
            }
        }
        BTreeMap::new()
    }
}
