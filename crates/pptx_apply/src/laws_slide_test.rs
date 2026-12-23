//! The slide order and slide delete laws, and what the slide suites
//! (laws_slide_add_test.rs, laws_slide_duplicate_test.rs,
//! laws_notes_test.rs) share. slide.reorder is a harness suite: a slide's
//! value is its place in the slide list. The operations that add or remove
//! parts, which the harness does not model, are checked by laws of their
//! own over the whole package (Pkg).
use crate::deck_test::{all, slides, slides_chart, slides_folded};
use crate::laws_test::*;
use crate::*;
use gostd::Result;
use laws::{Suite, Target, TempDir, private};
use pptx_model::Deck;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// refused reports whether e is a refusal the slide operations document:
/// operation_failed or unreadable_target.
pub(crate) fn refused(e: &gostd::Error) -> bool {
    e.with_as(|e: &cli::Error| {
        [cli::CODE_OPERATION_FAILED, cli::CODE_UNREADABLE_TARGET].contains(&&*e.code)
    })
    .unwrap_or(false)
}

/// refusal_kind names a refusal for the counts: its code and the start of
/// its message, without the number of a slide.
fn refusal_kind(e: &gostd::Error) -> String {
    let (code, message) = e
        .with_as(|e: &cli::Error| (e.code.clone(), e.message.clone()))
        .unwrap_or_default();
    let mut words = message
        .split([';', '('])
        .next()
        .unwrap_or_default()
        .trim()
        .split("slide");
    let mut kind = format!("{code}: {}", words.next().unwrap_or_default());
    for w in words {
        let rest = w.trim_start_matches(|c: char| c.is_ascii_digit());
        kind += if rest.len() < w.len() {
            "slideN"
        } else {
            "slide"
        };
        kind += rest;
    }
    kind
}

/// apply_fixed is apply_plan with a fixed source of ids, so that two runs
/// of a plan write the same creation ids.
pub(crate) fn apply_fixed(src: &str, dst: &str, ops: &[String]) -> Result<()> {
    let ops = compile(ops)?;
    let ids = ids::fixed(7, gostd::time::date(2000, 1, 1, 0, 0, 0, 0));
    let tx = pptx_ops::begin(src, &[pptx_ops::with_ids(ids)])?;
    let run = ops.into_iter().try_for_each(|mut op| tx.run(&mut *op));
    let done = run.and_then(|()| {
        if src == dst {
            tx.commit()
        } else {
            tx.commit_to(dst)
        }
    });
    tx.rollback();
    done
}

/// Pkg is a deck with every part and relationship read, for laws over a
/// whole package. Parts are known by their part key.
pub(crate) struct Pkg {
    pub(crate) p: Opened,
    pub(crate) deck: Rc<Deck>,
    /// parts are the name and bytes of every part that reads.
    pub(crate) parts: BTreeMap<String, (String, Vec<u8>)>,
    /// bad are the parts that do not read: a member whose stored checksum
    /// is wrong, which an operation copies through as it is.
    pub(crate) bad: BTreeSet<String>,
    /// rels are the internal relationships of each source part, as id and
    /// target.
    pub(crate) rels: BTreeMap<String, BTreeMap<String, String>>,
}

/// source_of is the part whose relationships the part name holds, None for
/// a part that is no relationships part.
fn source_of(name: &str) -> Option<String> {
    let (dir, file) = name.strip_suffix(".rels")?.rsplit_once("/_rels/")?;
    (!file.contains('/')).then(|| format!("{dir}/{file}"))
}

/// rels_of are the internal relationships of source, as id and target.
/// Those that cannot be read, before and after a plan alike, are no law's.
fn rels_of(p: &opc::Package, source: &str) -> Option<BTreeMap<String, String>> {
    let rels = p.rels(source).ok()?;
    let internal = rels.all().into_iter().filter(|r| !r.external());
    Some(
        internal
            .filter_map(|r| Some((r.id.clone(), opc::part_key(&rels.target_part(&r).ok()?))))
            .collect(),
    )
}

impl Pkg {
    /// open reads the deck at path.
    pub(crate) fn open(path: &str) -> Result<Pkg> {
        let (p, deck) = open_read(path)?;
        let (mut parts, mut bad, mut rels) = (BTreeMap::new(), BTreeSet::new(), BTreeMap::new());
        for name in p.0.names() {
            let key = opc::part_key(&name);
            if let Some(source) = source_of(&name) {
                rels.extend(rels_of(&p.0, &source).map(|r| (opc::part_key(&source), r)));
            }
            match p.0.part(&name)?.bytes() {
                Ok(b) => drop(parts.insert(key, (name, b))),
                Err(_) => drop(bad.insert(key)),
            }
        }
        Ok(Pkg {
            p,
            deck,
            parts,
            bad,
            rels,
        })
    }

