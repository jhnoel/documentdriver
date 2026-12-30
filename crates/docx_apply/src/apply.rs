use crate::refused::Refused;
use crate::*;
use docx_ops::{Env, Rejection};
use docx_revise::DATE_LAYOUT;
use gostd::hash::sha256;
use gostd::time::Time;
use gostd::{Error, Result, errorf};
use std::collections::{BTreeMap, HashSet};
use std::io::Read;
use std::rc::Rc;

/// PreviewTime is the stamp a review without a given time writes into its
/// discarded dry run.
pub const PREVIEW_TIME: &str = "2000-01-01T00:00:00Z";

/// Known are the bytes of a file and their SHA-256.
#[derive(Clone, Debug)]
pub struct Known {
    pub bytes: Rc<Vec<u8>>,
    pub sum: [u8; 32],
}

impl Known {
    /// of hashes bytes.
    pub fn of(bytes: Vec<u8>) -> Known {
        Known::shared(Rc::new(bytes))
    }

    /// shared is of for bytes the caller keeps.
    pub fn shared(bytes: Rc<Vec<u8>>) -> Known {
        Known {
            sum: sha256(&bytes),
            bytes,
        }
    }

    /// again is Known::of of a file read again: it hashes bytes only when
    /// they are not self's.
    pub fn again(&self, bytes: Vec<u8>) -> Known {
        if gostd::strings::bytes::same(&self.bytes, &bytes) {
            self.clone()
        } else {
            Known::of(bytes)
        }
    }

    /// hash is "sha256:<hex>" of the bytes.
    pub fn hash(&self) -> String {
        format!("sha256:{}", gostd::hex::encode_to_string(&self.sum))
    }
}

/// Options control a run.
#[derive(Clone, Default)]
pub struct Options {
    /// Commit writes the result; false, the plan is reviewed and nothing
    /// is written.
    pub commit: bool,
    /// Out is the file a commit writes; "" writes the input in place.
    pub out: String,
    /// Now is the revision time a caller gave (docx apply --clock), "" for
    /// none: a review then stamps PreviewTime and a commit the time of
    /// IDs's clock.
    pub now: String,
    /// PreviewClock: a dry run (no Commit) stamps the clock's
    /// time instead of PreviewTime; a given Now still wins.
    pub preview_clock: bool,
    /// IDs supplies the clock; nil is ids.Default().
    pub ids: Option<Rc<dyn ids::Source>>,
    /// View renders the report's markup (the equation converter).
    pub view: docx_view::Options,
    /// known is the input as the caller read it, if it did.
    pub known: Option<Known>,
    /// Input, when set, is called with the read model of the input before
    /// the operations run, for a caller that reads it too (the CLI's
    /// changed units), so the run need not keep it.
    pub input: Option<Rc<dyn Fn(&Rc<docx_model::Document>)>>,
    /// Checkpoint, when set, is called where the run holds the most (the
    /// input's read model; the working copy after the operations; each
    /// side of the gate's check; the output's read model), for the memory
    /// budget (laws.WithinMemory).
    pub checkpoint: Option<Rc<dyn Fn(&str)>>,
    /// gate replaces the commit gate (nil: integrity.GateEditWith),
    /// for the tests' law that the lazy gate is the eager one.
    pub(crate) gate: Option<GateFunc>,
    /// crossCheck runs the full comparison of every paragraph beside the
    /// narrowed one (judge) and fails the run when they differ: the
    /// tests' law that the narrowed changed is the full one.
    pub(crate) cross_check: bool,
}

/// gateFunc is the commit gate's signature (integrity.GateEditWith).
pub(crate) type GateFunc = Rc<
    dyn Fn(
        &[u8],
        &[u8],
        &dyn docx_integrity::Workspace,
        &docx_integrity::OpLog,
        &docx_integrity::GateOptions,
    ) -> gostd::Result<Rc<docx_integrity::Findings>>,
>;

impl Options {
    /// mark calls the checkpoint, if any.
    pub(crate) fn mark(&self, name: &str) {
        if let Some(checkpoint) = &self.checkpoint {
            checkpoint(name);
        }
    }
}

/// Outcome is how a plan run ended.
pub type Outcome = &'static str;

/// reviewed; nothing written
pub const PREVIEWED: &str = "previewed";

/// saved
pub const COMMITTED: &str = "committed";

