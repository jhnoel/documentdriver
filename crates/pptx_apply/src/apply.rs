use crate::*;
use ascii::lower;
use gostd::Result;
use gostd::json::RawMessage;
use pptx_model::{Deck, Object, Slide, short_name};
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// Options control a run: dry run, the id source and the output file
/// (plan.Options), and how much of each changed object the result shows.
#[derive(Clone, Default)]
pub struct Options {
    /// DryRun builds the result without saving anything.
    pub dry_run: bool,
    /// IDs supplies fresh GUIDs and the clock; nil means ids.Default().
    pub ids: Option<Rc<dyn ids::Source>>,
    /// Out is the file to write; "" writes the deck in place.
    pub out: String,
    /// ChangedIDs shows each changed object as its address only.
    pub changed_ids: bool,
}

/// Hazard is a contradiction in the result, as the read model reports it
/// (plan.Hazard). New is set when the input did not have it (same kind
/// and object).
pub type Hazard = plan::Hazard;

/// Result is the edit result of a plan: the units it was read in, then
/// the engine's envelope (plan.Result). Its aliases map to addresses
/// (slide3/s1001), Changed holds the new and changed objects of every
/// slide the plan addressed, in slide then paint order, as the JSON view
/// shows them, and Deleted the removed objects' input addresses.
///
/// (Go: `Result`)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ApplyResult {
    pub units: String,
    pub result: plan::PlanResult,
}

/// Opened is an open package that is closed when it goes out of scope
/// (Go's defer p.Close()).
pub struct Opened(pub Rc<opc::Package>);

impl Drop for Opened {
    fn drop(&mut self) {
        // Closing releases the file; its error adds nothing.
        drop(self.0.close());
    }
}

/// DeckFile is a deck file the result reads more than once, opened when it is
/// first read: a result that shows no slide needs no file that opens. Each
/// reading is a package of its own, whose limits count from zero as if the
/// file were opened again; what they hold of the parts is shared.
pub(crate) struct DeckFile<'a> {
    path: &'a str,
    open: OnceCell<Opened>,
    /// read is the deck read_slide reads slides of.
    read: OnceCell<(Rc<Deck>, Opened)>,
}

impl DeckFile<'_> {
    /// new is the deck file at path.
    pub(crate) fn new(path: &str) -> DeckFile<'_> {
        DeckFile {
            path,
            open: OnceCell::new(),
            read: OnceCell::new(),
        }
    }

    /// open_read is the deck, as open_read opens it.
    pub(crate) fn open_read(&self) -> Result<(Opened, Rc<Deck>)> {
        let first = match self.open.get() {
            Some(first) => first,
            None => {
                let p = Opened(opc::open(self.path)?);
                self.open.get_or_init(|| p)
            }
        };
        let p = Opened(first.0.read_again());
        let d = pptx_model::open_deck(&p.0)?;
        Ok((p, d))
    }

    /// read_slide reads one slide through the read model. The slides share one
    /// reading of the deck; one that fails there, as when the slides before it
    /// used up a limit, is read again from a reading of its own.
    pub(crate) fn read_slide(&self, slide: &str) -> Result<Rc<Slide>> {
        let shared = match self.read.get() {
            Some((d, _)) => d,
            None => {
                let (p, d) = self.open_read()?;
                &self.read.get_or_init(|| (d, p)).0
            }
        };
        let read = |d: &Deck| d.read_slide(&d.resolve_slide(slide)?);
        read(shared).or_else(|_| read(&self.open_read()?.1))
    }

    /// with_parts is the deck with the parts named as the bytes given: a
    /// private copy, never saved, whose trees are its own.
    fn with_parts(&self, parts: &BTreeMap<String, Vec<u8>>) -> Result<(Opened, Rc<Deck>)> {
        let (first, _) = self.open_read()?;
        let p = Opened(first.0.open_again());
        for (name, bytes) in parts {
            p.0.part(name)?.set_bytes(bytes);
        }
        let d = pptx_model::open_deck(&p.0)?;
        Ok((p, d))
    }
}

/// get returns a copy of a cell's value, so that no borrow is held.
fn get<T: Clone>(c: &RefCell<T>) -> T {
    c.borrow().clone()
}

/// io_error is an io error of the run with no path.
fn io_error(what: &str, err: impl std::fmt::Display) -> gostd::Error {
    cli::err!(cli::CODE_IO, "", "{what}: {err}").into()
}

