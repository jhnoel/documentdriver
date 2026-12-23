use crate::*;
use gostd::Result;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

/// ErrTxDone is returned when a finished transaction is used again
/// (plan.ErrTxDone).
pub fn err_tx_done() -> gostd::Error {
    plan::err_tx_done()
}

/// ErrTxFailed is returned by Commit after an operation failed: the plan
/// is all or nothing, so a failed operation poisons the transaction
/// (plan.ErrTxFailed).
pub fn err_tx_failed() -> gostd::Error {
    plan::err_tx_failed()
}

/// Op is one operation of a plan. Operations are defined in this package
/// only; each runs against the transaction's working copy.
pub trait Op {
    /// Name is the operation's plan name, such as "object.set".
    fn name(&self) -> String;
    fn apply(&mut self, t: &Rc<Tx>) -> Result<()>;
}

/// Tx is a plan's working copy of one deck: a plan.Tx whose workspace is
/// the pptx edit layer. Operations run in memory; Commit checks the write
/// set and saves the result, and anything else discards it. The working
/// copy is never handed out: operations are the only way to change it.
pub struct Tx {
    pub(crate) tx: Rc<plan::Tx>,
    pub(crate) pkg: Rc<opc::Package>,
    pub(crate) ws: Rc<pptx_ops_edit::Workspace>,
    /// media part by SHA-256 of its bytes, once listed
    pub(crate) media: RefCell<Option<BTreeMap<[u8; 32], String>>>,
    /// addedDefaults are the content-type Default extensions this plan
    /// added for new media, lower case.
    pub(crate) added_defaults: RefCell<BTreeMap<String, bool>>,
    /// deletedSlides are the addresses of the slides slide.delete
    /// removed, in order; movedSlides those whose index a slide.reorder
    /// changed.
    pub(crate) deleted_slides: RefCell<Vec<String>>,
    pub(crate) moved_slides: RefCell<Vec<String>>,
    /// createdSlides are the addresses of the slides slide.duplicate
    /// made, in order.
    pub(crate) created_slides: RefCell<Vec<String>>,
    /// created_bytes are the parts of the slides slide.duplicate and
    /// slide.add made, as each was when made: what the plan changes of them
    /// afterwards is told by it.
    pub(crate) created_bytes: RefCell<BTreeMap<String, Vec<u8>>>,
    /// properties_set is set once document.set_properties has run.
    pub(crate) properties_set: Cell<bool>,
    /// slideAliases maps the aliases slide.add and slide.duplicate bound
    /// (without $) to the slide parts they made.
    pub(crate) slide_aliases: RefCell<BTreeMap<String, String>>,
    /// notedSlides are the addresses of the slides slide.set_speaker_notes
    /// wrote, in order.
    pub(crate) noted_slides: RefCell<Vec<String>>,
    /// replaced_slides are the addresses of the slides on which a
    /// text.replace over the document changed a text, in order.
    pub(crate) replaced_slides: RefCell<Vec<String>>,
    /// deletedHeld are the addresses of the equations and fields text.set's
    /// delete lists removed (slide3/s17/equation:2), in order.
    pub(crate) deleted_held: RefCell<Vec<String>>,
    /// heldOrigin maps a text the plan renumbered the equations or fields of
    /// (its address, slide3/s17 or slide3/s17/row:2/cell:1) to the input's
    /// number of each equation (0) and field (1) it now holds, in order; a
    /// text it lacks still numbers them as the input did.
    pub(crate) held_origin: RefCell<BTreeMap<String, [Vec<i64>; 2]>>,
    /// stalePictures are the texts (textAddr) whose picture fallback shows
    /// them as they were before the plan, in the order first written.
    pub(crate) stale_pictures: RefCell<Vec<String>>,
    /// made are the objects the plan created (object.add, the copy of
    /// object.duplicate with its descendants, object.group), by
    /// edit.Ref.Key: their equations and fields are not the
    /// input's, so deleting
    /// them lists nothing in deleted.
    pub(crate) made: RefCell<BTreeMap<String, bool>>,
    /// retired are the names of the parts this plan deleted, by PartKey:
    /// a new part never takes one, so a later operation that names a
    /// deleted slide stays not_found.
    pub(crate) retired: RefCell<BTreeMap<String, String>>,
    /// commentIdx is the highest index each comment author uses in the
    /// deck's comments, by p:cm@authorId, once read (commentIndexes).
    pub(crate) comment_idx: RefCell<Option<BTreeMap<String, i64>>>,
    /// names_in_use is new_names' index of the part names in use.
    pub(crate) names_in_use: RefCell<Option<NamesInUse>>,
    /// lineSalt is the GUID new table row and column ids derive from
    /// (lineID), drawn at the first one.
    pub(crate) line_salt: RefCell<String>,
    /// lines follow each table's rows and columns through the plan's
    /// row and column operations, by the table's address (tableKey).
    pub(crate) lines: RefCell<BTreeMap<String, Rc<LineLog>>>,
}

/// Option configures a transaction.
///
/// (Go: `Option`)
pub type OpsOption = plan::PlanOption;

/// WithIDs sets the source of fresh ids and the clock (default
/// ids.Default). A fixed source makes the output reproducible.
pub fn with_ids(s: Rc<dyn ids::Source>) -> plan::PlanOption {
    plan::with_ids(s)
}

