use crate::*;
use gostd::json::{RawMessage, parse_string, raw_array, raw_object};
use gostd::{Error, Result, errorf};
use plan::{Hazard, PlanResult};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, btree_map};
use std::rc::Rc;
use vsdx_integrity::{Carried, Finding, ShapeRef};
use vsdx_read::Input;
use vsdx_vsd::Address;

/// Options control a run, as xlsx apply's.
#[derive(Clone, Default)]
pub struct Options {
    pub dry_run: bool,
    pub out: String,
    pub changed_ids: bool,
    pub ids: Option<Rc<dyn ids::Source>>,
}

/// Run runs plan p (from ops.ParsePlan) against the drawing at path and
/// returns the edit result. Errors are *cli.Error with the contract's
/// codes.
pub fn run(path: &str, p: Option<&vsdx_ops::Plan>, opt: &Options) -> Result<PlanResult> {
    let Some(p) = p else {
        return Err(cli::err!(cli::CODE_INVALID_PLAN, "", "the plan did not decode").into());
    };
    // The document-independent html pass: every html field is parsed
    // against the vsdx text grammar before the drawing is read, and
    // all faults come back together (chunk CC5).
    let mut errs = vsdx_ops::check_html(Some(p));
    // Image files are read and checked with the rest of the plan,
    // before the document opens (docs/contract.md §3, Pictures).
    errs.extend(vsdx_ops::check_images(Some(p)));
    if !errs.is_empty() {
        return Err(errs.into());
    }
    let input = Rc::new(
        gostd::os::read_file(path)
            .map_err(|e| cli::err!(cli::CODE_IO, "", "read the drawing: {e}"))?,
    );
    if let Some(e) = cli::check_base(&p.base, &input) {
        return Err(e.into());
    }
    let (input_pkg, input_recalc, input_findings) = input_facts(&input)?;
    let (tx, ws) = begin(path, opt)?;
    let res = run_in(
        &tx,
        &ws,
        path,
        p,
        opt,
        &input,
        &input_pkg,
        input_recalc,
        &input_findings,
    );
    tx.rollback();
    res.map_err(contract_error)
}

