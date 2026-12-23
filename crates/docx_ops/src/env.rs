use crate::*;
use ooxml_tree::Node;
use std::cell::RefCell;
use std::rc::Rc;

/// Env is what an operation runs against: the plan's working copy, its
/// author, change mode and clock, and the Reviser that authors the
/// operation's revisions. Run reports what it deleted and created
/// (Deleted, Created).
#[derive(Clone, Default)]
pub struct Env {
    pub(crate) character_styles: RefCell<std::collections::BTreeMap<String, bool>>,
    /// Author is the plan's author.
    pub author: String,
    /// Mode is the plan's change mode.
    pub mode: ChangeMode,
    /// Redline is how the operation marks a replacement in track mode: its
    /// own redline field's, or the plan's (use_redline).
    pub redline: RefCell<Redline>,
    /// Index is the operation's position in the plan.
    pub index: i64,
    /// Now is the time revisions are stamped with.
    pub now: gostd::time::Time,
    /// Source is the SHA-256 of the input package, PlanSeed the SHA-256 of
    /// the plan's canonical JSON: with Index they seed new paragraph ids.
    pub source: [u8; 32],
    pub plan_seed: [u8; 32],
    /// WS is the plan's working copy.
    pub ws: Option<Rc<docx_edit::Workspace>>,
    /// Rev authors the operation's revisions; the runner finishes it.
    pub rev: Option<Rc<docx_revise::Reviser>>,
    /// Deleted are the addresses of the equations and placeholders the
    /// operation deleted because its delete field listed them
    /// (docs/contract.md, section 7), for the result's deleted.
    pub deleted: RefCell<Vec<String>>,
    /// Renamed are the addresses of the bookmarks the operation renamed, the
    /// old one and the new one.
    pub renamed: RefCell<Vec<(String, String)>>,
    /// Hazards are what the operation lost of the document that read does
    /// not show and its plan did not ask for, for the edit result.
    pub hazards: RefCell<Vec<Hazard>>,
    /// Created are the addresses of what the operation created, in order:
    /// the plan's `as` names them (one, or a group of several).
    pub created: RefCell<Vec<String>>,
}

/// Hazard is a loss an operation reports: its kind, the part it is in and
/// what was lost.
#[derive(Clone, Debug)]
pub struct Hazard {
    pub kind: String,
    pub at: String,
    pub detail: String,
}

/// Rejection is an operation refusing its input: a contract error code
/// (not_found, ambiguous, refused_in_mode, unreadable_target,
/// operation_failed), the field at fault ("" for the operation), and the
/// message, the report's summary, in plan terms (addresses as a plan
/// writes them, kinds as read names them; docs/contract.md section 2).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Rejection {
    pub code: String,
    pub field: String,
    pub msg: String,
    /// Detail, when set, says what is wrong with the target in words (the
    /// errors object's detail): a part that cannot be read, named as read
    /// shows parts.
    pub detail: String,
    /// Matches, on an ambiguous refusal, is how many matches the
    /// selection or address has (the errors object's matches).
    pub matches: i64,
    /// Missing lists the units an html field left out, for an
    /// operation_failed refusal that names them.
    pub missing: Vec<String>,
    /// Hint, when set, names what gets past the refusal (the errors
    /// object's hint).
    pub hint: &'static str,
}

impl gostd::ErrorValue for Rejection {
    fn message(&self) -> String {
        self.msg.clone()
    }
}

impl From<Rejection> for gostd::Error {
    /// The refusal as an error, so that `?` and `.into()` return it.
    fn from(r: Rejection) -> gostd::Error {
        gostd::Error::of(r)
    }
}

/// reject returns a Rejection with a code, field and message, as the
/// error to return: `return Err(reject("not_found", "at", format!(..)))`.
pub(crate) fn reject(code: &str, field: &str, msg: impl Into<String>) -> gostd::Error {
    Rejection {
        code: code.into(),
        field: field.into(),
        msg: msg.into(),
        ..Default::default()
    }
    .into()
}