/// Run applies the plan text to the deck at path. Any failure leaves
/// every file untouched. The error is a *cli.Error or cli.Errors with
/// the contract's codes: every fault of the plan itself (found without
/// the deck) together, then the first operation that does not apply.
pub fn run(path: &str, plan_text: &[u8], opt: &Options) -> Result<ApplyResult> {
    let mut p = pptx_ops::parse_plan(plan_text)?;
    let steps = p
        .compile()
        .map_err(|err| crate::box_hint::with_box_hints(path, &p, err))?;
    let base = hash_file(path).map_err(|err| io_error("read the deck", err))?;
    if let Some(e) = cli::check_hash(&p.base, &base) {
        return Err(e.into());
    }
    // The deck is opened as read opens it, so a file that is not one
    // is invalid_document saying what is wrong, before any operation
    // runs (contract section 10).
    let (pkg, _) =
        pptx_model::open(path).map_err(|err| cli::wrap(cli::CODE_INVALID_DOCUMENT, "", err))?;
    pkg.close().map_err(|err| io_error("close the deck", err))?;
    let tx_opts: Vec<_> = opt
        .ids
        .iter()
        .map(|ids| pptx_ops::with_ids(ids.clone()))
        .collect();
    let tx = pptx_ops::begin(path, &tx_opts)
        .map_err(|err| cli::wrap(cli::CODE_INVALID_DOCUMENT, "", err))?;
    let res = run_steps(path, base, &p, steps, &tx, opt);
    tx.rollback();
    res
}

/// hash_file is cli::hash of the content of the file at path, which is
/// never held whole.
pub fn hash_file(path: &str) -> Result<String> {
    use std::io::Read;
    let mut f = std::fs::File::open(gostd::os::path(path))
        .map_err(|err| gostd::errors::path_error("open", path, err))?;
    let mut h = gostd::hash::Sha256::new();
    let mut b = vec![0; 64 << 10];
    loop {
        match f.read(&mut b) {
            Ok(0) => return Ok(format!("sha256:{}", gostd::hex::encode_to_string(&h.sum()))),
            Ok(n) => h.write(&b[..n]),
            Err(err) if err.kind() == std::io::ErrorKind::Interrupted => {}
            Err(err) => return Err(gostd::errors::path_error("read", path, err)),
        }
    }
}

/// run_steps runs the plan's operations on tx, builds the result and
/// commits it.
fn run_steps(
    path: &str,
    base: String,
    p: &pptx_ops::Plan,
    steps: Vec<Box<dyn pptx_ops::Op>>,
    tx: &Rc<pptx_ops::Tx>,
    opt: &Options,
) -> Result<ApplyResult> {
    for (i, mut op) in steps.into_iter().enumerate() {
        tx.run(&mut *op)
            .map_err(|err| op_error(i as i64, err.unwrap_one().unwrap_or(err)))?;
    }
    let po = plan::Options {
        dry_run: opt.dry_run,
        ids: opt.ids.clone(),
        out: opt.out.clone(),
        ..Default::default()
    };
    let done = tx.finish(&po, &mut |snap| Ok(result(path, snap, p, tx, opt)?.result));
    let mut res = done.map_err(|err| {
        if err.is(&plan::err_undeclared()) {
            return cli::Error {
                cause: Some(err.clone()),
                ..cli::Error::new(cli::CODE_INTERNAL, "", err.to_string())
            }
            .into();
        }
        if err.find::<opc::PartError>().is_some() {
            // A member of the input that the save must copy is too
            // damaged to copy: the input, not the caller's file system,
            // is at fault (contract sections 2 and 10).
            return cli::wrap(cli::CODE_INVALID_DOCUMENT, "", err);
        }
        cli::wrap(cli::CODE_IO, "", err)
    })?;
    res.base = base;
    if !res.dry_run {
        if res.parts.is_empty() {
            // a no-op writes nothing
            res.saved = String::new();
            res.new_base = res.base.clone();
        } else if res.new_base.is_empty() {
            res.new_base =
                hash_file(&res.saved).map_err(|err| io_error("read the saved deck", err))?;
        }
    }
    Ok(ApplyResult {
        units: p.units.clone(),
        result: res,
    })
}

/// opError classifies the failure of operation i under the contract's
/// codes.
pub(crate) fn op_error(i: i64, err: gostd::Error) -> cli::Error {
    use pptx_ops_text::{ManyError, RangeError};
    let at = cli::index("ops", i);
    if let Some(mut own) = err.with_as(cli::Error::clone) {
        // The operation classified its failure itself (the slide
        // operations), at a path relative to the operation.
        own.path = cli::join(&at, &own.path);
        return own;
    }
    if err.is(&opc::err_limit()) {
        return cli::because(
            cli::CODE_INVALID_DOCUMENT,
            "",
            "the deck exceeds a safety limit",
            &err,
        );
    }
    let mut e = cli::Error {
        cause: Some(err.clone()),
        ..cli::Error::new(cli::CODE_OPERATION_FAILED, &at, err.to_string())
    };
    if is_explained(&err) {
        // A part the operation needs cannot be read (a damaged zip
        // member, XML that is not well formed): its target is
        // unreadable, refused at the operation (contract section 10).
        e.code = cli::CODE_UNREADABLE_TARGET.into();
        e.path = format!("{at}.at");
        e.message = "the operation needs a part that cannot be read".into();
        e.detail = cli::explain(&err);
    } else if let Some(matches) = err.with_as(|many: &ManyError| many.matches) {
        e.code = cli::CODE_AMBIGUOUS.into();
        e.matches = matches;
        e.path = format!("{at}.select");
        e.hint = "give occurrence (1-based) or all".into();
    } else if let Some((mut field, mut msg)) =
        err.with_as(|rng: &RangeError| (rng.field.clone(), gostd::ErrorValue::message(rng)))
    {
        // A value outside what its type allows where the target does
        // not already hold it: refused as the plan's checks refuse it.
        if field.is_empty() {
            field = "html".into();
        }
        if !msg.starts_with(&field) {
            msg = format!("{field}: {msg}"); // an object.set fault names its field already
        }
        e.code = cli::CODE_INVALID_OPERATION.into();
        e.path = format!("{at}.{field}");
        e.message = msg;
    } else if err.is(&pptx_ops_text::err_no_match()) {
        e.code = cli::CODE_NOT_FOUND.into();
        e.path = format!("{at}.select");
    } else if err.is(&pptx_ops_prop::err_not_derived()) {
        // The operation needs a value of its own target that the file
        // stores unreadably: the one refusal a pre-existing defect causes.
        e.code = cli::CODE_UNREADABLE_TARGET.into();
        e.path = format!("{at}.at");
        e.detail = err.to_string();
        e.message =
            "the target stores a value this operation needs in a form that cannot be read".into();
    } else if err.is(&pptx_ops_edit::err_no_object()) || err.is(&pptx_ops_edit::err_bad_address()) {
        e.code = cli::CODE_NOT_FOUND.into();
        e.hint = format!(
            "addresses are as `{}` shows them, such as slide3/s17",
            cli::spell("pptx", "read")
        );
    }
    e
}