/// The rest of run, inside the transaction, which run rolls back after it.
#[allow(clippy::too_many_arguments)]
fn run_in(
    tx: &plan::Tx,
    ws: &Rc<vsdx_edit::Workspace>,
    path: &str,
    p: &vsdx_ops::Plan,
    opt: &Options,
    input: &[u8],
    input_pkg: &opc::Package,
    input_recalc: bool,
    input_findings: &[Finding],
) -> Result<PlanResult> {
    let mut res = plan::new_result();
    res.base = cli::hash(input);
    res.dry_run = opt.dry_run;
    let mut first_op = BTreeMap::new();
    let mut seen_part = BTreeSet::new();
    let mut changed: Vec<String> = Vec::new();
    let mut changed_seen = BTreeSet::new();
    let mut deleted: Vec<String> = Vec::new();
    let mut dead = BTreeSet::new();
    let mut stale_detail = String::new();
    let mut stale_op = -1;
    for (i, spec) in p.ops.iter().enumerate() {
        let i = i as i64;
        let at = cli::index("ops", i);
        let name = match op_def_of(&**spec) {
            Some(def) if !def.implemented() => {
                return Err(cli::err!(
                    cli::CODE_OPERATION_FAILED,
                    at,
                    "{} is not implemented",
                    def.name
                )
                .into());
            }
            Some(def) => def.name,
            None => "test",
        };
        let alias = op_as(&**spec);
        if !alias.is_empty() && res.aliases.contains_key(&alias) {
            let at = cli::join(&at, "as");
            return Err(cli::err!(
                cli::CODE_OPERATION_FAILED,
                at,
                "the alias ${alias} is already defined by an earlier operation"
            )
            .into());
        }
        let Some(runner) = spec.runner() else {
            return Err(cli::err!(cli::CODE_INTERNAL, at, "{name} does not run").into());
        };
        ws.only_renames(name == "page.rename");
        let (mut as_addr, mut ch, mut del, mut stale) = Default::default();
        tx.run(name, &mut || {
            (as_addr, ch, del, stale) = runner.run(ws, &res.aliases, &p.units, tx.ids())?;
            Ok(())
        })
        .map_err(|err| listed(&ws.doc(), op_refusal(i, &unwrap_run(err))))?;
        debug_assert_eq!(ws.index_fault(), None, "after op {i}, {name}");
        if !alias.is_empty() {
            if as_addr.is_empty() {
                return Err(cli::err!(
                    cli::CODE_INTERNAL,
                    at,
                    "{name} created nothing for alias ${alias}"
                )
                .into());
            }
            res.aliases.insert(alias, as_addr);
        }
        // Collect changed addresses once each, in first-change order:
        // an op repeating an earlier address neither duplicates it
        // in the result nor moves it from its first change.
        for a in ch {
            if changed_seen.insert(a.clone()) {
                changed.push(a);
            }
        }
        mark_dead_aliases(&res.aliases, &del, &mut dead);
        deleted.extend(del);
        if !stale.is_empty() && stale_detail.is_empty() {
            stale_detail = stale;
            stale_op = i;
        }
        note_parts(&ws.package(), &mut seen_part, &mut first_op, i)?;
    }
    // What the plan wrote and then set back reads as the input's
    // again: settle it to the input's bytes, and take back the cells
    // and root declarations it made that nothing needs (R2).
    vsdx_ops::settle_cells(ws, p.units == "in")
        .map_err(|err| errorf!(wrap err; "apply: settle cells: {err}"))?;
    ws.core()
        .drop_unused_root_namespaces()
        .map_err(|err| errorf!(wrap err; "apply: root namespaces: {err}"))?;
    // A plan that leaves every part as the input had it (a dynamic
    // connector made and deleted again) left no value stale: it asks
    // for no recalculation, so it stays a no-op.
    if !stale_detail.is_empty() && changed_parts(ws)?.is_empty() {
        stale_detail.clear();
    }
    if !stale_detail.is_empty() {
        if let Err(err) = ws.set_recalc_document() {
            if !err.is(&vsdx_edit::err_custom_unreadable()) {
                return Err(op_refusal(stale_op, &err));
            }
            let part = ws.custom_part();
            stale_detail = format!("RecalcDocument not set: {part} cannot be read");
        }
        note_parts(&ws.package(), &mut seen_part, &mut first_op, stale_op)?;
    }
    // The parts whose bytes differ from the input's now: a part an
    // earlier op changed and a later one restored (an object or page
    // made and deleted again) is not one, and a plan that leaves every
    // part as it was writes nothing.
    let mut parts: Vec<String> = changed_parts(ws)?
        .iter()
        .map(|part| opc::part_key(part))
        .collect();
    if parts.is_empty() {
        drop_aliases(&mut res.aliases, &dead);
        return Ok(net_nothing(tx, res, input_pkg, opt));
    }
    parts.sort();
    res.unchanged = Some(plan::Unchanged::of(&ws.package(), &parts));
    res.parts = parts.clone();
    res.deleted = input_deleted(Input::Package(input_pkg), &res.base, &p.units, &deleted)?;
    let copies =
        copy_pairs(ws, &parts).map_err(|err| cli::err!(cli::CODE_INTERNAL, "", "{err}"))?;
    let origins = copy_origins(ws, &copies);
    let made =
        created_shapes(ws, &parts).map_err(|err| cli::err!(cli::CODE_INTERNAL, "", "{err}"))?;

    let dead_refs = ws.dead_references();
    let mut sealed_hash = String::new();
    let mut gate_err: Option<Error> = None;
    let mut unchanged = false;
    let finish = plan::Options {
        dry_run: opt.dry_run,
        out: opt.out.clone(),
        ..Default::default()
    };
    let finished = tx.finish_sealed(&finish, &mut |sealed| {
        if sealed.as_slice() == input {
            // Every part the plan changed is back to the input's bytes
            // (a copy a later operation deleted): nothing is written (R2).
            unchanged = true;
            return Err(err_unchanged());
        }
        let (sealed_pkg, introduced, carried) =
            gate_findings(input_findings, sealed, &parts, &copies)
                .inspect_err(|err| gate_err = Some(err.clone()))?;
        if !introduced.is_empty() {
            let err = Error::of(GateFailure { introduced });
            gate_err = Some(err.clone());
            return Err(err);
        }
        if !opt.dry_run {
            sealed_hash = cli::hash(sealed);
        }
        res.deleted = output_lacks(
            Input::Package(&sealed_pkg),
            &res.base,
            &p.units,
            &res.deleted,
        );
        let base = res.base.clone();
        finish_units(
            &mut res,
            Input::Package(input_pkg),
            Input::Package(&sealed_pkg),
            &p.units,
            &base,
            &changed,
            opt.changed_ids,
            &made,
            &origins,
        )?;
        report_left_ends(&mut res.hazards, &sealed_pkg, ws.left_ends())?;
        res.hazards.extend(carried_hazards(&carried));
        res.hazards.extend(dead_refs.iter().map(|d| Hazard {
            kind: "dead_reference".to_string(),
            at: d.at.clone(),
            new: true,
            detail: d.detail(),
            ..Hazard::default()
        }));
        Ok(std::mem::take(&mut res))
    });
    if unchanged {
        return Ok(net_nothing(tx, res, input_pkg, opt));
    }
    if let Some(err) = gate_err {
        let introduced = err
            .with_as(|gf: &GateFailure| gf.introduced.clone())
            .unwrap_or_default();
        return Err(invalid_output(&introduced, &first_op));
    }
    let mut res = finished.map_err(commit_error)?;
    tx.rollback();
    if !opt.dry_run {
        res.new_base = sealed_hash;
        if res.saved.is_empty() {
            res.saved = if opt.out.is_empty() {
                path.to_string()
            } else {
                opt.out.clone()
            };
        }
    }
    if !stale_detail.is_empty() {
        let stale = Hazard {
            kind: "stale_values".into(),
            at: plan::DOCUMENT.into(),
            new: !input_recalc,
            detail: stale_detail,
            ..Hazard::default()
        };
        res.hazards.insert(0, stale);
    }
    drop_aliases(&mut res.aliases, &dead);
    Ok(res)
}