/// refused; nothing written
pub const REJECTED: &str = "rejected";

/// Diagnostic is why a plan was rejected: a code, a message, and the
/// offending field's path ("ops[2].format.width") when known, the detail that says what is wrong with the target when an
/// operation gave one, and, on an ambiguous refusal, how many matches
/// the selection or address has.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Diagnostic {
    pub code: String,
    pub message: String,
    pub path: String,
    pub detail: String,
    pub hint: &'static str,
    pub matches: i64,
}

/// OpReport is one operation's outcome.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct OpReport {
    pub index: i64,
    pub op: String,
    pub applied: bool,
}

/// Report is what the operations did.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Report {
    /// Completed counts the operations that applied; StoppedAt is the one
    /// that was refused, or -1.
    pub completed: i64,
    pub stopped_at: i64,
    pub ops: Vec<OpReport>,
}

/// Result is a plan run's outcome, independent of how a CLI renders it.
///
/// (Go: `Result`)
#[derive(Default)]
pub struct ApplyResult {
    pub outcome: Outcome,
    /// Source is "sha256:<hex>" of the input.
    pub source: String,
    /// Diagnostic is set when the outcome is Rejected, and more are the
    /// other operations that would be refused too (fold_operations).
    pub diagnostic: Option<Diagnostic>,
    pub more: Vec<Diagnostic>,
    /// Report is set once the operations ran (also for some rejections).
    pub report: Option<Report>,
    /// Parts lists the parts the plan changed (none: a no-op plan writes
    /// nothing).
    pub parts: Vec<String>,
    /// Aliases maps each `as` name to the address it got.
    pub aliases: BTreeMap<String, String>,
    /// Changed are the addresses (w14:paraId) of the main document's new
    /// paragraphs and those whose read differs (paragraphsByID: the
    /// element read's markup shows, or the bytes of one it does not; when
    /// the change is provably local only the paragraphs whose read can
    /// have changed are rendered: judge), then
    /// of its headers', footers' and notes' (view.StoryParagraphs); Deleted those of its paragraphs that
    /// no longer exist, then the equations and placeholders the operations
    /// deleted through their delete fields (ops.Env.Deleted), in operation
    /// order. The contract's --changed full renders Changed through the
    /// read side.
    pub changed: Vec<String>,
    pub deleted: Vec<String>,
    /// Renamed are the bookmarks the operations renamed, by their new
    /// address, each with the first one.
    pub renamed: BTreeMap<String, String>,
    /// Hazards are the integrity findings on the parts the plan changed:
    /// pre-existing, since a plan that adds one is refused. Then what its
    /// operations lost there (ops.Env.Hazards), in operation order.
    pub hazards: Vec<Hazard>,
    /// Snapshot is the package as the plan leaves it (None when the plan
    /// changed nothing): what a commit writes.
    pub snapshot: Option<Rc<Vec<u8>>>,
    /// Output is the read model of Snapshot (nil when the plan changed
    /// nothing). The CLI reads the changed units from it (and from the
    /// input's, given to Options.Input) without opening either again.
    pub output: Option<Rc<docx_model::Document>>,
    /// Markup is the markup of each paragraph in Changed, from the HTML
    /// projection of Output.
    pub markup: docx_view::Affected,
    /// storiesBefore and storiesAfter are, by section number, what read
    /// shows of each section's headers and footers outside their
    /// addressed paragraphs, before and after the plan (paragraphs'
    /// stories): ChangedUnits lists a section whose stories read
    /// differently (ruling B38).
    pub(crate) stories_before: BTreeMap<i64, Sum>,
    pub(crate) stories_after: BTreeMap<i64, Sum>,
    /// narrowed is set when the narrowed comparison judged Changed
    /// (judge), for the tests.
    pub narrowed: bool,
    /// Paragraphs is ParagraphCount of Output, or of the input when the
    /// plan changed nothing: the count the comparison behind Changed
    /// already made, so a caller need not hash every paragraph again.
    pub paragraphs: i64,
}

pub use plan::{Hazard, hazards_help};

/// read_input reads the file at path (Go's os.ReadFile).
pub fn read_input(path: &str) -> Result<Vec<u8>> {
    let mut b = Vec::new();
    let mut f = std::fs::File::open(gostd::os::path(path))
        .map_err(|e| gostd::errors::path_error("open", path, e))?;
    f.read_to_end(&mut b)
        .map_err(|e| gostd::errors::path_error("read", path, e))?;
    Ok(b)
}

