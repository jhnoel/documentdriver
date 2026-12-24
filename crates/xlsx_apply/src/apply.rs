use crate::growing::{only_grows, writes_once};
use crate::*;
use gostd::{Error, ErrorValue, Result};
use std::any::Any;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use xlsx_integrity::{Findings, GateFailure, Scope};
use xlsx_ops::Rejection;

/// Checkpoint is told of a point of a run, by name.
pub type Checkpoint = Rc<dyn Fn(&str)>;

/// Options control a run.
#[derive(Clone, Default)]
pub struct Options {
    /// DryRun does everything except write.
    pub dry_run: bool,
    /// Out is the file to write; "" writes the input in place.
    pub out: String,
    /// IDs is the transaction's id source (nil: ids.Default()): the
    /// fresh GUIDs of a sheet.duplicate copy come from it, so the hidden
    /// --seed and --clock make the output reproducible.
    pub ids: Option<Rc<dyn ids::Source>>,
    /// Recalc, when set, runs the --recalc step after the gate: the
    /// formula values LibreOffice computes are spliced into the output
    /// (recalcCommit). Without it no value is ever computed.
    pub recalc: Option<Rc<RecalcOptions>>,
    /// Checkpoint, when set, is called where the run holds the most (the
    /// operations done; the sealed bytes beside the working copy; the
    /// gate; the result made, nothing written yet), for the memory
    /// budget (laws.WithinMemory).
    pub checkpoint: Option<Checkpoint>,
    /// gate replaces the commit gate (nil: integrity.GateScoped), for the
    /// tests that run the wiring before the scoped gate exists and for
    /// TestGateMatchesFullCheck.
    pub(crate) gate: Option<Rc<Gate>>,
}

/// Gate is a commit gate: the findings of the output (its second
/// argument) on the input, or a GateFailure.
pub(crate) type Gate = dyn Fn(&Rc<Vec<u8>>, &Rc<Vec<u8>>, &Scope) -> Result<Rc<Findings>>;

/// RecalcOptions are the --recalc step's (internal/xlsx/recalc.Options).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RecalcOptions {
    /// Soffice is the LibreOffice binary ("" : $DD_SOFFICE, then PATH).
    pub soffice: String,
    /// Timeout bounds LibreOffice's run (0: two minutes).
    pub timeout: gostd::time::Duration,
}

impl Options {
    /// mark calls the checkpoint callback with name, if one is configured.
    pub(crate) fn mark(&self, name: &str) {
        if let Some(checkpoint) = &self.checkpoint {
            checkpoint(name);
        }
    }
}

/// Result is a run's edit result, the contract's §4 fields.
///
/// (Go: `Result`)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ApplyResult {
    /// Base is cli.Hash of the input; NewBase of the file written ("" on
    /// a dry run; Base for a plan that changed nothing).
    pub base: String,
    pub new_base: String,
    pub dry_run: bool,
    /// Saved is the file written ("" on a dry run or a no-op).
    pub saved: String,
    /// Aliases maps each `as` name to its address ("sheet:New").
    pub aliases: BTreeMap<String, String>,
    /// Units are the changed units in the order the ops reported them,
    /// deduplicated by id (last report wins); Changed is each one's JSON
    /// (--changed full: as read shows it), in the same order.
    pub units: Vec<xlsx_ops::Unit>,
    pub changed: Vec<gostd::json::RawMessage>,
    /// ChangedIDs are the changed units' ids, aligned with Changed
    /// (the ids finishUnits reported, without re-decoding Changed's
    /// JSON; --changed ids prints these).
    pub changed_ids: Vec<String>,
    /// Deleted are the addresses the input had that no longer exist, as
    /// the input addressed them (origins), in op order.
    pub deleted: Vec<String>,
    /// Hazards: stale_values (the save asks Excel to recalculate; new
    /// when the input did not already ask), the gate's findings on the
    /// changed parts (pre-existing, new false), ref_error (new: a delete
    /// made a #REF!; its id an address in the output, ruling C12) and
    /// dead_reference (new: a reference left naming a sheet the plan
    /// deleted, ruling C10).
    pub hazards: Vec<plan::Hazard>,
    /// Parts are the changed parts, sorted.
    pub parts: Vec<String>,
    /// Unchanged counts the parts whose bytes are the input's.
    pub unchanged: plan::Unchanged,
    /// Output is the sealed package as written (nil for a no-op).
    pub output: Rc<Vec<u8>>,
}

