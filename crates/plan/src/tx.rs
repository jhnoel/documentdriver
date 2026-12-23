use crate::*;
use gostd::{Error, Result};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

gostd::sentinel! {
    /// ErrTxDone is returned when a finished transaction is used again.
    pub fn err_tx_done = "plan: transaction already committed or rolled back"
}

gostd::sentinel! {
    /// ErrTxSealed is returned by Run once the working copy is sealed
    /// (FinishSealed): the bytes being checked and saved are fixed.
    pub fn err_tx_sealed = "plan: transaction already sealed; no operation may run"
}

gostd::sentinel! {
    /// ErrTxFailed is returned by Commit after an operation failed: the plan
    /// is all or nothing, so a failed operation poisons the transaction.
    pub fn err_tx_failed = "plan: an operation failed; nothing written"
}

/// Workspace is a format's editing view of a transaction's working copy:
/// its edit layer, which resolves addresses, hands out what operations
/// change, and records the write set they declare.
pub trait Workspace {
    /// Verify checks the working copy against the declared write set
    /// (usually Verify with the format's Units).
    fn verify(&self) -> Result<()>;

    /// Release is called once the transaction is finished. A workspace
    /// whose views of the working copy hold it in turn drops them here:
    /// they would keep each other, and the package, for ever.
    fn release(&self) {}
}

/// Tx is a plan's working copy of one package. Operations run in memory;
/// Commit checks and saves the result, and anything else discards it. The
/// file on disk changes only in Commit, and only if every check passes.
/// The Tx never hands out the package: the format's workspace, built by
/// Begin, is the only other holder.
pub struct Tx {
    pub(crate) pkg: RefCell<Option<Rc<opc::Package>>>,
    pub(crate) ws: RefCell<Option<Rc<dyn Workspace>>>,
    pub(crate) done: Cell<bool>,
    pub(crate) failed: RefCell<Option<Error>>,
    /// ids supplies fresh GUIDs and the clock; operations use nothing else.
    pub(crate) ids: RefCell<Rc<dyn ids::Source>>,
    /// verified is set by Finish between its snapshot, which verified the
    /// working copy, and its commit: nothing runs in between, so the
    /// commit does not verify again.
    pub(crate) verified: Cell<bool>,
    /// sealed is set by FinishSealed once the working copy's bytes are
    /// fixed: no operation may run after it.
    pub(crate) sealed: Cell<bool>,
}

/// Option configures a transaction.
///
/// (Go: `Option`)
pub type PlanOption = Rc<dyn Fn(&Tx)>;

/// WithIDs sets the source of fresh ids and the clock (default
/// ids.Default). A fixed source makes the output reproducible.
pub fn with_ids(s: Rc<dyn ids::Source>) -> PlanOption {
    Rc::new(move |t| *t.ids.borrow_mut() = s.clone())
}

/// Begin opens the package at path as a working copy and builds the
/// format's workspace over it with open.
pub fn begin(
    path: &str,
    open: &mut dyn FnMut(&Rc<opc::Package>) -> Rc<dyn Workspace>,
    opts: &[PlanOption],
) -> Result<Rc<Tx>> {
    Ok(begin_package(opc::open(path)?, open, opts))
}

/// begin_package is begin on a package already open, which a new document
/// is before it has a file.
pub fn begin_package(
    pkg: Rc<opc::Package>,
    open: &mut dyn FnMut(&Rc<opc::Package>) -> Rc<dyn Workspace>,
    opts: &[PlanOption],
) -> Rc<Tx> {
    let ws = open(&pkg);
    let t = Rc::new(Tx {
        pkg: RefCell::new(Some(pkg)),
        ws: RefCell::new(Some(ws)),
        done: Cell::new(false),
        failed: RefCell::new(None),
        ids: RefCell::new(ids::default()),
        verified: Cell::new(false),
        sealed: Cell::new(false),
    });
    for o in opts {
        o(&t);
    }
    t
}

impl Tx {
    /// IDs returns the transaction's source of fresh ids and the clock.
    pub fn ids(&self) -> Rc<dyn ids::Source> {
        self.ids.borrow().clone()
    }

    /// Run runs one operation, named name, as apply. If it fails, the
    /// transaction can only be rolled back: Commit then fails with
    /// ErrTxFailed.
    pub fn run(&self, name: &str, apply: &mut dyn FnMut() -> Result<()>) -> Result<()> {
        if self.done.get() {
            return Err(err_tx_done());
        }
        if self.sealed.get() {
            return Err(err_tx_sealed());
        }
        self.unfailed()?;
        apply().map_err(|e| {
            let e = gostd::errorf!(wrap e; "{name}: {e}");
            *self.failed.borrow_mut() = Some(e.clone());
            e
        })
    }