    /// slides are the slides' addresses in presentation order.
    pub(crate) fn slides(&self) -> Vec<String> {
        self.deck.slides.iter().map(|s| short_name_of(s)).collect()
    }

    /// unread are the slides the read model cannot read, with the reason.
    pub(crate) fn unread(&self) -> BTreeMap<String, String> {
        let why = |s: &String| {
            self.deck
                .read_slide(s)
                .err()
                .map(|e| (s.clone(), e.to_string()))
        };
        self.deck.slides.iter().filter_map(why).collect()
    }

    /// has reports whether the package has the part with a key.
    pub(crate) fn has(&self, key: &str) -> bool {
        self.parts.contains_key(key) || self.bad.contains(key)
    }

    /// keys are the keys of every part.
    pub(crate) fn keys(&self) -> impl Iterator<Item = &String> {
        self.parts.keys().chain(&self.bad)
    }

    /// bytes are the bytes of a part that reads, none for another.
    pub(crate) fn bytes(&self, name: &str) -> &[u8] {
        self.parts.get(&opc::part_key(name)).map_or(&[], |(_, b)| b)
    }

    /// rels_from are the internal relationships of a part.
    pub(crate) fn rels_from(&self, name: &str) -> BTreeMap<String, String> {
        self.rels
            .get(&opc::part_key(name))
            .cloned()
            .unwrap_or_default()
    }

    /// reach are the parts reached from source without passing through the
    /// part with the key without ("" for none), and whether every
    /// relationship on the way could be read.
    pub(crate) fn reach(&self, source: &str, without: &str) -> (BTreeSet<String>, bool) {
        let (parts, complete) = self.p.0.reach(
            source,
            Some(&mut |n: &str| opc::part_key(n) == without),
            None,
        );
        (parts.into_keys().collect(), complete)
    }

    /// dangling are the internal relationships to a part the package does
    /// not have, as source, id and target.
    pub(crate) fn dangling(&self) -> BTreeSet<(&str, &str, &str)> {
        let all = self
            .rels
            .iter()
            .flat_map(|(s, m)| m.iter().map(move |(id, to)| (&**s, &**id, &**to)));
        all.filter(|(_, _, to)| !self.has(to)).collect()
    }

    /// targeted are the parts some relationship refers to.
    fn targeted(&self) -> BTreeSet<&String> {
        self.rels.values().flat_map(|m| m.values()).collect()
    }

    /// index_parts are the parts that list the slides: the presentation
    /// part, its relationships and the content types.
    pub(crate) fn index_parts(&self) -> Vec<String> {
        let pres = &self.deck.pres_part;
        [&**pres, &opc::rels_name(pres), opc::CONTENT_TYPES_NAME]
            .map(opc::part_key)
            .to_vec()
    }
}

/// untargeted are the failures of the untargeted law for a plan that only
/// adds parts to a, giving b: every part is still there, and all but may
/// byte for byte the same.
pub(crate) fn untargeted(a: &Pkg, b: &Pkg, may: &[String]) -> Vec<String> {
    let broken = |(k, x): (&String, &(String, Vec<u8>))| match b.parts.get(k) {
        Some(y) if x == y || x.0 == y.0 && may.contains(k) => None,
        Some(_) => Some(format!("untargeted part {k} changed")),
        None => Some(format!("part {k} is gone")),
    };
    let mut errs: Vec<String> = a.parts.iter().filter_map(broken).collect();
    if a.bad != b.bad {
        errs.push(format!("unreadable parts {:?}, before {:?}", b.bad, a.bad));
    }
    errs
}

/// one_more fails unless the presentation of b has every relationship of
/// a's and one more.
pub(crate) fn one_more(a: &Pkg, b: &Pkg) -> Option<String> {
    let (x, y) = (
        a.rels_from(&a.deck.pres_part),
        b.rels_from(&a.deck.pres_part),
    );
    let kept = x.iter().all(|(id, to)| y.get(id) == Some(to));
    (!kept || y.len() != x.len() + 1)
        .then(|| format!("the presentation's relationships {x:?} became {y:?}"))
}

/// new_dangling are the relationships of b to a missing part that a did not
/// have.
pub(crate) fn new_dangling(a: &Pkg, b: &Pkg) -> Vec<String> {
    b.dangling()
        .difference(&a.dangling())
        .map(|d| format!("a relationship targets a missing part: {d:?}"))
        .collect()
}