/// PENDING_HINT names the operations that settle a tracked change.
const PENDING_HINT: &str = "settle the tracked change first: revision.accept keeps what it did and revision.reject undoes it, each with the change's address (revision:N, listed by read with --kind revisions)";

/// reject_pending is the operation_failed refusal of field over a tracked
/// change that is already in the document, with the hint that settles it.
pub(crate) fn reject_pending(field: &str, msg: impl Into<String>) -> gostd::Error {
    amend_rejection(reject("operation_failed", field, msg), |r| {
        r.hint = PENDING_HINT;
    })
}

/// rejection is the Rejection in err's chain (Go's
/// `errors.AsType[*Rejection]`).
pub(crate) fn rejection(err: &gostd::Error) -> Option<Rejection> {
    err.with_as(Rejection::clone)
}

/// amend_rejection returns err with f applied to its Rejection (Go sets
/// the field through the pointer errors.AsType finds); any other error
/// is returned unchanged.
pub(crate) fn amend_rejection(err: gostd::Error, f: impl FnOnce(&mut Rejection)) -> gostd::Error {
    match rejection(&err) {
        Some(mut r) => {
            f(&mut r);
            r.into()
        }
        None => err,
    }
}

/// withMatches sets the number of matches on err, an ambiguous
/// refusal, and returns it; any other error is returned unchanged.
pub(crate) fn with_matches(err: gostd::Error, n: i64) -> gostd::Error {
    amend_rejection(err, |r| r.matches = n)
}

/// IsRejection reports whether err is an operation's refusal rather than
/// a failure of the engine.
pub fn is_rejection(err: &gostd::Error) -> bool {
    err.find::<Rejection>().is_some()
}

impl Env {
    /// work is the plan's working copy (ws), which the runner always sets.
    pub fn work(&self) -> &Rc<docx_edit::Workspace> {
        self.ws.as_ref().expect("the runner sets the workspace")
    }

    /// reviser is the operation's Reviser (rev), which the runner always
    /// sets.
    pub fn reviser(&self) -> &Rc<docx_revise::Reviser> {
        self.rev.as_ref().expect("the runner sets the reviser")
    }

    /// Story opens a region over the content of root, a story's container in
    /// part, declaring it and every unit inside it before anything changes.
    pub fn story(&self, part: &str, root: Node) -> Rc<ooxml_edit::Handle> {
        self.work().core().story(part, part, root)
    }

    /// Main returns the main document part's name and working tree.
    pub fn main(&self) -> std::result::Result<(String, Rc<docx_model::XML>), gostd::Error> {
        let part = self.work().document_part().to_string();
        let doc = self.work().tree(&part)?;
        Ok((part, Rc::new(docx_model::XML { doc })))
    }

    /// ReadModel returns the read model over the working copy as it stands,
    /// for the reads that need a package (styles, header and footer
    /// resolution, numbering): its views read the working trees and the parts'
    /// current bytes, without serialising the package into a zip and opening
    /// it again. Untouched parts are read only when a view asks for them, so a
    /// damaged member nothing reads fails nothing.
    pub fn read_model(&self) -> Rc<docx_model::Package> {
        docx_model::open_package(self.work().package())
    }

    /// wordParts returns the working trees of the package's WordprocessingML
    /// parts but the main document and the numbering part: word/*.xml parts
    /// that parse (lists.rs referenced_num_ids).
    pub(crate) fn word_parts(&self, main: &str, numbering: &str) -> Vec<Node> {
        let mut roots = Vec::new();
        for name in self.work().package().names() {
            let n = name.strip_prefix('/').unwrap_or(&name);
            if n == main || n == numbering || !n.starts_with("word/") || !n.ends_with(".xml") {
                continue;
            }
            if let Ok(doc) = self.work().tree(&name) {
                roots.extend(doc.root());
            }
        }
        roots
    }
}