/// The parts of ws's working copy whose bytes differ from the input's.
fn changed_parts(ws: &vsdx_edit::Workspace) -> Result<Vec<String>> {
    ws.package()
        .changed_parts()
        .map_err(|err| errorf!(wrap err; "apply: changed parts: {err}"))
}

/// ResultJSON writes res as the vsdx apply or create result JSON (chunk
/// CC9, contract section 4): when units is the plan's units it is
/// echoed after base, and for a create result (whose Base is empty)
/// after new_base, as pptx does; with empty units it is res.JSON().
pub fn result_json(res: &mut PlanResult, units: &str, create: bool) -> Result<Vec<u8>> {
    let field = |key: &str, value: &str| plan::Field {
        key: key.to_string(),
        value: Rc::new(value.to_string()),
    };
    if units.is_empty() {
        return res.json(&[]);
    }
    if !create || res.new_base.is_empty() {
        return res.json(&[field("units", units)]);
    }
    // json puts head fields before new_base, so a create result's
    // new_base is handed back as the first head field and its own is
    // cleared for the call, then restored.
    let new_base = std::mem::take(&mut res.new_base);
    let b = res.json(&[field("new_base", &new_base), field("units", units)]);
    res.new_base = new_base;
    b
}

/// inputFacts returns whether the input asks Visio to recalculate on
/// open and every integrity finding in it, opening input with the safety
/// limits, and the package it opened.
pub(crate) fn input_facts(input: &Rc<Vec<u8>>) -> Result<(Rc<opc::Package>, bool, Vec<Finding>)> {
    let pkg = opc::open_shared(input, opc::default_limits()).map_err(open_refusal)?;
    let d = vsdx_doc::open(&pkg).map_err(open_refusal)?;
    let findings = vsdx_integrity::check(Some(&pkg)).map_err(|err| {
        cli::because(
            cli::CODE_INVALID_DOCUMENT,
            "",
            "the file cannot be opened as a drawing",
            &err,
        )
    })?;
    Ok((pkg, d.recalc.get(), findings))
}

/// begin opens path as a plan transaction with the edit layer as its
/// workspace and the transaction id source from opt.
pub(crate) fn begin(path: &str, opt: &Options) -> Result<(Rc<plan::Tx>, Rc<vsdx_edit::Workspace>)> {
    let tx_opts: Vec<plan::PlanOption> = opt
        .ids
        .iter()
        .map(|ids| plan::with_ids(ids.clone()))
        .collect();
    let ws = vsdx_edit::begin(path, &tx_opts)
        .map_err(open_refusal)?
        .expect("begin returns the workspace it opened");
    let tx = ws.tx().expect("begin sets the workspace's transaction");
    Ok((tx, ws))
}

/// openRefusal maps a failure to open the package or its drawing.
pub(crate) fn open_refusal(err: Error) -> Error {
    if let Some(ce) = err.find::<cli::Error>() {
        return ce;
    }
    if err.find::<gostd::errors::PathError>().is_some() {
        return cli::err!(cli::CODE_IO, "", "read the drawing: {err}").into();
    }
    // opc's words, as read and the other tools give them (rule R7).
    cli::wrap(cli::CODE_INVALID_DOCUMENT, "", err)
}

/// listed is err, or unreadable_target at its path when it says that an
/// address names nothing in a list of pages or masters that cannot be read.
fn listed(d: &vsdx_doc::Document, err: Error) -> Error {
    let Some(e) = err.with_as(cli::Error::clone) else {
        return err;
    };
    if e.code != cli::CODE_NOT_FOUND {
        return err;
    }
    let masters = e.path.ends_with(".master");
    let Some(why) = d.unlisted(masters) else {
        return err;
    };
    cli::err!(
        cli::CODE_UNREADABLE_TARGET,
        e.path,
        "the {} cannot be read",
        if masters { "master list" } else { "page list" }
    )
    .with_detail(why)
    .into()
}

/// contract_error gives an error no operation reports its contract code: a
/// part of the input that cannot be read is invalid_document. One that has
/// a code keeps it.
fn contract_error(err: Error) -> Error {
    if err.find::<cli::Error>().is_none()
        && (err.find::<opc::PartError>().is_some()
            || err.find::<opc::ContentTypesError>().is_some()
            || err.is(&opc::err_limit()))
    {
        return cli::wrap(cli::CODE_INVALID_DOCUMENT, "", err);
    }
    err
}

/// unwrapRun takes the op's own error back out of plan.Tx.Run's wrapping.
pub(crate) fn unwrap_run(err: Error) -> Error {
    err
}