/// Run runs plan p (decoded and validated by the plan contract) against
/// the package at path. The operations' aliases are resolved in p itself,
/// so a plan runs once.
pub fn run(path: &str, p: docx_ops::Plan, opt: &Options) -> Result<ApplyResult> {
    // The run judges the bytes it read itself, whatever the caller read.
    let read = read_input(path)?;
    let input = match &opt.known {
        Some(known) => known.again(read),
        None => Known::of(read),
    };
    run_on(Some(path), &input, p, opt)
}

/// run_new runs plan p against the package input, which has no file yet, and
/// writes nothing: the result's snapshot is the package with the plan
/// applied, none when the plan changes nothing.
pub fn run_new(input: &Known, p: docx_ops::Plan, opt: &Options) -> Result<ApplyResult> {
    let opt = Options {
        commit: false,
        ..opt.clone()
    };
    run_on(None, input, p, &opt)
}

/// run_on is run on the package input, the file at path if it has one.
fn run_on(
    path: Option<&str>,
    input: &Known,
    p: docx_ops::Plan,
    opt: &Options,
) -> Result<ApplyResult> {
    let mut res = ApplyResult {
        source: input.hash(),
        ..Default::default()
    };
    if p.base.0 != res.source {
        let d = Diagnostic {
            path: "base".into(),
            ..diag("source_mismatch", "plan base does not match input bytes")
        };
        (res.outcome, res.diagnostic) = (REJECTED, Some(d));
        return Ok(res);
    }
    let now = match revision_time(opt) {
        Ok(now) => now,
        Err(bad) => {
            (res.outcome, res.diagnostic) = (REJECTED, Some(bad));
            return Ok(res);
        }
    };
    let f = fold(path, input, p, now, opt)?;
    res.report = Some(f.report);
    if f.diag.is_some() {
        (res.outcome, res.diagnostic, res.more) = (REJECTED, f.diag, f.more);
        return Ok(res);
    }
    Ok(ApplyResult {
        outcome: if opt.commit { COMMITTED } else { PREVIEWED },
        parts: f.changed,
        aliases: f.aliases,
        changed: f.paras,
        deleted: f.deleted,
        renamed: f.renamed,
        hazards: f.hazards,
        snapshot: f.snapshot,
        output: f.output,
        markup: f.markup,
        stories_before: f.stories_before,
        stories_after: f.stories_after,
        narrowed: f.narrowed,
        paragraphs: f.paragraphs,
        ..res
    })
}

/// revisionTime is the time revisions are stamped with: a review without a given time
/// stamps PreviewTime; a given time must be a real UTC second; otherwise
/// the clock's.
pub(crate) fn revision_time(opt: &Options) -> std::result::Result<Time, Diagnostic> {
    let given = if !opt.now.is_empty() {
        opt.now.as_str()
    } else if !opt.commit && !opt.preview_clock {
        PREVIEW_TIME
    } else {
        let src = opt.ids.clone().unwrap_or_else(ids::default);
        return Ok(src.now().utc().truncate(gostd::time::SECOND));
    };
    match gostd::time::parse(DATE_LAYOUT, given) {
        Ok(t) if given.len() == 20 && t.format(DATE_LAYOUT) == given => Ok(t),
        _ => {
            let msg = format!(
                "now must be a UTC time YYYY-MM-DDTHH:MM:SSZ, got {}",
                gostd::strconv::quote(given)
            );
            Err(Diagnostic {
                path: "now".into(),
                ..diag("invalid_now", msg)
            })
        }
    }
}

/// folded is what running the operations gave.
#[derive(Clone, Default)]
pub(crate) struct Folded {
    pub(crate) report: Report,
    pub(crate) diag: Option<Diagnostic>,
    pub(crate) more: Vec<Diagnostic>,
    pub(crate) changed: Vec<String>,
    pub(crate) paras: Vec<String>,
    pub(crate) deleted: Vec<String>,
    pub(crate) renamed: BTreeMap<String, String>,
    pub(crate) hazards: Vec<Hazard>,
    pub(crate) snapshot: Option<Rc<Vec<u8>>>,
    pub(crate) aliases: BTreeMap<String, String>,
    pub(crate) output: Option<Rc<docx_model::Document>>,
    pub(crate) markup: docx_view::Affected,
    /// storiesBefore, storiesAfter are Result's.
    pub(crate) stories_before: BTreeMap<i64, Sum>,
    pub(crate) stories_after: BTreeMap<i64, Sum>,
    pub(crate) paragraphs: i64,
    /// narrowed is set when the narrowed comparison judged the plan.
    pub(crate) narrowed: bool,
}