/// Run runs plan p (decoded and checked by ops.ParsePlan) against the
/// workbook at path.
///
/// Errors: a *cli.Error for every contract refusal: io (the file),
/// stale_base, invalid_document (the package or its workbook cannot be
/// opened, or a safety limit trips), the op's own refusal at ops[n] or
/// ops[n].<field> (not_found, ambiguous, unreadable_target,
/// operation_failed with detail), invalid_output (the gate: path the op
/// that first changed the part, detail the finding). Any other error is
/// a bug (internal).
///
/// The aliases p's operations name are replaced in it by the sheets they
/// stand for.
pub fn run(path: &str, p: &mut xlsx_ops::Plan, opt: &Options) -> Result<ApplyResult> {
    run_plan(path, p, opt).map_err(input_fault)
}

/// input_fault maps an error no step named the code of: one that a part of
/// the input that cannot be read, or its content types, caused is
/// invalid_document. Any other error stays (internal, a bug).
fn input_fault(err: Error) -> Error {
    let content_types = err.with_as(|_: &opc::ContentTypesError| ()).is_some();
    if err.find::<cli::Error>().is_none() && (content_types || xlsx_ops::unreadable_part(&err)) {
        return cli::wrap(cli::CODE_INVALID_DOCUMENT, "", err);
    }
    err
}