/// opRefusal maps op i's error: a *cli.Error is the contract error at
/// ops[i] or ops[i].<field>; an edit not-found or unreadable error is
/// not_found or unreadable_target at ops[i], as is a content types
/// stream an op must register a part in and cannot, and any other part it
/// must change that is damaged; a page with no free
/// shape ID is operation_failed at ops[i]; anything else is internal.
pub(crate) fn op_refusal(i: i64, err: &Error) -> Error {
    let path = cli::index("ops", i);
    if let Some(mut e) = err.with_as(cli::Error::clone) {
        e.path = if e.path.is_empty() {
            path
        } else {
            cli::join(&path, &e.path)
        };
        e.span = None;
        return e.into();
    }
    if err.is(&opc::err_limit()) {
        return cli::because(
            cli::CODE_INVALID_DOCUMENT,
            "",
            "the drawing exceeds a safety limit",
            err,
        )
        .into();
    }
    if err.is(&vsdx_edit::err_not_found()) {
        let hint = format!(
            "addresses are as `{}` shows them, such as page0/s1",
            cli::spell("vsdx", "read")
        );
        let what = err.to_string();
        let what = what
            .rsplit_once("not in the drawing: ")
            .map_or(&*what, |(_, what)| what);
        return cli::err!(cli::CODE_NOT_FOUND, path, "the drawing has no {what}")
            .with_hint(hint)
            .into();
    }
    if let Some(u) = err.with_as(vsdx_edit::Unreadable::clone) {
        return cli::err!(
            cli::CODE_UNREADABLE_TARGET,
            path,
            "{} cannot be edited safely",
            u.target
        )
        .with_detail(u.detail)
        .into();
    }
    if let Some(ct) = err.with_as(opc::ContentTypesError::clone) {
        // An op that must register a part in a content types stream the
        // input has broken refuses at the op (contract section 10, rule
        // R7), as in xlsx and pptx.
        let e = cli::err!(
            cli::CODE_UNREADABLE_TARGET,
            path,
            "the package's content types cannot be edited safely"
        );
        return e.with_detail(ct.detail()).into();
    }
    if let Some(part) = err.with_as(|e: &opc::PartError| e.name.clone()) {
        return cli::err!(
            cli::CODE_UNREADABLE_TARGET,
            path,
            "{part} cannot be edited safely"
        )
        .with_detail(cli::explain(err))
        .into();
    }
    if let Some(x) = err.with_as(vsdx_edit::ShapeIDsExhausted::clone) {
        return cli::err!(cli::CODE_OPERATION_FAILED, path, "{}", x.reason()).into();
    }
    cli::err!(cli::CODE_INTERNAL, path, "{err}").into()
}