/// isExplained reports whether err's chain holds an error that says in
/// words what is wrong with a part of the input (opc.PartError,
/// opc.ContentTypesError).
pub(crate) fn is_explained(err: &gostd::Error) -> bool {
    let v = err.value();
    v.explain().is_some() || v.unwrap_errors().iter().any(is_explained)
}

/// slide_key is the case-blind key of the slide an address or a slide
/// argument names.
fn slide_key(slide: &str) -> String {
    lower(&slide_name(slide))
}

/// result builds the edit result comparing input and output decks.
pub(crate) fn result(
    in_: &str,
    out: &str,
    p: &pptx_ops::Plan,
    tx: &pptx_ops::Tx,
    opt: &Options,
) -> Result<ApplyResult> {
    let (in_, out) = (&DeckFile::new(in_), &DeckFile::new(out));
    let mut res = plan::new_result();
    res.dry_run = true;
    let deleted_slides = tx.deleted_slides();
    let gone: BTreeSet<String> = deleted_slides.iter().map(|s| lower(s)).collect();
    // Slides slide.duplicate made are new: the input has no objects of
    // theirs to compare, and their hazards are the output's. One a later operation deleted
    // leaves the result altogether.
    let mut created = tx.created_slides();
    let made: BTreeSet<String> = created.iter().map(|s| lower(s)).collect();
    let created_any = !created.is_empty();
    created.retain(|s| !gone.contains(&lower(s)));
    for (a, addr) in tx.aliases() {
        let slide = addr.split_once('/').map_or(&*addr, |(slide, _)| slide);
        if gone.contains(&slide_key(slide)) {
            continue; // an alias to an object on a deleted slide leaves aliases
        }
        res.aliases.insert(a, addr);
    }
    let mut hz_pre = Vec::new();
    let mut hz_post = Vec::new();
    let held = tx.deleted_held();
    // objects are the changed entries of the objects of each slide.
    let mut objects: BTreeMap<String, Vec<RawMessage>> = BTreeMap::new();
    // places are the paint positions, by address, of the input's objects on
    // the slides the plan deleted something of.
    let mut places: BTreeMap<String, i64> = BTreeMap::new();
    // present holds the object ids of every slide read after the plan,
    // by slide: an alias to an object a later operation deleted leaves
    // aliases, as one on a deleted slide does.
    let mut present: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    // A new slide is an entry of its own, below, and so is an object on it
    // the plan made or changed after the slide: one that reads otherwise
    // than when the slide was made.
    let mut made_as = tx.created_bytes();
    made_as.retain(|part, _| !gone.contains(&lower(&short_name(part))));
    let mut as_made = None;
    let now = match created[..] {
        [] => None,
        _ => Some(out.open_read()?),
    };
    for slide in &created {
        let post = out.read_slide(slide)?;
        present.insert(slide_key(slide), object_ids(&post));
        hz_post.extend(hazards(&post));
        let part = &post.part;
        let (Some((p_now, _)), Some(b)) = (&now, made_as.get(part)) else {
            continue;
        };
        if *b == p_now.0.part(part)?.bytes()? {
            continue;
        }
        if as_made.is_none() {
            as_made = Some(out.with_parts(&made_as)?);
        }
        let Some((_, d)) = &as_made else { continue };
        for o in changes(
            &*d.read_slide(part)?,
            &post,
            &p.units,
            opt,
            objects.entry(slide_key(slide)).or_default(),
        )?
        .1
        {
            hz_post.extend(changed_hazards(&post, &o));
        }
    }
    let mut addressed = p.slides();
    addressed.extend(tx.replaced_slides());
    let mut once = BTreeSet::new();
    addressed.retain(|s| once.insert(slide_key(s)));
    for slide in &addressed {
        let slide = slide.as_str();
        let key = slide_key(slide);
        // New slides are above. Changes an
        // earlier operation made on a slide a later one deleted leave
        // changed, deleted and hazards: the slide's address is in deleted.
        if made.contains(&key) || gone.contains(&key) {
            continue;
        }
        let pre = in_.read_slide(slide)?;
        let post = out.read_slide(slide)?;
        let pre_objects = get(&pre.objects);
        let after = object_ids(&post);
        let (was, is) = changes(
            &pre,
            &post,
            &p.units,
            opt,
            objects.entry(key.clone()).or_default(),
        )?;
        for b in was {
            hz_pre.extend(changed_hazards(&pre, &b));
        }
        for o in is {
            hz_post.extend(changed_hazards(&post, &o));
        }
        let had = res.deleted.len();
        for o in &pre_objects {
            if after.contains(&o.id) {
                res.deleted.extend(deleted_table_lines(tx, &pre, o));
            } else {
                res.deleted.push(format!("{}/{}", pre.name, o.id));
            }
        }
        if !held.is_empty() || had < res.deleted.len() {
            let address = |o: &Rc<Object>| lower(&format!("{}/{}", pre.name, o.id));
            places.extend(pre_objects.iter().map(address).zip(0..));
        }
        present.insert(key, after);
        hz_pre.extend(hazards(&pre));
        hz_post.extend(hazards(&post));
    }
    res.aliases.retain(|_, addr| match addr.split_once('/') {
        // A slide alias ($name, no object id) stays while its slide does.
        None | Some((_, "")) => true,
        Some((slide, id)) => present
            .get(&lower(slide))
            .is_none_or(|ids| ids.contains(id)),
    });
    let mut kept = created.clone();
    kept.extend(
        addressed
            .iter()
            .map(|s| slide_name(s))
            .filter(|s| !made.contains(&lower(s)) && !gone.contains(&lower(s))),
    );
    let copies = copies_of(in_, tx, &kept)?;
    hz_post.extend(stale_pictures(tx, &present));
    res.hazards = plan::mark_new(&hz_pre, &hz_post, &copies.created());
    name_sources(in_, &copies, &mut res.hazards)?;
    res.deleted.extend(
        deleted_slides
            .iter()
            .filter(|s| !made.contains(&lower(s)))
            .cloned(),
    );
    res.deleted.extend(held);
    if !res.deleted.is_empty() {
        res.deleted = deleted_in_order(&indexed(in_)?.2, &places, res.deleted);
    }
    let restructured = !tx.moved_slides().is_empty() || !deleted_slides.is_empty() || created_any;
    let slides = slide_changes(in_, out, restructured, &tx.noted_slides(), &created, opt)?;
    if tx.set_properties() {
        res.changed.extend(document_change(in_, out, opt)?);
    }
    objects.retain(|_, entries| !entries.is_empty());
    res.changed.extend(changed_in_order(out, slides, objects)?);
    Ok(ApplyResult {
        units: p.units.clone(),
        result: res,
    })
}