/// holds fails with every broken law of errs.
pub(crate) fn holds(what: &str, errs: &[String]) {
    assert!(errs.is_empty(), "{what}:\n{}", errs.join("\n"));
}

/// applied is what op alone makes of the deck at path, None when it is
/// refused, which is counted under the suite's name.
pub(crate) fn applied(path: &str, op: &str, suite: &str, c: &mut Counts) -> Option<Pkg> {
    let dir = TempDir::new();
    let dst = dir.file("out.pptx");
    match apply_fixed(path, &dst, &[op.to_string()]) {
        Ok(()) => Some(Pkg::open(&dst).unwrap_or_else(|e| panic!("{op}: the output: {e}"))),
        Err(e) if refused(&e) => {
            c.add(format!("{suite} refused {}", refusal_kind(&e)), 1);
            None
        }
        Err(e) => panic!("{op}: {e}"),
    }
}

/// check_atomic checks that a plan of op and a failing operation, and op
/// alone under a fault at each save stage, leave the deck at path, alone in
/// its directory, as it was. It returns the number of plans checked.
pub(crate) fn check_atomic(path: &str, op: &str) -> usize {
    let before = laws::snapshot(path);
    let op = op.to_string();
    assert!(
        apply_plan(path, path, &[op.clone(), failing()]).is_err(),
        "a plan failing after {op} succeeded"
    );
    before
        .same(path)
        .unwrap_or_else(|e| panic!("a plan failing after {op}: {e}"));
    let stages = [
        opc::STAGE_CREATE,
        opc::STAGE_WRITE,
        opc::STAGE_SYNC,
        opc::STAGE_RENAME,
    ];
    for stage in stages {
        let fault = move |st: &str, _: &str| {
            if st == stage {
                Err(gostd::errorf!("injected at {st}"))
            } else {
                Ok(())
            }
        };
        let restore = opc::set_fault_hook_for(path, Rc::new(fault));
        let res = apply_plan(path, path, std::slice::from_ref(&op));
        restore();
        assert!(res.is_err(), "{op}: a fault at {stage} was not reported");
        before
            .same(path)
            .unwrap_or_else(|e| panic!("{op}: fault at {stage}: {e}"));
    }
    1 + stages.len()
}

/// sequenced checks that [a, b] on the deck at path equals [a] then [b],
/// part for part, and returns what they make; None when both ways refuse b.
pub(crate) fn sequenced(path: &str, a: &str, b: &str) -> Option<Pkg> {
    let dir = TempDir::new();
    let (one, two) = (dir.file("one.pptx"), dir.file("two.pptx"));
    let [a, b] = [a, b].map(String::from);
    apply_fixed(path, &two, std::slice::from_ref(&a))
        .unwrap_or_else(|e| panic!("sequencing: {a}: {e}"));
    let both = apply_fixed(path, &one, &[a.clone(), b.clone()]);
    let then = apply_fixed(&two, &two, std::slice::from_ref(&b));
    match (both, then) {
        (Ok(()), Ok(())) => {}
        (Err(x), Err(y)) if refused(&x) && refused(&y) => return None,
        (x, y) => panic!("sequencing {a}, {b}: {:?} / {:?}", x.err(), y.err()),
    }
    let [x, y] = [one, two].map(|path| Pkg::open(&path).unwrap());
    let differ: Vec<_> = x
        .keys()
        .chain(y.keys())
        .filter(|k| x.parts.get(*k) != y.parts.get(*k) || !x.has(k) || !y.has(k))
        .collect();
    assert!(
        differ.is_empty(),
        "sequencing {a}, {b}: [a, b] and [a] then [b] differ in {differ:?}"
    );
    Some(x)
}