/// commitError maps a failure to write the sealed bytes.
pub(crate) fn commit_error(err: Error) -> Error {
    if err.is(&opc::err_changed_on_disk()) {
        return cli::err!(
            cli::CODE_IO,
            "",
            "the drawing changed on disk while the plan ran; nothing was written"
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

/// opDefOf returns the op table entry of spec, by its Spec type.
pub(crate) fn op_def_of(spec: &dyn vsdx_ops::Spec) -> Option<&'static vsdx_ops::OpDef> {
    vsdx_ops::OPS
        .iter()
        .find(|def| (def.new)().plan_type_id() == spec.plan_type_id())
}

/// opAs returns the `as` alias of spec, or "" when it has none.
pub(crate) fn op_as(spec: &dyn vsdx_ops::Spec) -> String {
    let mut alias = String::new();
    spec.visit(&mut |f, x| {
        if f.name == "as"
            && let Some(a) = x.downcast_ref::<String>()
        {
            alias.clone_from(a);
        }
    });
    alias
}

/// noteParts records the first op that changed each new part of pkg,
/// for invalid_output's path.
pub(crate) fn note_parts(
    pkg: &opc::Package,
    seen: &mut BTreeSet<String>,
    first_op: &mut BTreeMap<String, i64>,
    i: i64,
) -> Result<()> {
    let new_parts = pkg
        .changed_parts_except(Some(&mut |name| seen.contains(&opc::part_key(name))))
        .map_err(|err| errorf!(wrap err; "apply: changed parts: {err}"))?;
    for part in new_parts {
        let key = opc::part_key(&part);
        if seen.insert(key.clone()) {
            first_op.insert(key, i);
        }
    }
    Ok(())
}

/// gateFailure is the refusal of a plan whose output has a finding its
/// input lacks.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct GateFailure {
    pub(crate) introduced: Vec<Finding>,
}

impl gostd::ErrorValue for GateFailure {
    fn message(&self) -> String {
        "the edit would damage the drawing".to_string()
    }
}

gostd::sentinel! {
    /// errUnchanged stops the commit of a plan whose output is the input's
    /// bytes (netNothing).
    pub(crate) fn err_unchanged = "apply: the plan changes nothing"
}

/// netNothing ends a plan that leaves the drawing as it was: the
/// transaction is rolled back, nothing is written, and res lists no
/// change, deletion, hazard or part (ruling R2), every part of input
/// unchanged.
pub(crate) fn net_nothing(
    tx: &plan::Tx,
    mut res: PlanResult,
    input: &opc::Package,
    opt: &Options,
) -> PlanResult {
    tx.rollback();
    if !opt.dry_run {
        res.new_base = res.base.clone();
    }
    res.changed.clear();
    res.deleted.clear();
    res.hazards.clear();
    res.parts.clear();
    res.unchanged = Some(plan::Unchanged::of(input, &[]));
    res
}

/// gateFindings returns the findings of sealed on changed parts that the
/// input lacks, scoped to the changed parts, and the findings carried
/// into copies (copies: copy to source, copyPairs), which a copy may
/// hold as often as its source held them in the input
/// (integrity.Gate). It returns the package it opened sealed as, too.
pub(crate) fn gate_findings(
    input_findings: &[Finding],
    sealed: &Rc<Vec<u8>>,
    changed: &[String],
    copies: &BTreeMap<ShapeRef, ShapeRef>,
) -> Result<(Rc<opc::Package>, Vec<Finding>, Vec<Carried>)> {
    let pkg = opc::open_shared(sealed, opc::default_limits())?;
    let output = vsdx_integrity::check(Some(&pkg))?;
    let (introduced, carried) = vsdx_integrity::gate(input_findings, &output, changed, copies);
    Ok((pkg, introduced, carried))
}

/// invalidOutput is the refusal of a plan whose output has a finding its
/// input lacks: path the op that first changed the part, detail the finding.
pub(crate) fn invalid_output(introduced: &[Finding], first_op: &BTreeMap<String, i64>) -> Error {
    let Some(first) = introduced.first() else {
        return cli::err!(
            cli::CODE_INVALID_OUTPUT,
            "ops",
            "the plan would damage the drawing"
        )
        .into();
    };
    let mut op = -1;
    for f in introduced {
        match first_op.get(&opc::part_key(&f.part)) {
            Some(&i) if op < 0 || i == op => op = i,
            _ => {
                op = -1;
                break;
            }
        }
    }
    let path = if op >= 0 {
        cli::index("ops", op)
    } else {
        "ops".to_string()
    };
    cli::err!(
        cli::CODE_INVALID_OUTPUT,
        path,
        "the plan would damage the drawing"
    )
    .with_detail(format!(
        "{} in {}: {}",
        first.kind, first.part, first.detail
    ))
    .into()
}

/// The string member key of a JSON object, "" when it has none.
fn text_member(object: &BTreeMap<String, RawMessage>, key: &str) -> Result<String> {
    object
        .get(key)
        .map_or(Ok(String::new()), |b| parse_string(b))
}

/// The list member key of a JSON object, empty when it has none.
fn list_member(object: &BTreeMap<String, RawMessage>, key: &str) -> Result<Vec<RawMessage>> {
    object.get(key).map_or(Ok(Vec::new()), |b| raw_array(b))
}

/// hazardJSON is one page hazard as read shows it.
fn hazard_json(b: &[u8]) -> Result<Hazard> {
    let h = raw_object(b)?;
    Ok(Hazard {
        kind: text_member(&h, "kind")?,
        at: text_member(&h, "at")?,
        new: false,
        reason: text_member(&h, "reason")?,
        detail: text_member(&h, "detail")?,
    })
}

/// pageForChanged is the part of a page JSON the edit result reads: its
/// objects and hazards, as raw messages so each keeps read's key order.
struct PageForChanged {
    /// The layers' ids.
    layers: Vec<String>,
    objects: Vec<RawMessage>,
    hazards: Vec<RawMessage>,
    /// The addresses the notes name.
    notes: Vec<String>,
}

impl PageForChanged {
    /// Reads a page's JSON.
    fn parse(b: &[u8]) -> Result<PageForChanged> {
        let page = raw_object(b)?;
        let texts = |list: &str, key: &str| -> Result<Vec<String>> {
            list_member(&page, list)?
                .iter()
                .map(|b| text_member(&raw_object(b)?, key))
                .collect()
        };
        Ok(PageForChanged {
            layers: texts("layers", "id")?,
            objects: list_member(&page, "objects")?,
            hazards: list_member(&page, "hazards")?,
            notes: texts("notes", "at")?,
        })
    }
}

/// A unit the read-back cannot show, by its address alone.
#[derive(cli::ToJson)]
struct UnreadEntry<'a> {
    #[tag(json = "id")]
    id: &'a str,
}

