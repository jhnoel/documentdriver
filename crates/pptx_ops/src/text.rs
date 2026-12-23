use crate::*;
use gostd::{Error, Result};
use pptx_ops_edit::{Handle, Ref, slide_name};
use pptx_ops_text::Mark;
use std::collections::BTreeMap;
use std::rc::Rc;

/// TextSet is text.set: the object's text body is made to show HTML, in
/// the grammar the read view emits; a:bodyPr and a:lstStyle are kept, and
/// paragraphs and runs the HTML leaves unchanged keep their bytes, with
/// animations of paragraphs following them (followAnimations) (see
/// internal/pptx/ops/text). A shape without a text body gets one; connectors
/// and pictures cannot hold text. With Cell set the target is that cell
/// of the table frame at Target: its a:txBody is written the same way.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TextSet {
    pub slide: String,
    pub target: String,
    pub cell: CellAt,
    pub html: String,
    /// Delete lists the equations and fields HTML leaves out, by address
    /// (slide3/s17/equation:1, slide3/s17/field:1).
    pub delete: Vec<String>,
}

impl Op for TextSet {
    fn name(&self) -> String {
        TextSet::name(self)
    }
    fn apply(&mut self, t: &Rc<Tx>) -> Result<()> {
        TextSet::apply(self, t)
    }
}

impl TextSet {
    /// Name implements Op.
    pub fn name(&self) -> String {
        "text.set".into()
    }

    /// apply makes the target object's text body show the operation's HTML.
    pub(crate) fn apply(&mut self, t: &Rc<Tx>) -> Result<()> {
        let h = t.text_target(&self.slide, &self.target, self.cell)?;
        let (ref_, part) = (h.ref_(), h.ref_().part());
        let at = text_addr(&h, self.cell);
        let mut also = Vec::new();
        for (a, r) in t.ws.aliases() {
            if r == ref_ {
                also.push(at.replacen(&ref_.string(), &format!("${a}"), 1));
            }
        }
        // An object on a slide a slide alias names is also $name/s17.
        let slide = slide_name(&part);
        for s in t.slide_spellings(&part) {
            also.push(s + at.strip_prefix(&slide).unwrap_or(&at));
        }
        let spelled: Vec<&str> = also.iter().map(String::as_str).collect();
        let rels = Some(Rc::new(h.rels()) as Rc<dyn pptx_ops_text::Rels>);
        let write = || pptx_ops_text::set_at(&*h, &self.html, rels, &at, &self.delete, &spelled);
        let follow = || text_timing::follow_animations(&h, write);
        if let Err(err) = t.note_stale_picture(&h, &at, follow) {
            let field = if err.is(&pptx_ops_text::err_unsupported()) && !self.delete.is_empty() {
                "delete" // the deletion is what the picture fallback cannot follow
            } else {
                "html"
            };
            return Err(refuse_at(field, &at, placeholder_error(err)));
        }
        if t.is_made(&ref_) {
            return Ok(()); // the plan made the object: its equations and fields are not the input's
        }
        let n = t.deleted_held.borrow().len();
        also.insert(0, at.clone());
        t.follow_held(&at, &self.html, &also, &self.delete)?;
        if !self.cell.is_zero() {
            // Listed as the input addressed the cell, before the plan's row
            // and column edits moved it.
            let gone = t.deleted_held.borrow()[n..].to_vec();
            let gone = input_addresses(
                &gone,
                &at,
                &t.input_cell(&ref_, self.cell.row, self.cell.col),
            );
            t.deleted_held.borrow_mut().splice(n.., gone);
        }
        Ok(())
    }
}

impl Tx {
    /// noteStalePicture runs write, a write of h's text (at the address at),
    /// and records whether it leaves the picture fallback of the text, which
    /// no write changes, showing a text that is not the object's any more.
    pub(crate) fn note_stale_picture(
        &self,
        h: &Handle,
        at: &str,
        write: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        if !pptx_ops_text::picture_fallback(h) {
            return write();
        }
        let shown = || h.text_body(0).map(|b| b.bytes().to_vec());
        let before = shown();
        write()?;
        let after = shown();
        if before == after {
            return Ok(());
        }
        self.stale_pictures.borrow_mut().retain(|s| s != at);
        let input = h.original_text_body(0)?.map(|b| b.bytes().to_vec());
        if input.is_none() || input != after {
            self.stale_pictures.borrow_mut().push(at.to_string());
        }
        Ok(())
    }