    /// Snapshot writes the working copy as it stands to dst, a new file, after
    /// the same checks Commit makes (the write set, well-formedness), without
    /// finishing the transaction: it can still be committed or rolled back.
    /// It lets a caller read the result (the edit result of a plan, or a dry
    /// run) through a read model before anything is saved.
    pub fn snapshot(&self, dst: &str) -> Result<()> {
        if self.done.get() {
            return Err(err_tx_done());
        }
        self.unfailed()?;
        self.verify()
            .and_then(|()| self.pkg()?.save_as(dst))
            .map_err(|e| gostd::errorf!(wrap e; "plan: snapshot: {e}"))
    }

    /// ChangedParts lists the parts whose bytes the plan changed so far.
    pub fn changed_parts(&self) -> Result<Vec<String>> {
        if self.done.get() {
            return Err(err_tx_done());
        }
        self.pkg()?.changed_parts()
    }

    /// Commit verifies the working copy against the plan's write set,
    /// re-tokenises every modified XML part as a well-formedness check and, if
    /// all pass, saves the package atomically. A working copy with no
    /// effective changes writes nothing. A nil error means the changes are on
    /// disk; any error means the file is untouched. The transaction is
    /// finished either way.
    pub fn commit(&self) -> Result<()> {
        self.finish_()?;
        // save_and_close re-tokenises every modified XML part before it creates
        // the temporary file, renames only after a complete, synced write, and
        // runs nothing that can fail after the rename.
        let saved = self.pkg()?.save_and_close();
        self.release();
        saved.map_err(commit_error)
    }

    /// CommitTo is Commit writing to dst instead of the file the working copy
    /// was opened from, which is left untouched. With no effective changes dst
    /// receives a byte copy of the original.
    pub fn commit_to(&self, dst: &str) -> Result<()> {
        let pkg = self.pkg()?;
        match same_file(&pkg.path(), dst) {
            Err(e) => {
                self.rollback();
                return Err(e);
            }
            Ok(true) => return self.commit(),
            Ok(false) => {}
        }
        self.finish_()?;
        let saved = pkg.save_as(dst);
        // The package was only read: closing it cannot lose anything.
        drop(pkg.close());
        self.release();
        saved.map_err(commit_error)
    }

    /// finish marks the transaction done and reports whether it may save:
    /// no operation failed and the write set holds.
    pub(crate) fn finish_(&self) -> Result<()> {
        if self.done.get() {
            return Err(err_tx_done());
        }
        if let Err(e) = self.unfailed() {
            self.rollback();
            return Err(e);
        }
        if !self.verified.get()
            && let Err(e) = self.verify()
        {
            self.rollback();
            return Err(commit_error(e));
        }
        self.done.set(true);
        Ok(())
    }
}

/// sameFile reports whether paths a and b name the same file, false if b is absent.
pub(crate) fn same_file(a: &str, b: &str) -> Result<bool> {
    let stat = |p: &str| std::fs::metadata(gostd::os::path(p));
    let ai = stat(a).map_err(|e| gostd::errors::path_error("stat", a, e))?;
    let bi = match stat(b) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        r => r.map_err(|e| gostd::errors::path_error("stat", b, e))?,
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Ok(ai.dev() == bi.dev() && ai.ino() == bi.ino())
    }
    #[cfg(not(unix))]
    {
        drop((ai, bi));
        Ok(
            std::fs::canonicalize(gostd::os::path(a))?
                == std::fs::canonicalize(gostd::os::path(b))?,
        )
    }
}

/// commit_error is e as a commit reports it.
fn commit_error(e: Error) -> Error {
    gostd::errorf!(wrap e; "plan: commit: {e}")
}

impl Tx {
    /// pkg returns the working copy, while the transaction still holds it.
    fn pkg(&self) -> Result<Rc<opc::Package>> {
        self.pkg.borrow().clone().ok_or_else(err_tx_done)
    }

    /// verify checks the working copy against the declared write set.
    fn verify(&self) -> Result<()> {
        let ws = self.ws.borrow().clone().ok_or_else(err_tx_done)?;
        ws.verify()
    }

    /// unfailed returns ErrTxFailed, with the cause, after an operation
    /// failed.
    fn unfailed(&self) -> Result<()> {
        match &*self.failed.borrow() {
            Some(e) => {
                let failed = err_tx_failed();
                Err(gostd::errorf!(wrap failed, e; "{failed}: {e}"))
            }
            None => Ok(()),
        }
    }

    /// Rollback discards the working copy. It is safe to call after Commit.
    pub fn rollback(&self) {
        if self.done.replace(true) {
            return;
        }
        if let Ok(pkg) = self.pkg() {
            // The package was only read: closing it cannot lose anything.
            drop(pkg.close());
        }
        self.release();
    }
}