/// run_plan is run, before input_fault.
fn run_plan(path: &str, p: &mut xlsx_ops::Plan, opt: &Options) -> Result<ApplyResult> {
    let input =
        read_file(path).map_err(|err| cli::err!(cli::CODE_IO, "", "read the workbook: {err}"))?;
    let base = cli::hash(&input);
    if let Some(e) = cli::check_hash(&p.base, &base) {
        return Err(e.into());
    }
    let input = Rc::new(input);
    let mut res = ApplyResult {
        base,
        dry_run: opt.dry_run,
        ..Default::default()
    };

    let (tx, ws) = begin(path, opt)?;
    let tx = RollbackOnDrop(tx);

    // The input's worksheets, for the append guard's check (xfDangling).
    let worksheets = ws
        .sheets()
        .into_iter()
        .filter(|s| !s.part.is_empty() && s.kind == xlsx_edit::SheetKind::KindWorksheet);
    let input_sheets: Vec<String> = worksheets.map(|s| s.part).collect();
    let checked = input.clone();
    ws.set_dangling(Rc::new(move || xf_dangling(&checked, &input_sheets)));

    // first_op names, by part key, the op that first changed the part, for
    // invalid_output's path.
    let mut first_op = BTreeMap::new();
    // ref_errs are the ref_error ids so far, each an address after the
    // latest op (followIDs); gone the input sheets deleted so far, by
    // the name each had when deleted (dangling links, danglingHazards).
    let mut ref_errs = RefErrors::default();
    let mut gone = Vec::new();
    let mut org = Origins::default();
    // copies maps each part sheet.duplicate added to the part it copied,
    // for the gate (integrity.Scope.Copies).
    let mut copies = BTreeMap::new();
    // moved is whether an op shifted rows or columns or renamed a sheet
    // in a plan of more than one op: the tables and names it listed may
    // read as the input did by the end (moved and moved back).
    let (mut moved, several) = (false, p.ops.len() > 1);
    // edges are the formatting inserts pushed past the grid, in plan
    // order (edgeCut lists what is still past it at the end).
    let mut edges = Vec::new();
    // units is the place of each unit of res.units, by id; None after an
    // op that moved or dropped them.
    let mut units: Option<HashMap<String, usize>> = None;
    let growing = only_grows(&p.ops);
    let author: Rc<str> = p.author.as_str().into();
    for (i, op) in p.ops.iter_mut().enumerate() {
        ws.set_room(0);
        if i >= growing && writes_once(&*op.spec) {
            ws.set_room(opc::default_limits().max_part_size);
        }
        let i = i as i64;
        let env = Rc::new(xlsx_ops::Env::new(
            ws.clone(),
            i,
            author.clone(),
            tx.0.ids(),
        ));
        ws.set_op(i);
        xlsx_ops::resolve_aliases(&mut *op.spec, &res.aliases).map_err(|err| op_refusal(i, err))?;
        let spec = &*op.spec;
        let alias = xlsx_ops::alias_of(spec);
        if !alias.is_empty() && res.aliases.contains_key(&alias) {
            let taken = xlsx_ops::refuse(
                cli::CODE_OPERATION_FAILED,
                "as",
                format!("the alias ${alias} is already defined by an earlier operation"),
            );
            return Err(op_refusal(i, taken.into()));
        }
        // The tables that go with a sheet sheet.delete deletes, read before
        // it runs (deleted lists them after the sheet).
        let deletes = (spec as &dyn Any).downcast_ref::<xlsx_ops::SheetDelete>();
        let gone_tables = deletes
            .map(|sd| org.sheet_tables(&ws, &sd.at.name))
            .unwrap_or_default();
        // What an insert pushes past the grid, read before it runs
        // (rulings C7 and B52: held, and listed in deleted only if
        // it is still past the grid when the plan ends).
        let edge = edge_before(&ws, spec);
        tx.0.run(&op.name, &mut || spec.run(&env))
            .map_err(|err| op_refusal(i, unwrap_run(err)))?;
        ws.chain_removable().map_err(|err| op_refusal(i, err))?;
        edges.extend(edge.and_then(|edge| org.edge_held(edge, &ws)));
        let env = Reported::take(&env);
        // Units and aliases earlier ops reported move with this op's
        // structural edits and renames: ids are final addresses.
        rebase(&mut res, &env.shifted, &env.renamed);
        let shifts = !env.shifted.is_empty() || !env.renamed.is_empty();
        moved |= shifts;
        drop_removed(&mut res, &env.removed);
        if shifts || !env.removed.is_empty() {
            units = None;
        }
        ref_errs.follow(&env);
        ref_errs.drop_overwritten(spec, &env, &ws);
        gone.append(&mut org.gone_sheets(&env.removed));
        if !alias.is_empty() && !env.created.is_empty() {
            res.aliases.insert(alias, env.created.clone());
        }
        for k in ws.touched() {
            first_op.entry(k).or_insert(i);
        }
        res.deleted
            .append(&mut org.step(&op.name, &env, gone_tables));
        let units = units.get_or_insert_with(|| {
            res.units
                .iter()
                .enumerate()
                .map(|(j, u)| (u.id.clone(), j))
                .collect()
        });
        for mut u in env.changed {
            if let Some(&j) = units.get(&u.id) {
                // A range is link-only while every report of it is.
                u.link = u.link && res.units[j].link;
                u.shows = u.shows.or(res.units[j].shows);
                res.units[j] = u;
                continue;
            }
            units.insert(u.id.clone(), res.units.len());
            res.units.push(u);
        }
        ref_errs.extend(env.ref_errors);
        let [copy, source] = env.copied;
        if !copy.is_empty() {
            copies.insert(copy, source);
        }
    }
    drop(units);
    res.deleted.append(&mut org.edge_cut(&ws, &edges));
    drop(edges); // they hold their sheets
    // A ref_error is reported only where the output still holds the
    // #REF! (ruling C15).
    let ref_errs = keep_held(&ws, ref_errs.into_ids());
    let (deleted, mut remade) = output_lacks(&ws, std::mem::take(&mut res.deleted))?;
    res.deleted = deleted_in_order(&input, shown_lines(&input, deleted)?, &read_options())?;
    let dangling = dangling_hazards(&ws, &gone);
    opt.mark("operations done");
    ws.finish()
        .map_err(|err| finish_refusal(err, ws.at_fault()))?;
    let untouched = ws.package().changed_parts()?;
    if untouched.is_empty() {
        res.unchanged = plan::Unchanged::of(&ws.package(), &untouched);
        // A plan that changes nothing writes nothing.
        if !opt.dry_run {
            res.new_base.clone_from(&res.base);
        }
        res.units.clear();
        return Ok(res);
    }
    ooxml_coreprops::stamp_modified(&ws.package(), &ws.core(), tx.0.ids().now())?;
    let mut changed = ws.package().changed_parts()?;
    res.unchanged = plan::Unchanged::of(&ws.package(), &changed);
    changed.sort();
    // The output asks for it when a plan or the input did.
    let input_stale = ws.input_full_calc();
    let mut stale = ws.recalc_requested() || input_stale;
    let scope = Scope {
        parts: changed,
        copies,
    };

    // report completes the result from the output's bytes. It runs before they
    // are written: when it fails, no file has changed.
    let mut report = |res: &mut ApplyResult, output: &Rc<Vec<u8>>| -> Result<()> {
        finish_units(res, output, &input, &org)?;
        if moved && several {
            remade = with_moved(std::mem::take(&mut remade), &res.units);
        }
        if several {
            drop_same_reads(res, &input, output, &org)?;
        }
        drop_unread(res, &input, &remade)
    };
    let mut gate_err = None;
    let popts = plan::Options {
        dry_run: opt.dry_run || opt.recalc.is_some(),
        out: opt.out.clone(),
        ..Default::default()
    };
    let finished = tx.0.finish_sealed(&popts, &mut |sealed| {
        opt.mark("sealed");
        xlsx_edit::Workspace::drop(&ws); // the input sheet's original is not held beside the gate's scan
        let found = match &opt.gate {
            Some(gate) => gate(&input, sealed, &scope),
            None => xlsx_integrity::gate_scoped(&input, sealed, &scope),
        };
        opt.mark("gate");
        let found = found.inspect_err(|err| gate_err = Some(err.clone()))?;
        res.hazards
            .append(&mut finding_hazards(&found, &scope.parts));
        res.output = sealed.clone();
        if opt.recalc.is_none() {
            report(&mut res, sealed)?;
            opt.mark("reported");
        }
        Ok(plan::new_result())
    });
    if let Some(err) = gate_err {
        return Err(err
            .with_as(|g: &GateFailure| invalid_output(g, &first_op).into())
            .unwrap_or(err));
    }
    finished.map_err(commit_error)?;
    drop((tx, ws));
    if opt.recalc.is_some() {
        let target = if opt.out.is_empty() { path } else { &opt.out };
        let sealed = std::mem::take(&mut res.output);
        let done = recalc_commit(&input, &sealed, path, target, scope, opt, &mut |out| {
            report(&mut res, out)?;
            opt.mark("reported");
            Ok(())
        })?;
        stale &= !done.complete;
        (res.output, res.parts, res.unchanged) = (done.output, done.parts, done.unchanged);
    } else {
        res.parts = scope.parts;
    }
    if !opt.dry_run {
        res.saved = if opt.out.is_empty() {
            path.into()
        } else {
            opt.out.clone()
        };
        res.new_base = cli::hash(&res.output);
    }
    if stale {
        res.hazards.insert(
            0,
            plan::Hazard {
                kind: xlsx_model::STALE_VALUES.into(),
                at: plan::DOCUMENT.into(),
                new: !input_stale,
                detail: xlsx_model::STALE_VALUES_DETAIL.into(),
                ..Default::default()
            },
        );
    }
    // One hazard per id: a cell and a conditional format or validation
    // at the same address, or two ops turning the same cell, are one
    // entry, not the same entry twice.
    let mut reported = HashSet::new();
    for id in ref_errs {
        if reported.insert(id.clone()) {
            res.hazards.push(plan::Hazard {
                kind: "ref_error".into(),
                at: id,
                new: true,
                detail: "a delete turned a reference into #REF!".into(),
                ..Default::default()
            });
        }
    }
    res.hazards.extend(dangling);
    Ok(res)
}