    /// copyStalePictures records that each object of copies, addressed by its
    /// source (slide3/s17), holds the picture its source does now, stale if
    /// the source's is. A copy of a whole slide passes the slides (slide3).
    pub(crate) fn copy_stale_pictures(&self, copies: &BTreeMap<String, String>) {
        let mut stale = self.stale_pictures.borrow_mut();
        for at in stale.clone() {
            let ends = at.match_indices('/').map(|(i, _)| i).chain([at.len()]);
            for end in ends.take(2) {
                if let Some(to) = copies.get(&at[..end]) {
                    stale.push(format!("{to}{}", &at[end..]));
                }
            }
        }
    }

    /// StalePictures returns the addresses of the objects a text the plan
    /// wrote is in (slide3/s17) whose picture fallback still shows the text
    /// as it was, each once, in the order first written.
    pub fn stale_pictures(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for at in self.stale_pictures.borrow().iter() {
            let object = at.splitn(3, '/').take(2).collect::<Vec<_>>().join("/"); // a table cell's is its table's
            if !out.contains(&object) {
                out.push(object);
            }
        }
        out
    }

    /// followHeld records what an html SetAt accepted did to the equations
    /// and fields of the text at the address at (named ats in the html): the
    /// input's number of each one it keeps, in their new order, and each one del deleted under the number the input gave it
    /// (contract section 4: deleted lists addresses as the input addressed
    /// them), however earlier operations of the plan renumbered them.
    pub(crate) fn follow_held(
        &self,
        at: &str,
        html: &str,
        ats: &[String],
        del: &[String],
    ) -> Result<()> {
        let (kept, gone) = pptx_ops_text::kept(html, ats, del)?;
        let prev = self
            .held_origin
            .borrow()
            .get(at)
            .cloned()
            .unwrap_or_default();
        let origin = |m: Mark| {
            let of = &prev[usize::from(m.field)];
            let n = usize::try_from(m.n.wrapping_sub(1))
                .ok()
                .and_then(|i| of.get(i))
                .copied()
                .unwrap_or(m.n);
            Mark { n, ..m }
        };
        let gone = gone.into_iter().map(|m| origin(m).address(at));
        self.deleted_held.borrow_mut().extend(gone);
        let mut next = [Vec::new(), Vec::new()];
        for m in kept {
            next[usize::from(m.field)].push(origin(m).n);
        }
        if next
            .iter()
            .all(|of| of.iter().zip(1..).all(|(&k, i)| k == i))
        {
            self.held_origin.borrow_mut().remove(at); // numbered as the input numbered them again
        } else {
            self.held_origin.borrow_mut().insert(at.to_string(), next);
        }
        Ok(())
    }

    /// markMade records ref, an object the plan created, as made by the
    /// plan, and with deep every object inside it (the copy of a group).
    pub(crate) fn mark_made(&self, ref_: &Ref, deep: bool) {
        self.made.borrow_mut().insert(ref_.key(), true);
        if !deep || self.ws.kind(ref_).unwrap_or_default() != "grpSp" {
            return;
        }
        let Ok(kids) = self.ws.children(ref_) else {
            return; // no children to record
        };
        for c in &kids {
            self.mark_made(c, true);
        }
    }

    /// isMade reports whether the plan created the object at ref: by an
    /// object operation (markMade), or on a slide slide.duplicate or
    /// slide.add made.
    pub(crate) fn is_made(&self, ref_: &Ref) -> bool {
        if self.made.borrow().contains_key(&ref_.key()) {
            return true;
        }
        let slide = slide_name(&ref_.part());
        self.created_slides
            .borrow()
            .iter()
            .any(|s| ascii::equal_fold(s, &slide))
    }