impl Folded {
    /// refused is a run that ended with report and was refused with diag.
    fn refused(report: Report, diag: Diagnostic) -> Folded {
        Folded {
            report,
            diag: Some(diag),
            ..Default::default()
        }
    }
}

/// diag returns a Diagnostic with the given code and message.
pub(crate) fn diag(code: &str, msg: impl Into<String>) -> Diagnostic {
    Diagnostic {
        code: code.into(),
        message: msg.into(),
        ..Default::default()
    }
}

/// sourceInvalid is the Diagnostic of an input that cannot be opened as a
/// Word document, in opc's words (cli.Explain), with its detail.
pub(crate) fn source_invalid(err: &Error) -> Diagnostic {
    Diagnostic {
        detail: cli::explain_detail(err),
        ..diag("source_invalid", cli::explain(err))
    }
}

/// emptyReport returns a Report whose StoppedAt is -1.
pub(crate) fn empty_report() -> Report {
    Report {
        stopped_at: -1,
        ..Default::default()
    }
}

/// refused_by is the Rejection err holds, if it is a refusal.
fn refused_by(err: &Error) -> Option<Rejection> {
    err.with_as(Rejection::clone)
}

/// InputFacts are what the run keeps of the input's read model.
struct InputFacts<'a> {
    known: &'a Known,
    facts: DocFacts,
}

/// fold runs the plan's operations on a transaction over the package.
pub(crate) fn fold(
    path: Option<&str>,
    input: &Known,
    p: docx_ops::Plan,
    now: Time,
    opt: &Options,
) -> Result<Folded> {
    // The read model's open refuses a package that is not a zip or has
    // no usable document part, in opc's words (cli.Explain), as read and
    // the other tools give them (rule R7). It
    // is read once, for everything the run needs of the input (the
    // paragraphs before the plan, the caller's own reading), and not kept
    // while the operations run.
    let in_doc = match docx_model::open_hashed(&input.bytes, input.sum) {
        Ok(d) => d,
        Err(err) => return Ok(Folded::refused(empty_report(), source_invalid(&err))),
    };
    let before = InputFacts {
        known: input,
        facts: read_facts(&in_doc),
    };
    if let Some(f) = &opt.input {
        f(&in_doc);
    }
    opt.mark("input read");
    // What is left of the input holds no node: InputFacts is addresses,
    // hashes and bytes, and the caller's reading (Options.input) has only
    // borrowed the model; the program's keeps JSON values. Renders and
    // indexes made of the model on the way are in it, or were dropped.
    docx_model::recycle_document(in_doc);
    let mut opened = None;
    let mut open = |pkg: &Rc<opc::Package>| -> Rc<dyn plan::Workspace> {
        match docx_edit::new(pkg, docx_edit::Options { source: input.sum }) {
            Ok(ws) => {
                opened = Some(Ok(ws.clone()));
                ws
            }
            Err(err) => {
                opened = Some(Err(err.clone()));
                Rc::new(Failing { err })
            }
        }
    };
    let begun = match path {
        Some(path) => plan::begin(path, &mut open, &[]),
        None => opc::open_shared(&input.bytes, opc::default_limits())
            .map(|pkg| plan::begin_package(pkg, &mut open, &[])),
    };
    let tx = match begun {
        Ok(tx) => tx,
        Err(err) => return Ok(Folded::refused(empty_report(), source_invalid(&err))),
    };
    let done = match opened {
        Some(Ok(ws)) => fold_operations(&tx, ws, &before, p, now, opt).or_else(input_fault),
        Some(Err(err)) if err.is(&docx_model::err_para_id_space()) => Ok(Folded::refused(
            empty_report(),
            diag("paragraph_id_allocation", err.to_string()),
        )),
        Some(Err(err)) => Ok(Folded::refused(empty_report(), source_invalid(&err))),
        None => Err(errorf!("the transaction opened no workspace")),
    };
    tx.rollback();
    done
}