/// changed_in_order returns the changed entries of slides and, by slide, of
/// objects in document order: slide by slide as the deck out shows them,
/// each slide before its objects.
fn changed_in_order(
    out: &DeckFile,
    slides: Vec<(String, RawMessage)>,
    mut objects: BTreeMap<String, Vec<RawMessage>>,
) -> Result<Vec<RawMessage>> {
    if slides.is_empty() && objects.len() < 2 {
        return Ok(objects.into_values().flatten().collect());
    }
    let mut slides: BTreeMap<String, RawMessage> = slides.into_iter().collect();
    let mut res = Vec::new();
    for part in &indexed(out)?.1.slides {
        let k = lower(&short_name(part));
        res.extend(slides.remove(&k));
        res.extend(objects.remove(&k).into_iter().flatten());
    }
    Ok(res)
}

/// deleted_in_order returns the deleted addresses in the input's document
/// order, each once: slides gives the index of each slide, places the paint
/// position of each object. An address the input lacks is left out, for the
/// plan made what it names, and one in something deleted whole, which stands
/// for what it held.
fn deleted_in_order(
    slides: &BTreeMap<String, usize>,
    places: &BTreeMap<String, i64>,
    deleted: Vec<String>,
) -> Vec<String> {
    let place = |at: &str| -> Option<Vec<(u8, i64)>> {
        let mut parts = at.split('/');
        let slide = lower(parts.next()?);
        let mut key = vec![(0, i64::try_from(*slides.get(&slide)?).ok()?)];
        for part in parts {
            key.push(match part.split_once(':') {
                // An object, which no other object's address begins with.
                None => (6, *places.get(&format!("{slide}/{}", lower(part)))?),
                Some((kind, n)) => {
                    let kinds = ["equation", "field", "row", "cell", "column"];
                    let rank = (1..).zip(kinds).find(|(_, k)| *k == kind)?.0;
                    (rank, n.parse().ok()?)
                }
            });
        }
        Some(key)
    };
    let placed: BTreeMap<Vec<(u8, i64)>, String> = deleted
        .into_iter()
        .filter_map(|at| Some((place(&at)?, at)))
        .collect();
    let gone: BTreeSet<String> = placed.values().map(|at| lower(at)).collect();
    let within = |at: &str| {
        let at = lower(at);
        let column = at.split_once("/row:").and_then(|(table, cell)| {
            let n = cell.split_once("/cell:")?.1.split('/').next()?;
            Some(format!("{table}/column:{n}"))
        });
        at.match_indices('/').any(|(i, _)| gone.contains(&at[..i]))
            || column.is_some_and(|c| gone.contains(&c))
    };
    let kept = placed.into_values().filter(|at| !within(at));
    kept.collect()
}