/// finishUnits fills res.Changed from changed, read back from sealed
/// (the package as the plan leaves it), and res.Hazards from the hazards
/// of the changed pages in input and sealed, marked new with plan.MarkNew
/// (every hazard on a shape of made, the shapes the plan created, is new)
/// and, for the copies of origins, their source named by markCopies
/// (ruling C21).
#[allow(clippy::too_many_arguments)]
pub(crate) fn finish_units(
    res: &mut PlanResult,
    input: Input,
    sealed: Input,
    units: &str,
    base: &str,
    changed: &[String],
    changed_ids: bool,
    made: &BTreeMap<String, bool>,
    origins: &BTreeMap<String, CopyOrigin>,
) -> Result<()> {
    res.changed.clear();
    if changed.is_empty() {
        res.hazards.clear();
        return Ok(());
    }
    let summary = vsdx_read::document(sealed, base)?;
    let page_entries: BTreeMap<&str, &vsdx_read::PageEntry> =
        summary.pages.iter().map(|e| (e.id.as_str(), e)).collect();
    let pages: BTreeSet<String> = changed
        .iter()
        .filter_map(|a| vsdx_vsd::parse(a).ok())
        .map(|addr| container_of(&addr))
        .collect();
    let mut out_parts = BTreeMap::new();
    let mut in_parts = BTreeMap::new();
    let mut unread_pages = BTreeSet::new();
    let (mut out_hazards, mut in_hazards) = (Vec::new(), Vec::new());
    each_page(sealed, base, units, &pages, |page_addr, out| match out {
        Ok(out) => {
            out_hazards.extend_from_slice(&out.hazards);
            out_parts.insert(page_addr.clone(), out);
        }
        Err(err) if !is_not_found(&err) => {
            unread_pages.insert(page_addr.clone());
        }
        Err(_) => {}
    })?;
    each_page(input, base, units, &pages, |page_addr, in_| {
        if let Ok(in_) = in_ {
            in_hazards.extend_from_slice(&in_.hazards);
            in_parts.insert(page_addr.clone(), in_);
        }
    })?;
    res.hazards = plan::mark_new(&in_hazards, &out_hazards, made);
    mark_copies(&mut res.hazards, &in_hazards, origins);
    for a in with_descendants(changed, &out_parts, &in_parts) {
        let Ok(addr) = vsdx_vsd::parse(&a) else {
            continue;
        };
        let page = out_parts.get(&container_of(&addr));
        // The unit as read shows it, and the shape it is in.
        let (raw, shape) = match addr.kind {
            vsdx_vsd::KIND_PAGE => {
                let Some(entry) = page_entries.get(a.as_str()) else {
                    continue;
                };
                let raw = if changed_ids {
                    cli::marshal(&a)?
                } else {
                    cli::marshal(*entry)?
                };
                res.changed.push(raw.into());
                continue;
            }
            vsdx_vsd::KIND_SHAPE => (page.and_then(|pp| pp.objects.get(&a)), a.clone()),
            vsdx_vsd::KIND_PROP => {
                let shape = vsdx_vsd::shape_id(&container_of(&addr), addr.shape, addr.dup);
                (page.and_then(|pp| pp.props.get(&a)), shape)
            }
            _ => continue,
        };
        match raw {
            None if !unreadable(&a, &shape, &addr, &out_parts, &unread_pages) => {}
            None => res.changed.push(unread_entry(&a, changed_ids)?),
            Some(_) if changed_ids => res.changed.push(cli::marshal(&a)?.into()),
            Some(raw) => res.changed.push(raw.clone()),
        }
    }
    Ok(())
}

/// unreadable reports whether the changed unit a (in shape, its own
/// address for a shape) is absent from the read-back because read
/// cannot show it, not because the plan removed it: its page cannot be
/// read (unreadPages), or read left the shape (or the unit) out with a
/// note at its address (contract §10).
pub(crate) fn unreadable(
    a: &str,
    shape: &str,
    addr: &Address,
    out: &BTreeMap<String, PageParts>,
    unread_pages: &BTreeSet<String>,
) -> bool {
    let page = container_of(addr);
    unread_pages.contains(&page)
        || out
            .get(&page)
            .is_some_and(|pp| pp.noted.contains(shape) || pp.noted.contains(a))
}

/// unreadEntry is the changed entry of a unit the read-back cannot
/// show: its address with --changed ids, else {"id"} alone.
pub(crate) fn unread_entry(a: &str, changed_ids: bool) -> Result<RawMessage> {
    let b = if changed_ids {
        cli::marshal(a)
    } else {
        cli::marshal(&UnreadEntry { id: a })
    };
    b.map(RawMessage::from)
}

/// isNotFound reports whether err is a not_found refusal: the page the
/// read-back asked for is gone (the plan deleted it), not unreadable.
pub(crate) fn is_not_found(err: &Error) -> bool {
    err.with_as(|ce: &cli::Error| ce.code == cli::CODE_NOT_FOUND)
        .unwrap_or(false)
}

