use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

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
    /// Created are the addresses of what the operation created, in order:
    /// the plan's `as` names them (one, or a group of several).
    pub created: RefCell<Vec<String>>,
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
}

impl gostd::ErrorValue for Rejection {
    fn message(&self) -> String {
        self.msg.clone()
    }
}

/// reject returns a Rejection with a code, field and message, as the
/// result of the function that refuses.
pub(crate) fn reject<T>(code: &str, field: &str, msg: impl Into<String>) -> std::result::Result<T, gostd::Error> {
    Err(gostd::Error::of(Rejection { code: code.into(), field: field.into(), msg: msg.into(), ..Default::default() }))
}

/// amend_rejection returns err with f applied to its Rejection (Go sets
/// the field through the pointer errors.AsType finds); any other error
/// is returned unchanged.
pub(crate) fn amend_rejection(err: gostd::Error, f: impl FnOnce(&mut Rejection)) -> gostd::Error {
    match err.with_as::<Rejection, _>(Rejection::clone) {
        Some(mut r) => {
            f(&mut r);
            gostd::Error::of(r)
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
    /// Story opens a region over the content of root, a story's container in
    /// part, declaring it and every unit inside it before anything changes.
    pub fn story(&self, part: &str, root: Node) -> Rc<ooxml_edit::Handle> {
        todo!()
    }

    /// Main returns the main document part's name and working tree.
    pub fn main(&self) -> std::result::Result<(String, Rc<docx_model::XML>), gostd::Error> {
        todo!()
    }

    /// ReadModel returns the read model over the working copy as it stands,
    /// for the reads that need a package (styles, header and footer
    /// resolution, numbering): its views read the working trees and the parts'
    /// current bytes, without serialising the package into a zip and opening
    /// it again. Untouched parts are read only when a view asks for them, so a
    /// damaged member nothing reads fails nothing.
    pub fn read_model(&self) -> Rc<docx_model::Package> {
        todo!()
    }

    /// wordParts returns the working trees of the package's WordprocessingML
    /// parts but the main document and the numbering part: word/*.xml parts
    /// that parse (lists.rs referenced_num_ids).
    pub(crate) fn word_parts(&self, main: &str, numbering: &str) -> Vec<Node> {
        todo!()
    }
}