/// input_fault is the refusal of a run a step outside the operations stopped
/// with err because a part of the input, or its content types, cannot be
/// read, or one exceeds a safety limit; any other error stays (internal, a
/// bug).
fn input_fault(err: Error) -> Result<Folded> {
    let faults = [opc::err_content_types(), opc::err_limit()];
    if err.find::<opc::PartError>().is_some() || faults.iter().any(|f| err.is(f)) {
        return Ok(Folded::refused(empty_report(), source_invalid(&err)));
    }
    Err(err)
}

/// fold_operations is fold on the open transaction tx, whose workspace is
/// ws; the caller rolls it back.
fn fold_operations(
    tx: &Rc<plan::Tx>,
    ws: Rc<docx_edit::Workspace>,
    input: &InputFacts,
    mut p: docx_ops::Plan,
    now: Time,
    opt: &Options,
) -> Result<Folded> {
    let mut rep = empty_report();
    let copies = find_box_copies(&ws);
    if !p.styles.is_empty()
        && let Err(err) = tx.run("styles", &mut || p.define_styles(&ws))
    {
        return match refused_by(&err) {
            Some(r) => Ok(Folded::refused(
                rep,
                Diagnostic {
                    code: r.code,
                    path: r.field,
                    message: r.msg,
                    detail: r.detail,
                    hint: r.hint,
                    matches: 0,
                },
            )),
            None => Err(errorf!(wrap err; "define paragraph styles: {err}")),
        };
    }
    let plan_seed = sha256(p.seed_json().as_bytes());
    let mode = if p.change_mode.0 == "direct" {
        docx_revise::Mode::Direct
    } else {
        docx_revise::Mode::Track
    };
    // removed are the addresses the operations deleted through their
    // delete fields (equations, placeholders), in operation order.
    let mut removed = Vec::new();
    // lost are the losses the operations reported, in operation order.
    let mut lost = Vec::new();
    // renamed are the names bookmarks were given, each with the first one.
    let mut renamed = BTreeMap::new();
    let mut changed_by: BTreeMap<String, i64> = BTreeMap::new();
    let oplog = docx_integrity::new_op_log();
    let mut refused = Refused::default();
    for (i, op) in p.ops.iter_mut().enumerate() {
        let i = i as i64;
        let rev = docx_revise::new(&p.author, now, mode);
        if mode == docx_revise::Mode::Track {
            rev.set_floor(ws.clone()); // ruling B39: one revision id counter for the document
        }
        let mut env = Env::default();
        (env.author, env.mode, env.index, env.now) =
            (p.author.clone(), p.change_mode.clone(), i, now);
        env.redline = p.redline.clone().into();
        (env.source, env.plan_seed) = (input.known.sum, plan_seed);
        (env.ws, env.rev) = (Some(ws.clone()), Some(rev));
        let env = Rc::new(env);
        let name = &op.name;
        let Some(spec) = op.spec.as_deref_mut() else {
            return Err(errorf!("ops[{i}] {name}: the operation was not decoded"));
        };
        if refused.follows_from(spec) {
            continue;
        }
        if !keeps_para_ids(name) {
            ws.drop_para_ids();
        }
        let applied = resolve_aliases(&env, spec)
            .and_then(|()| claim_alias(ws.registry(), spec))
            .and_then(|()| {
                let mut run = || {
                    spec.run(&env)?;
                    env.reviser().finish()?;
                    let created = env.created.borrow().clone();
                    define_aliases(ws.registry(), spec, &created)
                };
                match refused.any() {
                    // The transaction takes no operation after one that
                    // failed: this one is only tried on its working copy,
                    // which is thrown away.
                    true => run(),
                    false => tx.run(name, &mut run),
                }
            });
        let mut entry = OpReport {
            index: i,
            op: name.clone(),
            applied: true,
        };
        if let Err(mut err) = applied {
            if err.is(&docx_ops::err_not_implemented()) {
                // An operation not ported yet refuses at the operation,
                // before it changes anything: the plan writes nothing.
                err = Rejection {
                    code: "operation_failed".into(),
                    msg: format!("{name} is not implemented yet; nothing was written"),
                    ..Default::default()
                }
                .into();
            }
            if !docx_ops::is_rejection(&err) {
                err = unreadable_at(name, err);
            }
            let Some(r) = refused_by(&err) else {
                if refused.any() {
                    break;
                }
                return Err(errorf!(wrap err; "ops[{i}] {name}: {err}"));
            };
            if !refused.any() {
                entry.applied = false;
                rep.ops.push(entry);
                (rep.completed, rep.stopped_at) = (i, i);
            }
            let mut path = format!("ops[{i}]");
            if !r.field.is_empty() {
                path = format!("{path}.{}", r.field);
            }
            let went_on = refused.add(
                Diagnostic {
                    code: r.code,
                    message: r.msg,
                    path,
                    detail: r.detail,
                    hint: r.hint,
                    matches: r.matches,
                },
                spec,
            );
            if went_on {
                continue;
            }
            break;
        }
        if refused.any() {
            continue;
        }
        oplog.record(i, &**ws.core())?;
        rep.ops.push(entry);
        rep.completed = i + 1;
        removed.append(&mut env.deleted.borrow_mut());
        for (old, new) in env.renamed.borrow_mut().drain(..) {
            let first = renamed.remove(&old).unwrap_or(old);
            renamed.insert(new, first);
        }
        lost.append(&mut env.hazards.borrow_mut());
        // The first operation to change each part, to name the operation
        // that introduced a nonconformity in it. The parts an earlier
        // operation changed are not compared again.
        let changed = ws.package().changed_parts_except(Some(&mut |name| {
            changed_by.contains_key(&plan::part_key(name))
        }))?;
        changed_by.extend(changed.iter().map(|name| (plan::part_key(name), i)));
    }
    if refused.any() {
        return Ok(refused.folded(rep));
    }
    opt.mark("operations done");
    let unsynced = match &copies {
        Some(copies) => copies.sync(&ws)?,
        None => Vec::new(),
    };
    // Notes whose last reference the plan removed go with it, and then
    // the parts and relationships the plan made and no longer uses
    // (docs/contract.md §4: a comment, header or note made and deleted
    // again writes nothing).
    ws.drop_unreferenced_notes()?;
    ws.drop_unused()?;
    // So do the root namespace declarations it added for them (w14 and
    // its mc:Ignorable entry for a paragraph id, r for a reference),
    // before the id repairs below decide whether anything was written.
    ws.core().drop_unused_root_namespaces()?;
    if ws.package().changed_parts()?.is_empty() {
        // The plan changed nothing: the file stays as it is, without the
        // paragraph-id repair (reading it gives the same ids), and no
        // output file is written.
        tx.rollback();
        let mut aliases = alias_addresses(ws.registry());
        drop_dead_paragraphs(&mut aliases, &input.facts.has);
        return Ok(Folded {
            report: rep,
            aliases,
            paragraphs: input.facts.order.len() as i64,
            ..Default::default()
        });
    }
    ooxml_coreprops::stamp_modified(ws.package(), ws.core(), now)?;
    // The repaired ids and the created paragraphs' ids are written now.
    if let Err(err) = ws.finish() {
        return Ok(Folded::refused(rep, diag("package_write", err.to_string())));
    }
    let changed = ws.package().changed_parts()?;
    let mut gate_err = None;
    let mut f = Folded {
        aliases: alias_addresses(ws.registry()),
        renamed,
        ..Default::default()
    };
    // The working copy is sealed into memory once; the gate checks those
    // bytes and a commit writes them. The gate parses every changed part
    // and refuses one that is not well formed (an "xml:" finding the input
    // lacks), so the seal does not tokenise them first.
    let finish = plan::Options {
        dry_run: !opt.commit,
        out: opt.out.clone(),
        unchecked: true,
        ..Default::default()
    };
    let finished = tx.finish_sealed(&finish, &mut |out| {
        // One check of the output: the gate's, whose findings on the
        // changed parts are the hazards.
        let o = docx_integrity::GateOptions {
            mark: opt.checkpoint.clone(),
            sealed: true,
            ..Default::default()
        };
        let core: &dyn docx_integrity::Workspace = &**ws.core();
        let found = match &opt.gate {
            Some(gate) => gate(&input.known.bytes, out, core, &oplog, &o),
            None => docx_integrity::gate_edit_with(&input.known.bytes, out, core, &oplog, &o),
        }
        .inspect_err(|err| gate_err = Some(err.clone()))?;
        f.hazards = hazards_in(&found, &changed);
        // A story a later operation deleted lost nothing.
        let there = lost.drain(..).filter(|h| ws.package().has(&h.at));
        f.hazards.extend(there.map(|h| Hazard {
            kind: h.kind,
            at: h.at,
            new: true,
            detail: h.detail,
            ..Hazard::default()
        }));
        f.hazards.extend(unsynced.iter().cloned());
        f.snapshot = Some(Rc::new(out.to_vec()));
        Ok(plan::new_result())
    });
    if let Some(err) = gate_err {
        return match err.with_as(|g: &docx_integrity::GateFailure| invalid_output(g, &changed_by)) {
            Some(d) => Ok(Folded::refused(rep, d)),
            None => Err(err),
        };
    }
    if let Err(err) = finished {
        if err.find::<opc::PartError>().is_some() {
            // A member of the input the save must copy is too damaged to
            // copy: the input is at fault (contract sections 2 and 10).
            return Ok(Folded::refused(rep, source_invalid(&err)));
        }
        return Err(err);
    }
    (f.report, f.changed) = (rep, changed);
    // The working copy is done with (a dry run's too): its trees, which
    // the op log also reaches, go before the output's read model is
    // built, so the two are never held at once.
    let pkg = ws.package().clone();
    tx.rollback();
    // The nodes of its trees were held by the workspace (the registry, the
    // stories' styles and views, the reviser), by the plan's operations, by
    // the op log and by the write set, which all end here: rollback lets go
    // of the transaction's, and nothing else has the workspace, or the
    // package would be shared and left alone. What goes on, f and removed,
    // is addresses, text and the saved bytes.
    drop((p, ws, oplog, copies));
    pkg.recycle();
    // One read model of the output: the report's markup, the changed
    // paragraphs and the CLI's changed units.
    let output = docx_model::open_document(&f.snapshot.clone().unwrap_or_default())?;
    let after = read_facts(&output);
    f.paragraphs = after.order.len() as i64;
    // The changed paragraphs, judged by what read shows of them, and
    // their markup, from the renders that judged them (judge).
    f.judge(input.known, &output, &input.facts, &after, opt)?;
    f.output = Some(output);
    drop_dead_paragraphs(&mut f.aliases, &after.has);
    f.deleted.extend(input_content(&removed, &input.facts.has));
    opt.mark("output read");
    Ok(f)
}