/// report_left_ends gives the connector ends the operations left behind
/// (left) their reason: on the hazard read shows of the end in the output,
/// or, where read cannot tell whether the end is at its glue, in one of its
/// own. An end that is where its glue puts it after all, or is glued no
/// more, is not reported.
fn report_left_ends(
    hazards: &mut Vec<Hazard>,
    sealed: &opc::Package,
    left: BTreeMap<vsdx_edit::MovedEnd, &'static str>,
) -> Result<()> {
    const KIND: &str = "stale_connector";
    if left.is_empty() {
        return Ok(());
    }
    let shown: HashMap<(String, bool), usize> = hazards
        .iter()
        .enumerate()
        .filter(|(_, h)| h.kind == KIND)
        .map(|(i, h)| ((h.at.clone(), h.detail.starts_with("from end")), i))
        .collect();
    let mut pages = BTreeMap::new();
    for (end, reason) in left {
        let Ok(addr) = vsdx_vsd::parse(&end.connector) else {
            continue;
        };
        let page = container_of(&addr);
        let ends = match pages.entry(page) {
            btree_map::Entry::Occupied(e) => e.into_mut(),
            btree_map::Entry::Vacant(e) => {
                let ends = vsdx_read::glued_ends(Input::Package(sealed), e.key())?;
                e.insert(ends)
            }
        };
        let key = (end.connector, end.begin);
        match ends.get(&key) {
            None | Some(Some(true)) => {}
            Some(Some(false)) => {
                if let Some(&i) = shown.get(&key) {
                    hazards[i].reason = reason.into();
                }
            }
            Some(None) => hazards.push(Hazard {
                kind: KIND.into(),
                at: key.0,
                new: true,
                reason: reason.into(),
                detail: format!(
                    "{} end was left where it was",
                    if key.1 { "from" } else { "to" }
                ),
            }),
        }
    }
    Ok(())
}

/// containerOf returns the page or master address holding addr.
pub(crate) fn container_of(addr: &Address) -> String {
    if addr.kind == vsdx_vsd::KIND_MASTER || addr.kind != vsdx_vsd::KIND_PAGE && addr.in_master {
        return vsdx_vsd::master_id(addr.container);
    }
    vsdx_vsd::page_id(addr.container, addr.page_dup)
}

/// pageParts is what finishUnits reads of one page: its objects by id,
/// its props by id, and its hazards.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PageParts {
    pub(crate) objects: HashMap<String, RawMessage>,
    /// order is the object ids in read's paint order; parent maps an
    /// object id to its group's id ("" at top level).
    pub(crate) order: Vec<String>,
    pub(crate) parent: HashMap<String, String>,
    pub(crate) props: HashMap<String, RawMessage>,
    pub(crate) hazards: Vec<Hazard>,
    /// layers holds the page's layer addresses as read shows them.
    pub(crate) layers: BTreeSet<String>,
    /// noted holds each address read's notes name: an object read
    /// left out is listed there.
    pub(crate) noted: BTreeSet<String>,
}

/// eachPage calls visit with each page of addrs read from the drawing data
/// (readPageParts), which it opens once.
fn each_page(
    data: Input,
    base: &str,
    units: &str,
    addrs: &BTreeSet<String>,
    mut visit: impl FnMut(&String, Result<PageParts>),
) -> Result<()> {
    let mut pages = vsdx_read::open_pages(data)?;
    for address in addrs {
        visit(address, read_page_parts(&mut pages, base, address, units));
    }
    Ok(())
}

/// readPageParts reads one page of a drawing and returns its objects, props
/// and hazards, keeping each object's raw bytes.
pub(crate) fn read_page_parts(
    pages: &mut vsdx_read::Pages,
    base: &str,
    address: &str,
    units: &str,
) -> Result<PageParts> {
    let b = pages.page(
        base,
        address,
        &vsdx_read::Options {
            units: units.to_string(),
            ..Default::default()
        },
    )?;
    let page = PageForChanged::parse(&b)?;
    let mut out = PageParts {
        layers: page.layers.into_iter().collect(),
        noted: page.notes.into_iter().collect(),
        ..Default::default()
    };
    for raw in page.objects {
        let Ok(object) = raw_object(&raw) else {
            continue;
        };
        let (Ok(id), Ok(parent)) = (text_member(&object, "id"), text_member(&object, "parent"))
        else {
            continue;
        };
        out.objects.insert(id.clone(), raw);
        out.order.push(id.clone());
        out.parent.insert(id, parent);
        for praw in list_member(&object, "props").unwrap_or_default() {
            if let Ok(pid) = raw_object(&praw).and_then(|prop| text_member(&prop, "id")) {
                out.props.insert(pid, praw);
            }
        }
    }
    out.hazards = page
        .hazards
        .iter()
        .filter_map(|raw| hazard_json(raw).ok())
        .collect();
    Ok(out)
}

/// withDescendants returns changed with, after each changed group, every
/// descendant of it whose read form differs between in and out (a box
/// or move of a group carries its children; docs/contract.md §3, vsdx
/// groups rule), in read's paint order, each listed once.
pub(crate) fn with_descendants(
    changed: &[String],
    out: &BTreeMap<String, PageParts>,
    in_: &BTreeMap<String, PageParts>,
) -> Vec<String> {
    let mut listed: HashSet<&str> = changed.iter().map(String::as_str).collect();
    let mut res = Vec::with_capacity(changed.len());
    let mut members: BTreeMap<String, Members> = BTreeMap::new();
    for a in changed {
        res.push(a.clone());
        let Ok(addr) = vsdx_vsd::parse(a) else {
            continue;
        };
        if addr.kind != vsdx_vsd::KIND_SHAPE {
            continue;
        }
        let page = container_of(&addr);
        let (Some(o), Some(i)) = (out.get(&page), in_.get(&page)) else {
            continue;
        };
        for id in members
            .entry(page)
            .or_insert_with(|| Members::of(o))
            .take_below(a)
        {
            if listed.contains(id) {
                continue;
            }
            if i.objects
                .get(id)
                .is_some_and(|before| Some(before) == o.objects.get(id))
            {
                continue;
            }
            listed.insert(id);
            res.push(id.to_string());
        }
    }
    res
}