/// Begin opens the deck at path as a working copy.
pub fn begin(path: &str, opts: &[plan::PlanOption]) -> Result<Rc<Tx>> {
    let mut ws = None;
    let tx = plan::begin(
        path,
        &mut |pkg| {
            let w = pptx_ops_edit::new(pkg);
            ws = Some((pkg.clone(), w.clone()));
            w
        },
        opts,
    )?;
    let Some((pkg, ws)) = ws else {
        gostd::bail!("plan: no workspace opened");
    };
    Ok(Rc::new(Tx {
        tx,
        pkg,
        ws,
        media: RefCell::default(),
        added_defaults: RefCell::default(),
        deleted_slides: RefCell::default(),
        moved_slides: RefCell::default(),
        created_slides: RefCell::default(),
        created_bytes: RefCell::default(),
        properties_set: Cell::default(),
        slide_aliases: RefCell::default(),
        noted_slides: RefCell::default(),
        replaced_slides: RefCell::default(),
        deleted_held: RefCell::default(),
        held_origin: RefCell::default(),
        stale_pictures: RefCell::default(),
        made: RefCell::default(),
        retired: RefCell::default(),
        comment_idx: RefCell::default(),
        names_in_use: RefCell::default(),
        line_salt: RefCell::default(),
        lines: RefCell::default(),
    }))
}

impl Tx {
    /// ids returns the transaction's source of fresh GUIDs and the clock;
    /// operations use nothing else.
    pub(crate) fn ids(&self) -> Rc<dyn ids::Source> {
        self.tx.ids()
    }

    /// Run applies op to the working copy. If it fails, the transaction can
    /// only be rolled back: Commit then fails with ErrTxFailed.
    pub fn run(self: &Rc<Self>, op: &mut dyn Op) -> Result<()> {
        let name = op.name();
        self.tx.run(&name, &mut || op.apply(self))
    }

    /// Snapshot writes the working copy as it stands to dst (plan.Tx.Snapshot).
    pub fn snapshot(&self, dst: &str) -> Result<()> {
        self.tx.snapshot(dst)
    }

    /// ChangedParts lists the parts whose bytes the plan changed so far.
    pub fn changed_parts(&self) -> Result<Vec<String>> {
        self.tx.changed_parts()
    }

    /// Aliases returns the plan's aliases (without $) and the full addresses
    /// they are bound to: an object's (slide3/s1001), a slide's (slide5).
    pub fn aliases(&self) -> BTreeMap<String, String> {
        let mut out: BTreeMap<String, String> = self
            .ws
            .aliases()
            .into_iter()
            .map(|(a, r)| (a, r.string()))
            .collect();
        let slides = self.slide_aliases.borrow().clone();
        for (a, part) in slides {
            out.insert(a, pptx_ops_edit::slide_name(&part));
        }
        out
    }

    /// Commit verifies the working copy against the plan's write set (see
    /// edit.Workspace.Verify) and saves the deck atomically (plan.Tx.Commit).
    /// A nil error means the changes are on disk; any error means the file is
    /// untouched.
    pub fn commit(&self) -> Result<()> {
        self.tx.commit()
    }

    /// CommitTo is Commit writing to dst instead of the file the working copy
    /// was opened from (plan.Tx.CommitTo).
    pub fn commit_to(&self, dst: &str) -> Result<()> {
        self.tx.commit_to(dst)
    }

    /// Finish snapshots the working copy, builds the edit result from the
    /// snapshot with build, and commits unless opt.DryRun (plan.Tx.Finish).
    /// A plan that changed the deck sets its modified time first.
    pub fn finish(
        &self,
        opt: &plan::Options,
        build: &mut dyn FnMut(&str) -> Result<plan::PlanResult>,
    ) -> Result<plan::PlanResult> {
        if !self.changed_parts()?.is_empty() {
            ooxml_coreprops::stamp_modified(&self.pkg, &self.ws.core(), self.tx.ids().now())?;
        }
        self.tx.finish(opt, build)
    }

    /// Rollback discards the working copy. It is safe to call after Commit.
    pub fn rollback(&self) {
        self.tx.rollback()
    }
}

/// run_all runs ops in order against a working copy of the deck at src and
/// ends with commit; anything that fails discards the working copy.
fn run_all(src: &str, ops: Vec<Box<dyn Op>>, commit: impl FnOnce(&Tx) -> Result<()>) -> Result<()> {
    let tx = begin(src, &[])?;
    let done = ops
        .into_iter()
        .try_for_each(|mut op| tx.run(&mut *op))
        .and_then(|()| commit(&tx));
    tx.rollback();
    done
}

/// Apply runs ops in order against a working copy of the deck at path and
/// commits the result. If any operation fails, or the commit's checks fail,
/// nothing is written.
pub fn apply(path: &str, ops: Vec<Box<dyn Op>>) -> Result<()> {
    run_all(path, ops, |tx| tx.commit())
}

/// ApplyTo is Apply writing the result to dst; src is left untouched.
pub fn apply_to(src: &str, dst: &str, ops: Vec<Box<dyn Op>>) -> Result<()> {
    run_all(src, ops, |tx| tx.commit_to(dst))
}