/// unreadableAt returns the refusal of operation op whose engine error
/// err says a part it needs cannot be read, and err otherwise. A package
/// whose content types cannot register a part the operation adds, or an
/// error that explains itself (a part that is not well formed, a damaged
/// zip member, a wrong root: opc's and the edit layer's errors), is
/// unreadable_target at the operation, since none of its fields names
/// the part (docs/contract.md section 10, rulings A7 and R6): the message
/// in plan terms, the detail what is wrong with the part. A safety limit
/// is not a defect of a part and stays an error of the run.
pub(crate) fn unreadable_at(op: &str, err: Error) -> Error {
    if err.is(&opc::err_content_types()) {
        return docx_ops::unreadable(
            "",
            format!("{op} must add a part, but the package's content types cannot register it"),
            docx_ops::fault_text(&err),
        );
    }
    match docx_ops::explained(&err) {
        Some(why) if !err.is(&opc::err_limit()) => {
            docx_ops::unreadable("", format!("{op} needs a part that cannot be read"), why)
        }
        _ => err,
    }
}

/// failing is the workspace of a package the docx edit layer refused.
#[derive(Clone, Debug)]
pub(crate) struct Failing {
    pub(crate) err: Error,
}

impl plan::Workspace for Failing {
    /// Verify returns the stored error.
    fn verify(&self) -> Result<()> {
        Err(self.err.clone())
    }
}