/// read_file reads the file at path; its error is a PathError.
pub(crate) fn read_file(path: &str) -> Result<Vec<u8>> {
    use std::io::Read;
    let mut f = std::fs::File::open(gostd::os::path(path))
        .map_err(|e| gostd::errors::path_error("open", path, e))?;
    let mut b = Vec::new();
    f.read_to_end(&mut b)
        .map_err(|e| gostd::errors::path_error("read", path, e))?;
    Ok(b)
}

/// RollbackOnDrop rolls its transaction back when it is dropped, which
/// does nothing to one that has committed.
pub(crate) struct RollbackOnDrop(pub(crate) Rc<plan::Tx>);

impl Drop for RollbackOnDrop {
    fn drop(&mut self) {
        self.0.rollback();
    }
}

/// failing is the workspace of a package the edit layer refused.
#[derive(Clone, Debug)]
pub(crate) struct Failing {
    pub(crate) err: Error,
}

impl plan::Workspace for Failing {
    /// Verify returns the error that made opening the package or workbook fail.
    fn verify(&self) -> Result<()> {
        Err(self.err.clone())
    }
}

/// begin opens path as a plan transaction with the xlsx edit layer as
/// its workspace (plan.Begin with edit.New, the transaction id source
/// from opt.IDs) and returns the transaction and its workspace. A
/// failure to open the package or its workbook is openRefusal's error.
pub(crate) fn begin(path: &str, opt: &Options) -> Result<(Rc<plan::Tx>, Rc<xlsx_edit::Workspace>)> {
    let popts: Vec<plan::PlanOption> = opt
        .ids
        .iter()
        .map(|ids| plan::with_ids(ids.clone()))
        .collect();
    let mut opened = Err(gostd::errors::new("apply: the package was not opened"));
    let open = &mut |pkg: &Rc<opc::Package>| -> Rc<dyn plan::Workspace> {
        opened = xlsx_read::check_type(pkg).and_then(|_| xlsx_edit::new(pkg));
        match &opened {
            Ok(ws) => ws.clone(),
            Err(err) => Rc::new(Failing { err: err.clone() }),
        }
    };
    let tx = plan::begin(path, open, &popts).map_err(open_refusal)?;
    match opened {
        Ok(ws) => Ok((tx, ws)),
        Err(err) => {
            tx.rollback();
            Err(open_refusal(err))
        }
    }
}