/// Options control how a plan's transaction finishes.
#[derive(Clone, Default)]
pub struct Options {
    /// DryRun builds the result without saving anything.
    pub dry_run: bool,
    /// IDs supplies fresh GUIDs and the clock; nil means ids.Default().
    pub ids: Option<Rc<dyn ids::Source>>,
    /// Out is the file to write; "" writes the package in place.
    pub out: String,
    /// Unchecked (FinishSealed only) leaves out the well-formedness check
    /// of the modified XML parts: the caller's build parses every changed
    /// part of the sealed bytes and fails on one that is not well formed
    /// (opc.Package.SealUnchecked).
    pub unchecked: bool,
}

impl Tx {
    /// Finish ends a transaction whose operations have all run. It writes the
    /// working copy, after Commit's checks, to a snapshot in a temporary
    /// directory; build makes the edit result from the snapshot (reading it
    /// through the format's read model). Then, unless opt.DryRun, it commits
    /// to opt.Out, or in place when that is "", and records the file in the
    /// result's Saved, with its hash in NewBase. A plan that changes nothing (no part's saved bytes
    /// differ) writes nothing and records no Saved. Any failure leaves every
    /// file untouched.
    pub fn finish(
        &self,
        opt: &Options,
        build: &mut dyn FnMut(&str) -> Result<PlanResult>,
    ) -> Result<PlanResult> {
        let mut changed = self
            .changed_parts()
            .map_err(|e| gostd::errorf!(wrap e; "plan: snapshot: {e}"))?;
        changed.sort_unstable();
        let path = self.pkg()?.path();
        let dir = gostd::os::mkdir_temp("plan-")?;
        let snap =
            gostd::path::join(&[dir.path(), &format!("snapshot{}", gostd::path::ext(&path))]);
        self.snapshot(&snap)?;
        let mut res = build(&snap)?;
        let unchanged = changed.is_empty();
        res.unchanged = Some(crate::Unchanged::of(&*self.pkg()?, &changed));
        res.parts = changed;
        res.dry_run = opt.dry_run;
        if opt.dry_run {
            return Ok(res);
        }
        // The snapshot verified the working copy, and build only read it.
        self.verified.set(true);
        if unchanged {
            // A plan that changes nothing writes nothing: no output file, and
            // no saved file in the result (the format sets new_base to base).
            // commit_to would copy the input to opt.out, which the contract
            // forbids, so the working copy is discarded without a save.
            self.rollback();
            return Ok(res);
        }
        let pkg = self.pkg()?;
        pkg.hash_saves();
        if opt.out.is_empty() {
            self.commit()?;
            res.saved = path;
        } else {
            self.commit_to(&opt.out)?;
            res.saved = opt.out.clone();
        }
        if let Some(sum) = pkg.saved_digest() {
            res.new_base = format!("sha256:{}", gostd::hex::encode_to_string(&sum));
        }
        self.release();
        Ok(res)
    }

    /// FinishSealed ends a transaction whose operations have all run, as
    /// Finish does, without a snapshot file: it verifies the working copy and
    /// seals it into memory once (opc.Package.Seal: each modified part
    /// serialised, checked and compressed once); build makes the edit result
    /// from those bytes; then, unless opt.DryRun, the same bytes are written
    /// to opt.Out, or in place when that is "" (refused with
    /// opc.ErrChangedOnDisk when the file changed since it was opened), and
    /// the file is recorded in the result's Saved. The bytes build reads are
    /// the bytes written. Once sealed, Run refuses. Any failure leaves every
    /// file untouched. The sealed bytes are held in memory, so a format whose
    /// packages carry large media (pptx) keeps Finish.
    pub fn finish_sealed(
        &self,
        opt: &Options,
        build: &mut dyn FnMut(&Rc<Vec<u8>>) -> Result<PlanResult>,
    ) -> Result<PlanResult> {
        if self.done.get() {
            return Err(err_tx_done());
        }
        self.unfailed()?;
        self.verify().map_err(commit_error)?;
        let pkg = self.pkg()?;
        let sealed = if opt.unchecked {
            pkg.seal_unchecked()
        } else {
            pkg.seal()
        }
        .map_err(commit_error)?;
        self.sealed.set(true);
        let mut res = build(&sealed.shared())?;
        res.dry_run = opt.dry_run;
        if opt.dry_run {
            return Ok(res);
        }
        self.done.set(true);
        let path = pkg.path();
        let committed = pkg.commit_sealed(&sealed, &opt.out);
        self.release();
        committed.map_err(commit_error)?;
        res.saved = if opt.out.is_empty() {
            path
        } else {
            opt.out.clone()
        };
        Ok(res)
    }

    /// release drops the finished transaction's working copy, so that its
    /// trees can be collected while the caller still holds the Tx.
    pub(crate) fn release(&self) {
        if self.done.get() {
            self.pkg.take();
            // Taken before it is told, so that it may use the transaction.
            let ws = self.ws.take();
            if let Some(ws) = ws {
                ws.release();
            }
        }
    }
}