/// changes adds to changed the entry of each object of post that is not in
/// pre or reads otherwise there, and returns those objects as they were and
/// as they are.
#[allow(clippy::type_complexity)]
fn changes(
    pre: &Slide,
    post: &Slide,
    units: &str,
    opt: &Options,
    changed: &mut Vec<RawMessage>,
) -> Result<(Vec<Rc<Object>>, Vec<Rc<Object>>)> {
    let pre_objects = get(&pre.objects);
    let before: BTreeMap<&str, &Rc<Object>> = pre_objects.iter().map(|o| (&*o.id, o)).collect();
    let moved = reordered(pre, post);
    let vo = pptx_view::Options {
        units: units.into(),
        slide: post.name.clone(),
        ..Default::default()
    };
    let (mut was, mut is) = (Vec::new(), Vec::new());
    for o in get(&post.objects) {
        if let Some(b) = before.get(&*o.id) {
            if !moved.contains(&o.id) && reads_same(b, &o, &post.name)? {
                continue;
            }
            was.push(Rc::clone(b));
        }
        changed.push(RawMessage(if opt.changed_ids {
            gostd::json::marshal(&format!("{}/{}", post.name, o.id))?
        } else {
            pptx_view::object_json(&o, &vo)?
        }));
        is.push(o);
    }
    Ok((was, is))
}

/// document_change is the changed entry of the deck itself: its address,
/// document, and the core properties that read otherwise after the plan.
/// None when none does.
fn document_change(in_: &DeckFile, out: &DeckFile, opt: &Options) -> Result<Option<RawMessage>> {
    let (_in, before) = in_.open_read()?;
    let (_out, after) = out.open_read()?;
    let before = before.properties().0;
    let mut now = after.properties().0;
    // The time of the save is every changing plan's, not a change of this one.
    now.retain(|k, v| k != "modified" && before.get(k) != Some(v));
    if now.is_empty() {
        return Ok(None);
    }
    Ok(Some(RawMessage(if opt.changed_ids {
        cli::marshal("document")?
    } else {
        pptx_view::document_entry_json(&now)?
    })))
}

/// objectIDs returns the ids of every object of slide s.
pub(crate) fn object_ids(s: &Slide) -> BTreeSet<String> {
    s.objects.borrow().iter().map(|o| o.id.clone()).collect()
}

/// slideName returns the slide address an operation's slide argument
/// names: slide3 for slide3, slide3.xml or /ppt/slides/slide3.xml.
pub(crate) fn slide_name(arg: &str) -> String {
    short_name(arg)
}

/// Indexed is an open deck with the index (from 1) of each of its slides,
/// by its address in lower case.
type Indexed = (Opened, Rc<Deck>, BTreeMap<String, usize>);

/// indexed opens the deck src and indexes its slides.
fn indexed(src: &DeckFile) -> Result<Indexed> {
    let (open, d) = src.open_read()?;
    let index = d
        .slides
        .iter()
        .enumerate()
        .map(|(i, s)| (lower(&short_name(s)), i + 1))
        .collect();
    Ok((open, d, index))
}

/// slideChanges returns the changed entries of the slides whose index
/// differs between the input and the output, when the plan reordered,
/// added or deleted slides (rulings R1 and A4: slide.reorder, slide.add,
/// slide.duplicate and slide.delete alike), of the slides slide.set_speaker_notes
/// wrote whose notes read differently, and of the slides slide.duplicate
/// or slide.add created, in the output's order, each once: as `pptx read`
/// lists it ({index, slide, part, title, objects, speaker_notes}), or its address
/// with ChangedIDs. Each comes with its address in lower case.
pub(crate) fn slide_changes(
    in_: &DeckFile,
    out: &DeckFile,
    restructured: bool,
    noted: &[String],
    created: &[String],
    opt: &Options,
) -> Result<Vec<(String, RawMessage)>> {
    let mut res = Vec::new();
    if !restructured && noted.is_empty() && created.is_empty() {
        return Ok(res);
    }
    let (_in, din, before) = indexed(in_)?;
    let (_out, d, after) = indexed(out)?;
    let is_new: BTreeSet<String> = created.iter().map(|n| lower(n)).collect();
    let notes_set: BTreeSet<String> = noted.iter().map(|n| lower(n)).collect();
    for (i, part) in d.slides.iter().enumerate() {
        let k = lower(&short_name(part));
        let was = before.get(&k).copied();
        let mut changed = is_new.contains(&k) || was.is_some() && was != after.get(&k).copied();
        if let (false, true, Some(n)) = (changed, notes_set.contains(&k), was) {
            changed = din.notes(&din.slides[n - 1])? != d.notes(part)?;
        }
        if !changed {
            continue;
        }
        let entry = if opt.changed_ids {
            cli::marshal(&short_name(part))?
        } else {
            // A slide the reader cannot read moved: what can be
            // derived is shown, as read leaves the rest out
            // (contract section 10).
            let info = d.info(part).unwrap_or_else(|_| pptx_model::SlideInfo {
                part: part.clone(),
                name: short_name(part),
                unreadable: true,
                ..Default::default()
            });
            pptx_view::slide_entry_json(i as i64 + 1, &info)?
        };
        res.push((k, RawMessage(entry)));
    }
    Ok(res)
}