/// openRefusal maps a failure to open the package or its workbook: a
/// file that cannot be read is io, anything else invalid_document in
/// opc's words, as read gives it.
pub(crate) fn open_refusal(err: Error) -> Error {
    if let Some(e) = err.find::<cli::Error>() {
        return e;
    }
    if err.find::<gostd::errors::PathError>().is_some() {
        return cli::err!(cli::CODE_IO, "", "read the workbook: {err}").into();
    }
    // opc's words, as read and the other tools give them (rule R7).
    cli::wrap(cli::CODE_INVALID_DOCUMENT, "", err)
}

/// unwrapRun takes the op's own error back out of plan.Tx.Run's wrapping.
pub(crate) fn unwrap_run(err: Error) -> Error {
    err.find::<Rejection>().unwrap_or(err)
}

/// opRefusal maps op i's error: a Rejection (or an edit error FromEdit
/// maps) is the contract error at ops[i] or ops[i].<field>; a safety
/// limit tripping on a part read lazily is invalid_document; anything else
/// is a bug. A sheet the op would make too large is refused as the save
/// refuses it (commitError).
pub(crate) fn op_refusal(i: i64, err: Error) -> Error {
    if let Some(large) =
        err.with_as(|t: &xlsx_shift::TooLarge| opc::part_too_large(&t.part, t.room))
    {
        return commit_error(large);
    }
    if err.is(&opc::err_limit()) {
        return cli::because(
            cli::CODE_INVALID_DOCUMENT,
            "",
            "the workbook exceeds a safety limit",
            &err,
        )
        .into();
    }
    let path = cli::index("ops", i);
    let err = xlsx_ops::from_edit(err, "");
    let refused = err.with_as(|r: &Rejection| {
        let path = if r.field.is_empty() {
            path.clone()
        } else {
            cli::join(&path, &r.field)
        };
        cli::Error {
            detail: r.detail.clone(),
            matches: r.matches,
            ..cli::Error::new(&r.code, &path, r.msg.clone())
        }
    });
    refused
        .unwrap_or_else(|| cli::Error::new(cli::CODE_INTERNAL, &path, err.to_string()))
        .into()
}