/// Members are the objects of a page and, by the group they are in, the
/// places of a group's members in read's paint order. A group's members
/// are taken out when they are walked, so walking every group of a page,
/// however deep they nest, visits each object once.
struct Members<'a> {
    order: &'a [String],
    of_group: HashMap<&'a str, Vec<usize>>,
}

impl<'a> Members<'a> {
    /// The members of every group of page.
    fn of(page: &'a PageParts) -> Members<'a> {
        let mut of_group: HashMap<&str, Vec<usize>> = HashMap::new();
        for (i, id) in page.order.iter().enumerate() {
            if let Some(group) = page.parent.get(id).filter(|p| !p.is_empty()) {
                of_group.entry(group).or_default().push(i);
            }
        }
        Members {
            order: &page.order,
            of_group,
        }
    }

    /// take_below is every descendant of group, in read's paint order,
    /// except those an earlier call already gave.
    fn take_below(&mut self, group: &str) -> Vec<&'a str> {
        let mut found = self.of_group.remove(group).unwrap_or_default();
        let mut next = 0;
        while let Some(&i) = found.get(next) {
            found.extend(
                self.of_group
                    .remove(self.order[i].as_str())
                    .unwrap_or_default(),
            );
            next += 1;
        }
        found.sort_unstable();
        found.into_iter().map(|i| self.order[i].as_str()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A finding of kind bad in part.
    fn finding(part: &str) -> Finding {
        Finding {
            kind: "bad".into(),
            part: part.into(),
            detail: "why".into(),
            ..Default::default()
        }
    }

    /// The path is the operation that first changed every finding's part,
    /// else the plan's operations.
    #[test]
    fn invalid_output_path() {
        let first = BTreeMap::from([
            (opc::part_key("/a.xml"), 2),
            (opc::part_key("/b.xml"), 2),
            (opc::part_key("/c.xml"), 1),
        ]);
        let path = |parts: &[&str]| {
            let findings: Vec<Finding> = parts.iter().map(|p| finding(p)).collect();
            invalid_output(&findings, &first)
                .with_as(|e: &cli::Error| e.path.clone())
                .unwrap()
        };
        assert_eq!(path(&["/a.xml", "/b.xml"]), "ops[2]");
        assert_eq!(path(&["/a.xml", "/c.xml"]), "ops");
        assert_eq!(path(&["/a.xml", "/d.xml"]), "ops");
        assert_eq!(path(&[]), "ops");
    }

    /// An operation's error keeps its code and gets the operation's path.
    #[test]
    fn op_refusal_path() {
        let refuse = |e: Error| op_refusal(3, &e).with_as(cli::Error::clone).unwrap();
        assert_eq!(
            refuse(cli::err!(cli::CODE_NOT_FOUND, "at", "x").into()).path,
            "ops[3].at"
        );
        assert_eq!(
            refuse(cli::err!(cli::CODE_NOT_FOUND, "", "x").into()).path,
            "ops[3]"
        );
        let e = refuse(errorf!("boom"));
        assert_eq!(
            (e.code.as_str(), e.path.as_str(), e.message.as_str()),
            (cli::CODE_INTERNAL, "ops[3]", "boom")
        );
        assert_eq!(refuse(vsdx_edit::err_not_found()).code, cli::CODE_NOT_FOUND);
    }

    /// The container of each kind of address.
    #[test]
    fn containers() {
        for (address, want) in [
            ("page0", "page0"),
            ("page0~2/s5", "page0~2"),
            ("page3/s5", "page3"),
            ("master2", "master2"),
            ("master2/s5", "master2"),
        ] {
            assert_eq!(
                container_of(&vsdx_vsd::parse(address).unwrap()),
                want,
                "{address}"
            );
        }
    }

    /// The descendants of a group are found at any depth, in the page's
    /// order, and an object is not its own.
    #[test]
    fn members_below() {
        let parts = PageParts {
            order: ["a", "d", "b", "c", "e"].map(String::from).to_vec(),
            parent: [("a", ""), ("b", "a"), ("c", "b"), ("d", "b"), ("e", "")]
                .map(|(k, v)| (k.into(), v.into()))
                .into(),
            ..Default::default()
        };
        for (group, want) in [
            ("a", vec!["d", "b", "c"]),
            ("b", vec!["d", "c"]),
            ("c", vec![]),
            ("", vec![]),
            ("x", vec![]),
        ] {
            assert_eq!(Members::of(&parts).take_below(group), want, "{group}");
        }
        // Each descendant is given once, whichever group comes first.
        let mut m = Members::of(&parts);
        assert_eq!(
            (m.take_below("b"), m.take_below("a"), m.take_below("a")),
            (vec!["d", "c"], vec!["b"], vec![])
        );
    }
}