/// readsSame reports whether an object of the input and the same object
/// of the output read the same (rulings R1, A3): their `read --detail
/// full` entries, in EMU, are equal but for z, the paint position, whose
/// change is judged by reordered instead (an object a plan adds in front
/// shifts every z behind it without changing those objects). A group's
/// member whose parent or box reads differently is therefore changed,
/// though its own bytes are not.
///
/// An object outside any group and not a connector reads only its own
/// bytes and the layout, master and theme parts, which no operation
/// writes, so equal bytes read the same without rendering the entries
/// (on a 1000-object slide, rendering every object's entry twice for an
/// object.set on one doubled apply's bytes). A group member's entry also
/// reads its ancestors (parent, box) and a connector's its glue targets
/// (from_glue reads "#17:3" once s17 is gone): those are always rendered.
/// TestResultMatchesReadCorpus checks the shortcut against the rendered
/// entries.
pub(crate) fn reads_same(pre: &Object, post: &Object, slide: &str) -> Result<bool> {
    let alone = |o: &Object| o.parent.is_empty() && o.conn.borrow().is_none();
    if alone(pre) && alone(post) && pre.kind == post.kind && pre.xml() == post.xml() {
        return Ok(true);
    }
    let o = pptx_view::Options {
        detail: pptx_view::FULL.into(),
        units: "emu".into(),
        slide: slide.into(),
        ..Default::default()
    };
    let entry = |ob: &Object| {
        let mut ob = ob.clone();
        ob.z = 0;
        pptx_view::object_json(&ob, &o)
    };
    Ok(entry(pre)? == entry(post)?)
}

/// reordered returns the objects (present before and after) whose paint
/// order relative to the others changed: those outside a longest run kept
/// in order.
pub(crate) fn reordered(pre: &Slide, post: &Slide) -> BTreeSet<String> {
    let pos: BTreeMap<String, i64> = (0..)
        .zip(pre.objects.borrow().iter())
        .map(|(i, o)| (o.id.clone(), i))
        .collect();
    let (ids, seq): (Vec<String>, Vec<i64>) = post
        .objects
        .borrow()
        .iter()
        .filter_map(|o| Some((o.id.clone(), *pos.get(&o.id)?)))
        .unzip();
    ids.into_iter()
        .zip(lis(&seq))
        .filter(|(_, keep)| !keep)
        .map(|(id, _)| id)
        .collect()
}

/// lis marks the indices of one longest increasing subsequence of seq: of
/// those that end first, the one whose every entry comes earliest before
/// the next.
pub(crate) fn lis(seq: &[i64]) -> Vec<bool> {
    // runs[k] are the indices whose longest run up to them has k+1 entries.
    // Along one of them seq never grows, and their last entries grow with
    // k, so both searches are binary.
    let mut runs: Vec<Vec<usize>> = Vec::new();
    let mut prev = vec![None; seq.len()];
    for (i, &x) in seq.iter().enumerate() {
        let k = runs.partition_point(|r| r.last().is_some_and(|&j| seq[j] < x));
        if let Some(r) = k.checked_sub(1).and_then(|k| runs.get(k)) {
            prev[i] = r.get(r.partition_point(|&j| seq[j] >= x)).copied();
        }
        match runs.get_mut(k) {
            Some(r) => r.push(i),
            None => runs.push(vec![i]),
        }
    }
    let mut out = vec![false; seq.len()];
    let mut best = runs.last().and_then(|r| r.first()).copied();
    while let Some(i) = best {
        out[i] = true;
        best = prev[i];
    }
    out
}

/// changed_hazards returns the hazards of an object of slide s that are
/// checked only on objects a plan changed, so never reported by read.
pub(crate) fn changed_hazards(s: &Slide, o: &Object) -> Vec<Hazard> {
    let edge = o.off_page(s.w, s.h).filter(|(r, _)| *r == "crosses_edge");
    let edge = edge.map(|(reason, detail)| Hazard {
        kind: "off_page".into(),
        reason: reason.into(),
        at: format!("{}/{}", s.name, o.id),
        detail,
        ..Hazard::default()
    });
    let text = inset_hazards(&s.name, o).or_else(|| box_hazard(&s.name, o));
    edge.into_iter().chain(text).collect()
}