/// finishRefusal maps a failure of Workspace.Finish (the flush, the
/// recalculation policy), at the operation at fault when one is known.
pub(crate) fn finish_refusal(err: Error, op: Option<i64>) -> Error {
    let path = op.map_or_else(|| "ops".into(), |op| cli::index("ops", op));
    let refused = err.with_as(|u: &xlsx_edit::Unreadable| {
        let e = cli::err!(
            cli::CODE_UNREADABLE_TARGET,
            &path,
            "{} cannot be edited safely",
            u.target
        );
        e.with_detail(u.detail.clone()).into()
    });
    if refused.is_none() && xlsx_ops::unreadable_part(&err) {
        let msg = "a part of the workbook cannot be read";
        return cli::because(cli::CODE_UNREADABLE_TARGET, &path, msg, &err).into();
    }
    refused.unwrap_or_else(|| gostd::errorf!(wrap err; "apply: finish: {err}"))
}

/// commitError maps a failure to write the sealed bytes.
pub(crate) fn commit_error(err: Error) -> Error {
    if err.is(&opc::err_changed_on_disk()) {
        return cli::err!(
            cli::CODE_IO,
            "",
            "the workbook changed on disk while the plan ran; nothing was written"
        )
        .into();
    }
    if err.find::<gostd::errors::PathError>().is_some() {
        return cli::wrap(cli::CODE_IO, "", err);
    }
    if err.find::<opc::PartError>().is_some() {
        // A member of the input the save must copy is too damaged to
        // copy: the input is at fault (contract sections 2 and 10).
        return cli::wrap(cli::CODE_INVALID_DOCUMENT, "", err);
    }
    err
}

/// invalidOutput is the refusal of a plan whose output has a finding its
/// input lacks: path the op that first changed the part (ops when the
/// findings are in parts different ops changed), detail the finding.
pub(crate) fn invalid_output(g: &GateFailure, first_op: &BTreeMap<String, i64>) -> cli::Error {
    let mut ops = g
        .introduced
        .iter()
        .map(|f| first_op.get(&plan::part_key(&f.part)));
    let first = ops.next().flatten();
    let path = match first {
        Some(&op) if ops.all(|other| other == first) => cli::index("ops", op),
        _ => "ops".into(),
    };
    let detail = g.message();
    let detail = detail
        .strip_prefix("the edit would damage the workbook: ")
        .unwrap_or(&detail);
    cli::Error::new(
        cli::CODE_INVALID_OUTPUT,
        &path,
        "the plan would damage the workbook",
    )
    .with_detail(detail)
}