/// invalidOutput is the refusal of a plan whose output has a nonconformity
/// its input did not: the path names the operation that first changed the
/// part it is in ("ops" when no single operation can be named), the
/// message says nothing was written, the detail what was introduced.
pub(crate) fn invalid_output(
    g: &docx_integrity::GateFailure,
    changed_by: &BTreeMap<String, i64>,
) -> Diagnostic {
    let mut op = Some(g.op()).filter(|op| *op >= 0);
    if op.is_none() {
        for f in &g.introduced {
            let by = changed_by.get(&plan::part_key(&f.part)).copied();
            if by.is_none() || (op.is_some() && by != op) {
                op = None;
                break;
            }
            op = by;
        }
    }
    let path = op.map_or("ops".to_string(), |op| format!("ops[{op}]"));
    Diagnostic {
        path,
        detail: g.faults(),
        ..diag("invalid_output", docx_integrity::GATE_MESSAGE)
    }
}

/// hazardsIn returns the integrity findings of the output on the changed
/// parts, as defects, from the gate's findings (complete on every changed part).
pub(crate) fn hazards_in(found: &docx_integrity::Findings, changed: &[String]) -> Vec<Hazard> {
    let in_: HashSet<String> = changed.iter().map(|c| plan::part_key(c)).collect();
    let kinds = found
        .kinds()
        .into_iter()
        .filter(|k| in_.contains(&plan::part_key(&k.part)));
    kinds
        .map(|k| {
            // The class is the reason beside the detail, never its prefix.
            let (reason, detail) = k
                .message
                .split_once(": ")
                .unwrap_or((&k.message, &k.message));
            Hazard {
                kind: plan::DEFECT.into(),
                at: docx_model::rooted(&k.part),
                new: false,
                reason: reason.into(),
                detail: detail.into(),
            }
        })
        .collect()
}