/// box_hazard returns the text_overflow hazard of an object that has less
/// room between its insets than its text needs whatever its lines: lower
/// than the smallest font size in it, or, where the text wraps, narrower
/// than a quarter of that size, less than letters take. An object whose
/// text PowerPoint shrinks or turns has none, nor one with a value of these
/// that is not known.
fn box_hazard(slide: &str, o: &Object) -> Option<Hazard> {
    let t = get(&o.text)?;
    let b = o.box_.as_ref()?;
    let size = t.min_size?;
    let vert = t.attrs.get("vert").map_or("horz", |v| v);
    if t.autofit.mode == "shrink" || vert != "horz" {
        return None;
    }
    let [Some(l), Some(tp), Some(r), Some(bt)] = t.insets else {
        return None;
    };
    let pt = |e: f64| e / pptx_model::EMU_PER_POINT as f64;
    let (w, h) = (pt(b.w - l - r), pt(b.h - tp - bt));
    let num = pptx_derive::format_num;
    let detail = if h < size {
        format!(
            "{} pt high inside its insets: lower than a line of {} pt text",
            num(h),
            num(size)
        )
    } else if t.wrap != "none" && w < size / 4.0 {
        format!(
            "{} pt wide inside its insets: narrower than a character of {} pt text",
            num(w),
            num(size)
        )
    } else {
        return None;
    };
    Some(Hazard {
        kind: "text_overflow".into(),
        reason: "box".into(),
        at: format!("{slide}/{}", o.id),
        detail,
        ..Hazard::default()
    })
}

/// insetHazards returns the text_overflow hazard of an object whose text
/// insets leave no room for text: left + right at least the box width, or
/// top + bottom at least its height (both in slide space). It is checked
/// only on objects a plan changed, so it is reported at apply time, never
/// by read; an object whose box or any inset is not derived has none.
pub(crate) fn inset_hazards(slide: &str, o: &Object) -> Option<Hazard> {
    let t = get(&o.text)?;
    let b = o.box_.as_ref()?;
    let [Some(l), Some(tp), Some(r), Some(bt)] = t.insets else {
        return None;
    };
    let pt = |e: f64| pptx_derive::format_num(e / pptx_model::EMU_PER_POINT as f64);
    let mut why = Vec::new();
    if l + r >= b.w {
        why.push(format!(
            "left + right insets {} + {} pt >= width {} pt",
            pt(l),
            pt(r),
            pt(b.w)
        ));
    }
    if tp + bt >= b.h {
        why.push(format!(
            "top + bottom insets {} + {} pt >= height {} pt",
            pt(tp),
            pt(bt),
            pt(b.h)
        ));
    }
    if why.is_empty() {
        return None;
    }
    Some(Hazard {
        kind: "text_overflow".into(),
        reason: "insets".into(),
        at: format!("{slide}/{}", o.id),
        detail: format!("{}: no room for text", why.join("; ")),
        ..Hazard::default()
    })
}

/// stalePictures returns the stale_picture hazards of a plan: the objects,
/// among those present (ids by lower-case slide), whose text the plan
/// changed while the picture that stands for it in programs that cannot show
/// its equations stays as it was. Only the plan knows, so read never reports
/// one.
fn stale_pictures(tx: &pptx_ops::Tx, present: &BTreeMap<String, BTreeSet<String>>) -> Vec<Hazard> {
    let mut out = Vec::new();
    for at in tx.stale_pictures() {
        let (slide, id) = at.split_once('/').unwrap_or((&at, ""));
        if present
            .get(&lower(slide))
            .is_some_and(|ids| ids.contains(id))
        {
            out.push(Hazard {
                kind: "stale_picture".into(),
                detail: "the picture that programs without equation support show instead of the text still shows the text as it was".into(),
                at,
                ..Hazard::default()
            });
        }
    }
    out
}

/// hazards returns the read model's hazards on a slide.
pub(crate) fn hazards(s: &Slide) -> Vec<Hazard> {
    let hazard = |h: &pptx_model::Hazard| Hazard {
        kind: h.kind.clone(),
        at: format!("{}/{}", s.name, h.at),
        new: false,
        reason: h.reason.clone(),
        detail: h.detail.clone(),
    };
    s.hazards.borrow().iter().map(hazard).collect()
}