    /// DeletedHeld returns the addresses of the equations and fields the
    /// plan's text.set operations deleted (slide3/s17/equation:2, as read
    /// showed them before the operation), in order.
    pub fn deleted_held(&self) -> Vec<String> {
        self.deleted_held.borrow().clone()
    }
}

/// placeholderError classifies text.set's refusals of placeholders under
/// the contract (section 7): a data-ref or delete entry that names no
/// equation or field is not_found at the html or at the entry, and an html
/// that leaves one out without listing it in delete is
/// operation_failed at the html, detail listing them. Other errors are
/// returned as they are.
pub(crate) fn placeholder_error(err: Error) -> Error {
    let ref_error = err.with_as(|re: &pptx_ops_text::RefError| {
        let path = if re.delete >= 0 {
            cli::index("delete", re.delete)
        } else {
            "html".to_string()
        };
        cli::err!(
            cli::CODE_NOT_FOUND,
            path,
            "{}: {}",
            gostd::fmt::q(&re.ref_),
            re.reason
        )
        .with_hint("send each placeholder back as read shows it, its data-ref unchanged")
    });
    let e = ref_error.or_else(|| {
        err.with_as(|me: &pptx_ops_text::MissingError| {
            let msg = gostd::ErrorValue::message(me);
            cli::Error::new(cli::CODE_OPERATION_FAILED, "html", msg).with_detail(me.refs.join(", "))
        })
    });
    match e {
        Some(e) => cli::Error {
            cause: Some(err),
            ..e
        }
        .into(),
        None => err,
    }
}

/// TextReplace is text.replace: Find replaced by With in the object's text
/// body, in the run where each match starts, keeping its formatting. More
/// than one match is an error unless All is set. With Cell set the target
/// is that cell of the table frame at Target.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TextReplace {
    pub slide: String,
    pub target: String,
    pub cell: CellAt,
    pub find: String,
    pub with: String,
    pub all: bool,
    /// Occurrence picks one match, counting from 1; 0 means the only one.
    pub occurrence: i64,
}

impl Op for TextReplace {
    fn name(&self) -> String {
        TextReplace::name(self)
    }
    fn apply(&mut self, t: &Rc<Tx>) -> Result<()> {
        TextReplace::apply(self, t)
    }
}

impl TextReplace {
    /// Name implements Op.
    pub fn name(&self) -> String {
        "text.replace".into()
    }

    /// apply replaces the selected text in the target object's text body.
    pub(crate) fn apply(&mut self, t: &Rc<Tx>) -> Result<()> {
        let h = t.text_target(&self.slide, &self.target, self.cell)?;
        let at = text_addr(&h, self.cell);
        let write = || {
            pptx_ops_text::replace_text(&*h, &self.find, &self.with, self.all, self.occurrence)
                .map(|_| ())
        };
        t.note_stale_picture(&h, &at, write)
            .map_err(|err| replace_err(&at, err))
    }
}

/// replaceErr places a text.replace failure on the text at (the
/// object's or cell's address as a plan writes it) at its field: an
/// occurrence past the last match at occurrence and no match at select
/// (not_found), a match that crosses what cannot be replaced in place at
/// select, and a target without text at at.
pub(crate) fn replace_err(at: &str, err: Error) -> Error {
    let field = if err.find::<pptx_ops_text::OccurrenceError>().is_some() {
        "occurrence"
    } else if err.is(&pptx_ops_text::err_no_match()) {
        "select"
    } else if err.is(&pptx_ops_text::err_crossing()) {
        return refuse_at("select", at, err);
    } else {
        return refuse_at("at", at, err);
    };
    let e = cli::err!(cli::CODE_NOT_FOUND, field, "{at}: {err}");
    cli::Error {
        cause: Some(err),
        ..e
    }
    .into()
}

/// textAddr returns the address of a text operation's target as a plan
/// writes it: the object (slide3/s17), or its table cell
/// (slide3/s17/row:2/cell:1).
pub(crate) fn text_addr(h: &Handle, cell: CellAt) -> String {
    let at = h.ref_().string();
    if cell.is_zero() {
        return at;
    }
    format!("{at}/row:{}/cell:{}", cell.row, cell.col)
}