/// keepsParaIDs reports whether the operation name leaves every paragraph
/// id of the package in place and adds only those of
/// docxedit.Workspace.CommentParaID, so that many comments cost one scan of
/// the package.
fn keeps_para_ids(name: &str) -> bool {
    matches!(name, "comment.add" | "comment.reply" | "comment.set_status")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_revisions_are_stamped_with() {
        let at = |opt: Options| {
            revision_time(&opt)
                .map(|t| t.format(DATE_LAYOUT))
                .map_err(|d| (d.path, d.message))
        };
        assert_eq!(at(Options::default()).unwrap(), PREVIEW_TIME);
        let clock = ids::fixed(0, gostd::time::date(2024, 2, 3, 4, 5, 6, 789));
        assert_eq!(
            at(Options {
                commit: true,
                ids: Some(clock.clone()),
                ..Default::default()
            })
            .unwrap(),
            "2024-02-03T04:05:06Z"
        );
        assert_eq!(
            at(Options {
                preview_clock: true,
                ids: Some(clock),
                ..Default::default()
            })
            .unwrap(),
            "2024-02-03T04:05:06Z"
        );
        assert_eq!(
            at(Options {
                now: "2026-01-02T03:04:05Z".into(),
                ..Default::default()
            })
            .unwrap(),
            "2026-01-02T03:04:05Z"
        );
        for now in [
            "2026-01-02",
            "2026-02-30T00:00:00Z",
            "2026-01-02T03:04:05.5Z",
            "2026-01-02T03:04:05+00:00",
        ] {
            let (path, message) = at(Options {
                now: now.into(),
                ..Default::default()
            })
            .unwrap_err();
            assert_eq!(
                (path.as_str(), message),
                (
                    "now",
                    format!("now must be a UTC time YYYY-MM-DDTHH:MM:SSZ, got \"{now}\"")
                )
            );
        }
    }

    #[test]
    fn a_limit_is_not_a_defect_of_a_part() {
        let limit = opc::err_limit();
        assert!(unreadable_at("text.replace", limit.clone()).same(&limit));
        let r =
            refused_by(&unreadable_at("comment.add", opc::err_content_types())).expect("a refusal");
        assert_eq!(
            (r.code.as_str(), r.msg.as_str()),
            (
                "unreadable_target",
                "comment.add must add a part, but the package's content types cannot register it"
            )
        );
    }

    /// A file read again has the hash of the bytes read then.
    #[test]
    fn a_changed_file_is_hashed_again() {
        let known = Known::of(b"one".to_vec());
        assert_eq!(known.hash(), cli::hash(b"one"));
        assert!(Rc::ptr_eq(
            &known.again(b"one".to_vec()).bytes,
            &known.bytes
        ));
        let other = known.again(b"two".to_vec());
        assert_eq!(
            (other.hash(), &**other.bytes),
            (cli::hash(b"two"), &b"two"[..])
        );
    }
}