/// order_suite is the slide order suite: a slide's place in the slide list,
/// "after slide2" (or "before slide2" for the first slide), written by
/// slide.reorder. vary needs the deck's slides, which the first read keeps:
/// a reorder never changes the set of slides, and every varied value is
/// applied to the deck as first read.
fn order_suite(budget: usize) -> Suite<'static, String, String> {
    let first: Rc<RefCell<Vec<String>>> = Rc::default();
    let keep = first.clone();
    Suite {
        name: "slide order".into(),
        read: Box::new(move |path| {
            let (_p, deck) = open_read(path)?;
            let slides: Vec<String> = deck.slides.iter().map(|s| short_name_of(s)).collect();
            if keep.borrow().is_empty() {
                *keep.borrow_mut() = slides.clone();
            }
            let place = |i: usize| {
                if i > 0 {
                    format!("after {}", slides[i - 1])
                } else {
                    format!("before {}", slides[1])
                }
            };
            let target = |s: &String| Target {
                part: deck.pres_part.clone(),
                addr: s.clone(),
            };
            // One slide alone has no place to give.
            let placed = slides.iter().enumerate().filter(|_| slides.len() > 1);
            Ok(placed.map(|(i, s)| (target(s), place(i))).collect())
        }),
        show: Box::new(String::clone),
        set: Box::new(|t, v| {
            let (position, to) = v.split_once(' ').unwrap();
            op(
                "slide.reorder",
                &t.addr,
                &[("to", to.into()), ("position", position.into())],
            )
        }),
        // The candidates read back as set: after any slide but itself and
        // its predecessor, or, when it is not first, before the first.
        vary: Box::new(move |rng, t, cur| {
            let first = first.borrow();
            let mut to: Vec<String> = first
                .iter()
                .filter(|s| **s != t.addr)
                .map(|s| format!("after {s}"))
                .filter(|v| v != cur)
                .collect();
            if !cur.starts_with("before ") {
                to.push(format!("before {}", first[0]));
            }
            to.swap_remove(rng.int_n(to.len() as i64) as usize)
        }),
        apply: Box::new(apply_plan),
        refused: Box::new(refused),
        units: pptx_ops_edit::units(),
        owns: Box::new(|_, _| false),
        fail: Box::new(failing),
        undo: None,
        sticky: None,
        budget,
    }
}

/// delete_op is the slide.delete of a slide.
pub(crate) fn delete_op(slide: &str) -> String {
    op("slide.delete", slide, &[])
}

/// lost_only fails unless a relationships part of b, that of source, lost
/// relationships to the part gone and nothing else.
fn lost_only(a: &Pkg, b: &Pkg, source: &str, gone: &str) -> Option<String> {
    let (x, y) = (a.rels_from(source), b.rels_from(source));
    let lost = x.iter().any(|(id, to)| !y.contains_key(id) && to != gone);
    (lost || y.len() >= x.len())
        .then(|| format!("the relationships of {source}, {x:?}, became {y:?}"))
}