impl ApplyResult {
    /// JSON writes the result with one key per line, base and units first,
    /// and each changed object and hazard on its own line, like the JSON view.
    pub fn json(&self) -> Result<Vec<u8>> {
        self.result.json(&[plan::Field {
            key: "units".into(),
            value: Rc::new(self.units.clone()),
        }])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gostd::{errorf, fmt::q};

    #[test]
    fn lis_marks_one_longest_run() {
        for (seq, want) in [
            (vec![], vec![]),
            (vec![0, 1, 2], vec![true, true, true]),
            (vec![2, 0, 1], vec![false, true, true]),
            (vec![1, 0], vec![true, false]),
            (vec![3, 1, 2, 0, 4], vec![false, true, true, false, true]),
        ] {
            assert_eq!(lis(&seq), want, "{seq:?}");
        }
    }

    /// lis by comparing every pair of entries.
    fn lis_by_pairs(seq: &[i64]) -> Vec<bool> {
        let (mut length, mut prev) = (vec![1; seq.len()], vec![None; seq.len()]);
        let mut best = None;
        for i in 0..seq.len() {
            for j in 0..i {
                if seq[j] < seq[i] && length[j] + 1 > length[i] {
                    (length[i], prev[i]) = (length[j] + 1, Some(j));
                }
            }
            if best.is_none_or(|b: usize| length[i] > length[b]) {
                best = Some(i);
            }
        }
        let mut out = vec![false; seq.len()];
        while let Some(i) = best {
            out[i] = true;
            best = prev[i];
        }
        out
    }

    /// The same entries as lis_by_pairs, for every sequence of up to six
    /// numbers below six, repeated ones too.
    #[test]
    fn lis_marks_as_by_pairs() {
        let mut seqs = vec![Vec::new()];
        while let Some(seq) = seqs.pop() {
            assert_eq!(lis(&seq), lis_by_pairs(&seq), "{seq:?}");
            if seq.len() < 6 {
                seqs.extend((0..6).map(|x| [seq.as_slice(), &[x]].concat()));
            }
        }
    }

    #[test]
    fn operation_failures_are_classified() {
        let show = |err: gostd::Error| {
            let e = op_error(2, err);
            format!(
                "{} {} {} | {} | {} | {}",
                e.code, e.path, e.message, e.hint, e.detail, e.matches
            )
        };
        let own = cli::err!(cli::CODE_NOT_FOUND, "to", "no slide");
        assert_eq!(
            show(errorf!(wrap gostd::Error::from(own.clone()); "x")),
            "not_found ops[2].to no slide |  |  | 0"
        );
        let many = pptx_ops_text::ManyError {
            find: "a".into(),
            matches: 3,
        };
        assert!(show(gostd::Error::of(many)).starts_with("ambiguous ops[2].select "));
        let rng = |field: &str, msg: &str| {
            show(gostd::Error::of(pptx_ops_text::RangeError {
                field: field.into(),
                para: 0,
                msg: msg.into(),
            }))
        };
        assert_eq!(
            rng("", "size 0"),
            "invalid_operation ops[2].html html: size 0 |  |  | 0"
        );
        assert_eq!(
            rng("geom", "geom is bad"),
            "invalid_operation ops[2].geom geom is bad |  |  | 0"
        );
        let e = pptx_ops_edit::err_no_object();
        assert_eq!(
            show(errorf!(wrap e; "{}", q("s9"))),
            "not_found ops[2] \"s9\" | addresses are as `documentdriver pptx read` shows them, such as slide3/s17 |  | 0"
        );
        assert_eq!(
            show(gostd::errors::new("odd")),
            "operation_failed ops[2] odd |  |  | 0"
        );
    }

    #[test]
    fn a_deck_file_is_opened_when_it_is_read() {
        // A result that shows no slide reads neither file.
        let gone = DeckFile::new("/nonexistent/deck.pptx");
        assert!(gone.open_read().is_err() && gone.read_slide("slide1").is_err());
        let path = crate::deck_test::slides();
        let deck = DeckFile::new(&path);
        assert!(deck.open.get().is_none());
        assert_eq!(deck.read_slide("slide2").unwrap().name, "slide2");
        assert!(deck.open.get().is_some());
    }

    #[test]
    fn insets_that_leave_no_room_are_a_hazard() {
        let o = |insets| {
            let mut o = Object::default();
            o.id = "s4".into();
            o.box_ = Some(Rc::new(geom::GeomBox {
                w: 1_270_000.0,
                h: 254_000.0,
                ..Default::default()
            }));
            o.text = RefCell::new(Some(Rc::new(pptx_model::Text {
                insets,
                ..Default::default()
            })));
            o
        };
        assert!(
            inset_hazards(
                "slide1",
                &o([Some(91440.0), Some(45720.0), Some(91440.0), Some(45720.0)])
            )
            .is_none()
        );
        assert!(inset_hazards("slide1", &o([Some(9e9), None, Some(9e9), Some(9e9)])).is_none());
        let h = inset_hazards(
            "slide1",
            &o([
                Some(635_000.0),
                Some(127_000.0),
                Some(635_000.0),
                Some(127_000.0),
            ]),
        )
        .unwrap();
        assert_eq!(
            (h.kind.as_str(), h.reason.as_str(), h.at.as_str(), h.new),
            ("text_overflow", "insets", "slide1/s4", false)
        );
        assert_eq!(
            h.detail,
            "left + right insets 50 + 50 pt >= width 100 pt; top + bottom insets 10 + 10 pt >= height 20 pt: \
             no room for text"
        );
    }
}