/// findingHazards are the gate's findings of the output on the changed
/// parts, as defects. Each is at an address of the output (ruling C12): a finding
/// in a worksheet at its sheet's address as read shows it
/// (sheet:Budget), any other at its part name. A finding in a copy the
/// plan made (Finding.From set) is new: the output holds one more
/// occurrence than the input, its source's (ruling C21); every other one
/// was in the input, as an introduced finding was refused.
pub(crate) fn finding_hazards(found: &Findings, changed: &[String]) -> Vec<plan::Hazard> {
    let changed: HashSet<String> = changed.iter().map(|c| plan::part_key(c)).collect();
    let mut out = Vec::new();
    for k in found.kinds() {
        if k.part.is_empty() || !changed.contains(&plan::part_key(&k.part)) {
            continue;
        }
        let at = match found.sheet_name(&k.part) {
            Some(name) => xlsx_model::sheet_id(&name),
            None => k.part.clone(),
        };
        out.push(plan::Hazard {
            kind: plan::DEFECT.into(),
            at,
            new: !k.from.is_empty(),
            reason: xlsx_integrity::reason(&k.kind).into(),
            detail: k.string(),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use xlsx_integrity::Finding;

    fn refused(err: Error) -> cli::Error {
        err.with_as(cli::Error::clone).unwrap()
    }

    #[test]
    fn a_rejection_is_at_its_operation() {
        let at = Rejection {
            matches: 3,
            detail: "why".into(),
            ..xlsx_ops::refuse(cli::CODE_AMBIGUOUS, "at", "three sheets")
        };
        let e = refused(op_refusal(2, unwrap_run(at.into())));
        assert_eq!(
            (e.code.as_str(), e.path.as_str(), e.message.as_str()),
            (cli::CODE_AMBIGUOUS, "ops[2].at", "three sheets")
        );
        assert_eq!((e.detail.as_str(), e.matches), ("why", 3));
        let e = refused(op_refusal(
            0,
            xlsx_ops::refuse(cli::CODE_OPERATION_FAILED, "", "no").into(),
        ));
        assert_eq!(e.path, "ops[0]");
        let e = refused(op_refusal(1, gostd::errors::new("boom")));
        assert_eq!(
            (e.code.as_str(), e.path.as_str(), e.message.as_str()),
            (cli::CODE_INTERNAL, "ops[1]", "boom")
        );
        let limit = opc::err_limit();
        let e = refused(op_refusal(1, gostd::errorf!(wrap limit; "part: {limit}")));
        assert_eq!(
            (e.code.as_str(), e.path.as_str(), e.message.as_str()),
            (
                cli::CODE_INVALID_DOCUMENT,
                "",
                "the workbook exceeds a safety limit"
            )
        );
    }

    #[test]
    fn an_unwritten_save_is_io() {
        let e = refused(commit_error(opc::err_changed_on_disk()));
        assert_eq!(
            (e.code.as_str(), e.message.as_str()),
            (
                cli::CODE_IO,
                "the workbook changed on disk while the plan ran; nothing was written"
            )
        );
        let bug = gostd::errors::new("boom");
        assert!(commit_error(bug.clone()).same(&bug));
    }

    #[test]
    fn a_missing_workbook_is_io() {
        let missing = std::env::temp_dir()
            .join("xlsx-apply-test-missing.xlsx")
            .to_string_lossy()
            .into_owned();
        let e = refused(
            run(
                &missing,
                &mut xlsx_ops::Plan::default(),
                &Options::default(),
            )
            .unwrap_err(),
        );
        assert_eq!(
            (e.code, e.message),
            (
                cli::CODE_IO.to_string(),
                format!("read the workbook: open {missing}: no such file or directory")
            )
        );
    }

    #[test]
    fn a_finding_is_at_the_op_that_made_it() {
        let failure = |parts: &[&str]| GateFailure {
            introduced: parts
                .iter()
                .map(|p| Finding {
                    part: p.to_string(),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
        let first_op = [("/xl/a.xml", 1), ("/xl/b.xml", 1), ("/xl/c.xml", 2)]
            .map(|(k, i)| (plan::part_key(k), i))
            .into();
        let path = |parts: &[&str]| invalid_output(&failure(parts), &first_op).path;
        assert_eq!(path(&["/xl/a.xml", "/xl/b.xml"]), "ops[1]");
        assert_eq!(path(&["/xl/a.xml", "/xl/c.xml"]), "ops");
        assert_eq!(path(&["/xl/a.xml", "/xl/d.xml"]), "ops");
        assert_eq!(path(&["/xl/d.xml", "/xl/a.xml"]), "ops");
        assert_eq!(path(&[]), "ops");
    }
}