/// unfolded is a view properties part without the entries of folded slides
/// that one of its relationships, id to target, leads to the slide part key.
fn unfolded(view: &[u8], rels: Option<&BTreeMap<String, String>>, key: &str) -> Vec<u8> {
    let mut view = String::from_utf8_lossy(view).into_owned();
    for (id, _) in rels.into_iter().flatten().filter(|(_, to)| *to == key) {
        view = view.replace(&format!(r#"<p:sld r:id="{id}" collapse="1"/>"#), "");
    }
    view.into_bytes()
}

/// delete_laws are the broken laws of the slide.delete of slide s that made
/// b of a:
///
///   - read after write: the slide list is a's without s, in order, and
///     every slide left reads;
///   - untargeted: every part in both is byte for byte the same, except the
///     index parts, relationships parts that lost only relationships to s,
///     and a view properties part that lost only the entries of s folded in
///     outline view;
///   - no over-deletion: every part a reaches without passing through s is
///     still there;
///   - no under-deletion: no part survives that a relationship referred to
///     in a and none does in b, nor one only s reached that nothing refers
///     to;
///   - no new dangling relationship.
fn delete_laws(a: &Pkg, b: &Pkg, s: &str) -> Vec<String> {
    let mut errs = new_dangling(a, b);
    let left: Vec<String> = a.slides().into_iter().filter(|x| x != s).collect();
    if b.slides() != left || !b.unread().is_empty() {
        errs.push(format!(
            "slides {:?}, want {left:?}; unreadable: {:?}",
            b.slides(),
            b.unread()
        ));
    }
    let part = a.deck.resolve_slide(s).unwrap();
    let key = opc::part_key(&part);
    let (alive, complete) = a.reach("/", &key);
    let may = a.index_parts();
    errs.extend(
        a.keys()
            .filter(|k| alive.contains(*k) && !b.has(k))
            .map(|k| format!("part {k}, reached without {s}, is gone")),
    );
    for (k, x) in &a.parts {
        let Some(y) = b.parts.get(k).filter(|y| *y != x && !may.contains(k)) else {
            continue;
        };
        match source_of(&x.0).filter(|_| x.0 == y.0) {
            Some(source) => errs.extend(lost_only(a, b, &source, &key)),
            None if y.1 == unfolded(&x.1, a.rels.get(k), &key) => {}
            None => errs.push(format!("untargeted part {k} changed")),
        }
    }
    let (before, after) = (a.targeted(), b.targeted());
    let mine: BTreeSet<String> = if complete {
        &a.reach(&part, "").0 - &alive
    } else {
        BTreeSet::new()
    };
    let orphan = |k: &&String| !after.contains(k) && (before.contains(k) || mine.contains(*k));
    errs.extend(
        b.keys()
            .filter(orphan)
            .map(|k| format!("part {k} survived with nothing referring to it")),
    );
    errs.extend(
        b.bad
            .difference(&a.bad)
            .map(|k| format!("part {k} does not read in the output")),
    );
    errs
}

/// ends are the first and the last of the slides.
pub(crate) fn ends(slides: &[String]) -> Vec<String> {
    let last = slides.last().filter(|_| slides.len() > 1);
    slides.first().into_iter().chain(last).cloned().collect()
}

/// thorough reports whether a budget is a fixture's, under which every
/// target is tried, and not the corpus's 3 plans a deck.
pub(crate) fn thorough(budget: usize) -> bool {
    budget > 3
}

/// delete_deck runs the slide.delete laws on the deck at src: its first and
/// its last slide, one plan each, and with second its second slide too.
fn delete_deck(src: &str, second: bool, c: &mut Counts) {
    let doc = private(src);
    let Ok(before) = Pkg::open(&doc.path) else {
        return c.add("slide.delete unreadable", 1);
    };
    let slides = before.slides();
    let mut targets = ends(&slides);
    if second && slides.len() > 2 {
        targets.insert(1, slides[1].clone());
    }
    let mut done = Vec::new();
    for s in targets {
        let Some(after) = applied(&doc.path, &delete_op(&s), "slide.delete", c) else {
            continue;
        };
        holds(
            &format!("{src}: delete {s}"),
            &delete_laws(&before, &after, &s),
        );
        c.add("slide.delete ok", 1);
        done.push(delete_op(&s));
    }
    if let Some(op) = done.first() {
        c.add("slide.delete atomic", check_atomic(&doc.path, op));
    }
    if let [a, b, ..] = &done[..]
        && slides.len() > 2
        && sequenced(&doc.path, a, b).is_some()
    {
        c.add("slide.delete sequenced", 1);
    }
}

/// deck runs the slide order and slide delete laws on the deck at path.
pub(crate) fn deck(path: &str, budget: usize) -> Counts {
    let mut c = Counts::default();
    c.report(
        "slide order",
        order_suite(budget).check(path, path.len() as u64),
    );
    delete_deck(path, thorough(budget), &mut c);
    c
}

/// slide_fixtures are the decks the slide laws run on: the committed
/// fixtures, the four-slide deck and its variants with a chart and with
/// slides folded in outline view.
pub(crate) fn slide_fixtures() -> Vec<String> {
    all()
        .into_iter()
        .map(|(_, path)| path)
        .chain([slides(), slides_chart(), slides_folded()])
        .collect()
}

/// The slide order and slide delete laws on the slide fixtures.
#[test]
fn slide_laws() {
    let mut c = Counts::default();
    slide_fixtures()
        .iter()
        .for_each(|path| c.merge(deck(path, 1000)));
    c.want(&[
        "slide order identity_plans",
        "slide order inverse_ok",
        "slide order atomic_stages",
        "slide order sequence_pairs",
    ]);
    c.want(&[
        "slide.delete ok",
        "slide.delete atomic",
        "slide.delete sequenced",
    ]);
}

/// Slides folded in outline view are deleted, one by one until none is
/// left in the view properties part, whose list stays.
#[test]
fn folded_slides_deleted() {
    const VIEW: &str = "/ppt/viewprops.xml";
    let path = slides_folded();
    let before = Pkg::open(&path).unwrap();
    let mut want = String::from_utf8(before.parts[VIEW].1.clone()).unwrap();
    for (slide, id) in [("slide3", "rId3"), ("slide1", "rId1"), ("slide2", "rId2")] {
        apply_fixed(&path, &path, &[delete_op(slide)]).unwrap();
        let after = Pkg::open(&path).unwrap();
        let entry = format!(r#"<p:sld r:id="{id}" collapse="1"/>"#);
        assert!(want.contains(&entry));
        want = want.replace(&entry, "");
        assert_eq!(String::from_utf8_lossy(&after.parts[VIEW].1), want);
        assert!(!after.rels[VIEW].contains_key(id), "{slide}");
    }
    assert!(want.contains("<p:sldLst></p:sldLst>"));
}
