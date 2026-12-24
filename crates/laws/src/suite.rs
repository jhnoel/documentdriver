//! The five laws of a property or operation.
use crate::*;
use gostd::rand::Rand;
use gostd::{Error, Result};
use ooxml_tree::Node;
use plan::Units;
use std::cell::Cell;
use std::rc::Rc;

/// Target is one thing a law writes: the part that holds it and the
/// format's address for it (slide1#17).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    /// part is the name of the part.
    pub part: String,
    /// addr is the address in it.
    pub addr: String,
}

/// Suite is one law suite: a property (or operation) of a format, as table
/// entry. V is the type of a target's value; O is one of the format's
/// operations, opaque to the harness.
#[allow(clippy::type_complexity)]
pub struct Suite<'a, V, O> {
    /// name names the suite in failures.
    pub name: String,
    /// read returns every target of the document at path the suite may
    /// write, in document order, with its value as the format's views show
    /// it.
    pub read: Box<dyn Fn(&str) -> Result<Vec<(Target, V)>> + 'a>,
    /// show formats a value; two values that show the same are equal.
    pub show: Box<dyn Fn(&V) -> String + 'a>,
    /// set returns the operation that sets a target to a value.
    pub set: Box<dyn Fn(&Target, &V) -> O + 'a>,
    /// vary returns a value near the current one, different from it, for
    /// the inverse law.
    pub vary: Box<dyn Fn(&mut Rand, &Target, &V) -> V + 'a>,
    /// apply applies operations as one plan to the document at src,
    /// writing dst (in place when dst is src): (src, dst, ops).
    pub apply: Box<dyn Fn(&str, &str, &[O]) -> Result<()> + 'a>,
    /// refused reports whether an error is a refusal the format documents
    /// (a value it cannot store so that it reads back), which the inverse
    /// and sequencing laws count instead of failing.
    pub refused: Box<dyn Fn(&Error) -> bool + 'a>,
    /// units divides parts into the units whose own bytes the untargeted
    /// law compares (the verifier's).
    pub units: Rc<dyn Units>,
    /// owns reports whether a unit of the target's part belongs to the
    /// target, so that its own bytes may change.
    pub owns: Box<dyn Fn(&Target, Node) -> bool + 'a>,
    /// fail returns an operation that fails when applied.
    pub fail: Box<dyn Fn() -> O + 'a>,
    /// undo, when set, returns an operation on a target and its exact
    /// inverse (a move by d and by -d).
    pub undo: Option<Box<dyn Fn(&mut Rand, &Target) -> (O, O) + 'a>>,
    /// sticky, when set, reports targets whose undo pair restores what is
    /// shown but not the bytes (a placeholder that gains a transform of its
    /// own on its first move).
    pub sticky: Option<Box<dyn Fn(&Target, &V) -> bool + 'a>>,
    /// budget bounds the file-writing plans per document of the inverse,
    /// untargeted and sequencing laws (0: no bound).
    pub budget: usize,
}

/// Report counts what check exercised.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// unreadable counts documents read refused.
    pub unreadable: usize,
    /// targets counts the targets read.
    pub targets: usize,
    /// identity_plans counts identity plans that applied.
    pub identity_plans: usize,
    /// inverse_ok counts varied values that read back.
    pub inverse_ok: usize,
    /// inverse_refused counts varied values refused.
    pub inverse_refused: usize,
    /// atomic_plans counts plans failed at an operation.
    pub atomic_plans: usize,
    /// atomic_stages counts plans failed at a save stage.
    pub atomic_stages: usize,
    /// undo_plans counts undo pairs applied.
    pub undo_plans: usize,
    /// undo_sticky counts those on sticky targets.
    pub undo_sticky: usize,
    /// undo_refused counts undo pairs refused.
    pub undo_refused: usize,
    /// sequence_pairs counts the pairs compared with one plan.
    pub sequence_pairs: usize,
}

/// STAGES are the save stages before the rename, where a fault must leave
/// the file untouched.
const STAGES: [&str; 6] = [
    opc::STAGE_CREATE,
    opc::STAGE_WRITE,
    opc::STAGE_CHMOD,
    opc::STAGE_SYNC,
    opc::STAGE_CLOSE,
    opc::STAGE_RENAME,
];

/// Run is one check: its failures and what it exercised.
struct Run {
    name: String,
    errs: Vec<String>,
    rep: Report,
}

impl Run {
    /// fail records a broken law.
    fn fail(&mut self, text: impl std::fmt::Display) {
        self.errs.push(format!("{}: {text}", self.name));
    }

    /// want records res's failure, if any, under what.
    fn want(&mut self, what: impl std::fmt::Display, res: std::result::Result<(), String>) {
        if let Err(e) = res {
            self.fail(format!("{what}: {e}"));
        }
    }
}

impl<V: Clone, O: Clone> Suite<'_, V, O> {
    /// check runs the five laws on a private copy of the document at src
    /// and returns what it exercised. seed seeds the random values.
    pub fn check(&self, src: &str, seed: u64) -> Report {
        let (rep, errs) = self.run(src, seed);
        assert!(errs.is_empty(), "{src}:\n{}", errs.join("\n"));
        rep
    }

    /// run is check, returning the broken laws.
    pub fn run(&self, src: &str, seed: u64) -> (Report, Vec<String>) {
        let mut r = Run {
            name: self.name.clone(),
            errs: Vec::new(),
            rep: Report::default(),
        };
        let doc = private(src);
        let Ok(vals) = (self.read)(&doc.path) else {
            r.rep.unreadable = 1;
            return (r.rep, r.errs);
        };
        r.rep.targets = vals.len();
        let mut rng = Rand::new_pcg(seed, 7);
        self.identity(&doc.path, &vals, &mut r);
        let accepted = self.inverse(&doc.path, &vals, &mut rng, &mut r);
        self.atomicity(src, &accepted, &mut r);
        self.undo_pairs(&doc.path, &vals, &mut rng, &mut r);
        self.sequencing(&doc.path, &accepted, &mut r);
        (r.rep, r.errs)
    }

    /// within reports whether the nth plan is in the budget.
    fn within(&self, n: usize) -> bool {
        self.budget == 0 || n < self.budget
    }

    /// identity writes every target back as read, in one plan.
    fn identity(&self, path: &str, vals: &[(Target, V)], r: &mut Run) {
        if vals.is_empty() {
            return;
        }
        let ops: Vec<O> = vals.iter().map(|(t, v)| (self.set)(t, v)).collect();
        let before = snapshot(path);
        if let Err(e) = (self.apply)(path, path, &ops) {
            return r.fail(format!("identity plan: {e}"));
        }
        r.rep.identity_plans += 1;
        r.want("identity plan", before.same(path));
    }

    /// inverse sets a varied value on targets one plan each (up to the
    /// budget), checks that it reads back and that nothing untargeted
    /// changed, and returns the changes that were accepted.
    fn inverse(
        &self,
        path: &str,
        vals: &[(Target, V)],
        rng: &mut Rand,
        r: &mut Run,
    ) -> Vec<(Target, V)> {
        let mut accepted = Vec::new();
        for (_, k) in rng
            .perm(vals.len())
            .into_iter()
            .enumerate()
            .take_while(|(n, _)| self.within(*n))
        {
            let (t, cur) = &vals[k];
            let want = (self.vary)(rng, t, cur);
            let dir = TempDir::new();
            let dst = dir.file(&format!("out{}", ext(path)));
            match (self.apply)(path, &dst, &[(self.set)(t, &want)]) {
                Err(e) if (self.refused)(&e) => {
                    r.rep.inverse_refused += 1;
                    continue;
                }
                Err(e) => {
                    r.fail(format!("{}: set {}: {e}", t.addr, (self.show)(&want)));
                    continue;
                }
                Ok(()) => {}
            }
            let after = match (self.read)(&dst) {
                Ok(after) => after,
                Err(e) => {
                    r.fail(format!("{}: reading the output: {e}", t.addr));
                    continue;
                }
            };
            match find(&after, t) {
                None => r.fail(format!("{}: target gone after a set", t.addr)),
                Some(got) if (self.show)(got) != (self.show)(&want) => {
                    r.fail(format!(
                        "{}: set {}, reads back {}",
                        t.addr,
                        (self.show)(&want),
                        (self.show)(got)
                    ));
                }
                Some(_) => {
                    r.rep.inverse_ok += 1;
                    // Only a change that wrote something can make the
                    // atomicity and sequencing plans write (a varied value
                    // can store as the bytes already there, after rounding).
                    if same_parts(path, &dst, "").is_err() {
                        accepted.push((t.clone(), want));
                    }
                }
            }
            r.want(
                &t.addr,
                untargeted(path, &dst, &t.part, &*self.units, &|e| (self.owns)(t, e)),
            );
        }
        accepted
    }

    /// atomic_plan is the plan the atomicity law fails: up to five accepted
    /// changes, when they apply together (changes accepted one by one can
    /// conflict: a group's new box under which a child's new box is no
    /// longer expressible), else the first alone.
    fn atomic_plan(&self, src: &str, accepted: &[(Target, V)]) -> Vec<O> {
        let mut ops: Vec<O> = accepted
            .iter()
            .take(5)
            .map(|(t, v)| (self.set)(t, v))
            .collect();
        let dir = TempDir::new();
        if ops.len() > 1
            && (self.apply)(src, &dir.file(&format!("together{}", ext(src))), &ops).is_err()
        {
            ops.truncate(1);
        }
        ops
    }

    /// atomicity fails a writing plan at each operation and at each save
    /// stage, each on its own private copy.
    fn atomicity(&self, src: &str, accepted: &[(Target, V)], r: &mut Run) {
        if accepted.is_empty() {
            return;
        }
        let plan = self.atomic_plan(src, accepted);
        for k in 0..=plan.len() {
            let doc = private(src);
            let mut failing = plan.clone();
            failing.insert(k, (self.fail)());
            let before = snapshot(&doc.path);
            if (self.apply)(&doc.path, &doc.path, &failing).is_ok() {
                r.fail(format!("a plan failing at operation {k} succeeded"));
            }
            r.want(
                format!("a plan failing at operation {k}"),
                before.same(&doc.path),
            );
            r.rep.atomic_plans += 1;
        }
        for stage in STAGES {
            for nth in [1, 2] {
                let doc = private(src);
                let before = snapshot(&doc.path);
                let (res, seen) = self.faulted(&doc.path, &plan, stage, nth);
                if seen < nth {
                    continue;
                }
                r.rep.atomic_stages += 1;
                if res.is_ok() {
                    r.fail(format!("commit succeeded with a fault at {stage} #{nth}"));
                }
                r.want(format!("fault at {stage} #{nth}"), before.same(&doc.path));
            }
        }
        let doc = private(src);
        let before = snapshot(&doc.path);
        if let (Err(e), _) = self.faulted(&doc.path, &plan, opc::STAGE_DIR_SYNC, 0) {
            r.fail(format!("commit reported {e} after the rename"));
        }
        if before.same(&doc.path).is_ok() {
            r.fail("the plan wrote nothing");
        }
        match entries(&doc.path) {
            Ok(1) => {}
            n => r.fail(format!(
                "after a fault past the rename the directory holds {n:?} entries"
            )),
        }
    }

    /// faulted applies ops in place at path with a fault at the nth time
    /// the save reaches stage (0: every time); it returns the result and
    /// how often the stage was reached.
    fn faulted(&self, path: &str, ops: &[O], stage: &str, nth: usize) -> (Result<()>, usize) {
        let seen = Rc::new(Cell::new(0));
        let (count, at) = (seen.clone(), stage.to_string());
        let restore = opc::set_fault_hook_for(
            path,
            Rc::new(move |st: &str, _: &str| {
                if st == at {
                    count.set(count.get() + 1);
                    if nth == 0 || count.get() == nth {
                        return Err(gostd::errorf!("injected at {}", st));
                    }
                }
                Ok(())
            }),
        );
        let res = (self.apply)(path, path, ops);
        restore();
        (res, seen.get())
    }

    /// undo_pairs checks that an operation and its inverse in one plan
    /// write nothing.
    fn undo_pairs(&self, path: &str, vals: &[(Target, V)], rng: &mut Rand, r: &mut Run) {
        let Some(undo) = &self.undo else { return };
        for (_, (t, v)) in vals.iter().enumerate().take_while(|(n, _)| self.within(*n)) {
            let (op, inverse) = undo(rng, t);
            let before = snapshot(path);
            match (self.apply)(path, path, &[op, inverse]) {
                Err(e) if (self.refused)(&e) => {
                    r.rep.undo_refused += 1;
                    continue;
                }
                Err(e) => {
                    r.fail(format!("{}: undo pair: {e}", t.addr));
                    continue;
                }
                Ok(()) => r.rep.undo_plans += 1,
            }
            if !self.sticky.as_ref().is_some_and(|s| s(t, v)) {
                r.want(format!("{}: undo pair", t.addr), before.same(path));
                continue;
            }
            r.rep.undo_sticky += 1;
            match (self.read)(path) {
                Err(e) => r.fail(format!("reading after an undo pair: {e}")),
                Ok(after) => {
                    let got = find(&after, t).map(&self.show);
                    if got.as_deref() != Some(&(self.show)(v)) {
                        r.fail(format!(
                            "{}: undo pair shows {got:?}, was {}",
                            t.addr,
                            (self.show)(v)
                        ));
                    }
                }
            }
            before.restore(path);
        }
    }

    /// sequencing checks [a, b] against [a] then [b].
    fn sequencing(&self, path: &str, accepted: &[(Target, V)], r: &mut Run) {
        for (_, pair) in accepted
            .as_chunks::<2>()
            .0
            .iter()
            .enumerate()
            .take_while(|(n, _)| self.within(2 * n))
        {
            let [a, b] = [0, 1].map(|i: usize| (self.set)(&pair[i].0, &pair[i].1));
            let dir = TempDir::new();
            let (one, two) = (
                dir.file(&format!("one{}", ext(path))),
                dir.file(&format!("two{}", ext(path))),
            );
            let both = (self.apply)(path, &one, &[a.clone(), b.clone()]).err();
            let first = (self.apply)(path, &two, &[a]).err();
            let errs: Vec<&Error> = [&both, &first].into_iter().flatten().collect();
            if !errs.is_empty() {
                if !errs.iter().any(|e| (self.refused)(e)) {
                    r.fail(format!("sequencing: {both:?} / {first:?}"));
                }
                continue;
            }
            if let Err(e) = (self.apply)(&two, &two, &[b]) {
                r.fail(format!("sequencing [b]: {e}"));
                continue;
            }
            r.want(
                "sequencing: [a, b] and [a] then [b]",
                same_parts(&one, &two, ""),
            );
            r.rep.sequence_pairs += 1;
        }
    }
}

/// find returns the value for target t, None when absent.
fn find<'v, V>(vals: &'v [(Target, V)], t: &Target) -> Option<&'v V> {
    vals.iter().find(|(x, _)| x == t).map(|(_, v)| v)
}
