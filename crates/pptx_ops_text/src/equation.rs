use crate::*;
use ooxml_tree::Node;

// Equations (a14:m, PowerPoint's Office Math in a paragraph) are shown as
// placeholders that carry their address, <opaque
// data-ref="slide3/s17/equation:2" data-kind="equation"></opaque>
// (docs/contract.md, section 7): HTML does not show their content. Fields
// (a:fld: a slide number, a date) are placeholders in the same way, <opaque
// data-ref="slide3/s17/field:1" data-kind="field" data-text="3"></opaque>,
// numbered apart from the equations: their text is PowerPoint's to write.
// Unlike an equation a field has run formatting, which the HTML shows
// around it and can change.

/// Mark names a placeholder of a text body: an equation, or with field a
/// field, by its number among those of its kind in document order, from 1.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Mark {
    pub field: bool,
    pub n: i64,
}

impl Mark {
    /// kind returns what the mark names, as its data-kind.
    pub(crate) fn kind(self) -> &'static str {
        if self.field { "field" } else { "equation" }
    }

    /// one returns the mark's kind with its article, for a message.
    fn one(self) -> &'static str {
        if self.field { "a field" } else { "an equation" }
    }

    /// Address returns the address of the mark in the text at the address
    /// at: at/equation:n, or equation:n when at is "".
    pub fn address(self, at: &str) -> String {
        let slash = if at.is_empty() { "" } else { "/" };
        format!("{at}{slash}{}:{}", self.kind(), self.n)
    }
}

/// isFieldRef reports whether ref is a field's address, by its last part.
pub(crate) fn is_field_ref(ref_: &str) -> bool {
    ref_.rsplit('/')
        .next()
        .is_some_and(|s| s.starts_with("field:"))
}

/// counts says how many placeholders of each kind a text has.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Counts {
    eqs: i64,
    flds: i64,
}

/// anyNumber allows every number the grammar does, for a text whose
/// placeholders are not at hand.
const ANY_NUMBER: Counts = Counts {
    eqs: i64::MAX,
    flds: i64::MAX,
};

impl Counts {
    /// of returns the count of m's kind.
    pub(crate) fn of(self, m: Mark) -> i64 {
        if m.field { self.flds } else { self.eqs }
    }

    /// all yields every placeholder the counts allow, the equations first.
    pub(crate) fn all(self) -> impl Iterator<Item = Mark> {
        let kind = |field, count| (1..=count).map(move |n| Mark { field, n });
        kind(false, self.eqs).chain(kind(true, self.flds))
    }
}

/// RefError is a placeholder's data-ref, or an entry of the delete list,
/// that names no equation or field of the text being replaced, or names
/// one twice.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RefError {
    /// Ref is the address as given.
    pub ref_: String,
    /// Delete is the index of the entry in the delete list, -1 for a
    /// data-ref in the html.
    pub delete: i64,
    /// Reason says what is wrong.
    pub reason: String,
}

impl gostd::ErrorValue for RefError {
    fn message(&self) -> String {
        let where_ = if self.delete >= 0 {
            format!("delete[{}]", self.delete)
        } else {
            "data-ref".to_string()
        };
        format!("{where_} {}: {}", gostd::fmt::q(&self.ref_), self.reason)
    }
}

/// MissingError is an html that leaves out equations or fields of the text it
/// replaces without listing them in delete: leaving something out is
/// refused, not a deletion.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MissingError {
    /// Refs are the addresses left out, in document order.
    pub refs: Vec<String>,
}

impl gostd::ErrorValue for MissingError {
    fn message(&self) -> String {
        let fields = self.refs.iter().filter(|r| is_field_ref(r)).count();
        let what = if fields == 0 {
            "the equation"
        } else if fields == self.refs.len() {
            "the field"
        } else {
            "it"
        };
        format!(
            "the html leaves out {}; send each placeholder back as read shows it, or list it in delete to remove {what}",
            self.refs.join(", ")
        )
    }
}

/// objChar stands for a placeholder in a paragraph's plain text, as in
/// docx's selectable text (docs/contract.md, section 6).
pub(crate) const OBJ_CHAR: char = '\u{fffc}';

/// markIn returns the placeholder ref names under the address at, in a text
/// with n of them, or None.
pub(crate) fn mark_in(ref_: &str, at: &str, n: Counts) -> Option<Mark> {
    let rest = if at.is_empty() {
        ref_
    } else {
        ref_.strip_prefix(at)?.strip_prefix('/')?
    };
    let mut m = Mark {
        field: is_field_ref(rest),
        n: 0,
    };
    let s = rest.strip_prefix(m.kind())?.strip_prefix(':')?;
    if s.is_empty() || s.starts_with('0') {
        return None;
    }
    m.n = gostd::strconv::atoi(s).ok()?;
    (1..=n.of(m)).contains(&m.n).then_some(m)
}

/// ParseAt is Parse for the html read shows of the text at the address
/// at (the inverse of RenderAt): a placeholder whose data-ref is
/// at/equation:n is read as equation n (Run.Eq), at/field:n as field n
/// (Run.Fld), so the body shows the same as ReadBody of that text. A
/// data-ref under another address keeps it (Run.Ref), as Parse reads it.
pub fn parse_at(h: &str, at: &str) -> std::result::Result<Body, gostd::Error> {
    let mut b = parse(h)?;
    for r in b.paras.iter_mut().flat_map(|p| &mut p.runs) {
        // The body is not known here, so any n the grammar allows.
        if let Some(m) = mark_in(&r.ref_, at, ANY_NUMBER) {
            r.resolve(m);
        }
    }
    Ok(b)
}

/// resolve numbers the placeholders of want (Run.Ref) as the equations and
/// fields they name among the n of the text at the address at, and checks
/// that each of the n is sent back exactly once or listed in del, never
/// both. It returns those del lists.
///
/// ats are the names of the text: its address as read shows it first,
/// then any other name the plan gives it (an alias, $d, for an object
/// the plan made), each taking the same equation:n and field:n suffixes.
pub(crate) fn resolve(
    want: &mut Body,
    ats: &[String],
    n: Counts,
    del: &[String],
) -> std::result::Result<std::collections::BTreeMap<Mark, bool>, gostd::Error> {
    let at = &ats[0];
    let fault = |ref_: &str, delete: i64, reason: String| {
        Err(gostd::Error::of(RefError {
            ref_: ref_.to_string(),
            delete,
            reason,
        }))
    };
    let mut sent = std::collections::HashSet::new();
    for r in want.paras.iter_mut().flat_map(|p| &mut p.runs) {
        if r.ref_.is_empty() {
            continue;
        }
        let Some(k) = mark_under(&r.ref_, ats, n) else {
            return fault(&r.ref_, -1, none_such(&r.ref_, at, n));
        };
        if !sent.insert(k) {
            return fault(
                &r.ref_,
                -1,
                format!("sent back twice; {} stands in one place", k.one()),
            );
        }
        r.resolve(k);
    }
    let mut gone = std::collections::BTreeMap::new();
    for (j, ref_) in del.iter().enumerate() {
        let Some(k) = mark_under(ref_, ats, n) else {
            return fault(ref_, j as i64, none_such(ref_, at, n));
        };
        if sent.contains(&k) {
            return fault(ref_, j as i64, "the html sends it back".into());
        }
        if gone.insert(k, true).is_some() {
            return fault(ref_, j as i64, "listed twice".into());
        }
    }
    let refs: Vec<String> = n
        .all()
        .filter(|m| !sent.contains(m) && !gone.contains_key(m))
        .map(|m| m.address(at))
        .collect();
    if !refs.is_empty() {
        return Err(gostd::Error::of(MissingError { refs }));
    }
    Ok(gone)
}

/// heldList holds the placeholders of a text body, each kind in document
/// order: eqs[k-1] is equation k, flds[k-1] field k.
#[derive(Clone, Debug, Default)]
pub(crate) struct HeldList {
    pub(crate) eqs: Vec<Node>,
    pub(crate) flds: Vec<Node>,
}

/// heldIn returns the placeholders of a text body (none for a nil body).
pub(crate) fn held_in(body: impl Into<Option<Node>>) -> HeldList {
    body.into()
        .map(|b| held_by(&placeholders(b)))
        .unwrap_or_default()
}

/// heldBy returns the placeholders num numbers.
pub(crate) fn held_by(num: &std::collections::HashMap<Node, i64>) -> HeldList {
    let mut all: Vec<(i64, Node)> = num.iter().map(|(&n, &k)| (k, n)).collect();
    all.sort_by_key(|&(k, _)| k);
    let (flds, eqs) = all.into_iter().map(|(_, n)| n).partition(|&n| is_field(n));
    HeldList { eqs, flds }
}

impl HeldList {
    /// counts returns how many placeholders of each kind the list holds.
    pub(crate) fn counts(&self) -> Counts {
        Counts {
            eqs: self.eqs.len() as i64,
            flds: self.flds.len() as i64,
        }
    }

    /// follow returns what another mc:AlternateContent version of the text,
    /// holding to, is made to show when the text holding self is made to
    /// show want with those gone lists deleted, and which of its own
    /// placeholders that deletes. A version with the same equations, or as
    /// many fields, follows want in them; one without shows a field's text
    /// in its place, and no equation, which is possible only while every
    /// equation stays in its order.
    pub(crate) fn follow(
        &self,
        to: &HeldList,
        want: &Body,
        gone: &std::collections::BTreeMap<Mark, bool>,
    ) -> std::result::Result<(Body, std::collections::BTreeMap<Mark, bool>), gostd::Error> {
        let eqs = same_equations(&self.eqs, &to.eqs);
        let flds = self.flds.len() == to.flds.len();
        let mut its = gone.clone();
        its.retain(|m, _| if m.field { flds } else { eqs });
        let mut want = want.clone();
        if !eqs {
            if !in_order(&want, self.eqs.len() as i64) {
                let e = err_unsupported();
                gostd::bail!(wrap e; "{e}: the object's other mc:AlternateContent version does not hold the text's equations (PowerPoint keeps a picture of them there), so it cannot follow an equation's deletion or reordering");
            }
            want = without_equations(&want);
        }
        if !flds {
            want = self.without_fields(want);
        }
        Ok((want, its))
    }

    /// withoutFields returns want with each field of the list a run of the
    /// field's text.
    fn without_fields(&self, mut want: Body) -> Body {
        for p in &mut want.paras {
            for r in p.runs.iter_mut().filter(|r| r.fld()) {
                let t = pptx_derive::child(self.flds[r.fld as usize - 1], pptx_derive::DML, "t");
                *r = Run {
                    text: t.map(|t| t.text().into_owned()).unwrap_or_default(),
                    fmt: std::mem::take(&mut r.fmt),
                    ..Run::default()
                };
            }
            p.runs = canonical(&p.runs);
        }
        want
    }
}

/// sameEquations reports whether two lists of equations hold the same
/// equations, byte for byte, in the same order.
pub(crate) fn same_equations(a: &[Node], b: &[Node]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.bytes() == b.bytes())
}

/// inOrder reports whether want sends back equations 1 to n, each once,
/// in that order.
pub(crate) fn in_order(want: &Body, n: i64) -> bool {
    let mut k = 0;
    for r in want.paras.iter().flat_map(|p| &p.runs) {
        if r.eq() {
            k += 1;
            if r.eq != k {
                return false;
            }
        }
    }
    k == n
}

/// withoutEquations returns want with its equation placeholders left out
/// (want itself is not changed).
pub(crate) fn without_equations(want: &Body) -> Body {
    let paras = want.paras.iter().map(|p| {
        let runs: Vec<Run> = p.runs.iter().filter(|r| !Run::eq(r)).cloned().collect();
        Para {
            runs: canonical(&runs),
            ..p.clone()
        }
    });
    Body {
        paras: paras.collect(),
    }
}

/// renumbered returns want with its equations and its fields numbered in the
/// order they stand, each from 1, as a read of the text written shows them
/// (want itself is not changed).
pub(crate) fn renumbered(want: &Body) -> Body {
    let mut out = want.clone();
    let mut next = [0, 0];
    for r in out.paras.iter_mut().flat_map(|p| &mut p.runs) {
        if r.held() {
            let field = r.fld();
            let n = &mut next[usize::from(field)];
            *n += 1;
            r.resolve(Mark { field, n: *n });
        }
    }
    out
}

/// noneSuch says that ref names none of the placeholders of its kind of the
/// text at the address at, which has n, naming the ones it has.
pub(crate) fn none_such(ref_: &str, at: &str, n: Counts) -> String {
    let what = if at.is_empty() {
        "the text replaced"
    } else {
        at
    };
    let m = Mark {
        field: is_field_ref(ref_),
        n: 1,
    };
    let kind = m.kind();
    match n.of(m) {
        0 => format!("names no {kind} of {what}, which has none"),
        1 => format!(
            "names no {kind} of {what}, whose one {kind} is {}",
            m.address(at)
        ),
        n => format!(
            "names no {kind} of {what}, whose {kind}s are {} to {}",
            m.address(at),
            Mark { n, ..m }.address(at)
        ),
    }
}

/// markUnder returns the placeholder ref names under any of the names ats,
/// in a text with n of them, or None.
pub(crate) fn mark_under(ref_: &str, ats: &[String], n: Counts) -> Option<Mark> {
    ats.iter().find_map(|a| mark_in(ref_, a, n))
}

/// Kept returns what an html SetAt accepted for the text named ats (its
/// address first, then the plan's other names for it) does to the text's
/// equations and fields: kept holds, in document order, the mark each one
/// of the new text had before (its placeholder's), and gone those del
/// lists, in its order. Callers use it to follow a number through the
/// plan's renumberings.
pub fn kept(
    html: &str,
    ats: &[String],
    del: &[String],
) -> std::result::Result<(Vec<Mark>, Vec<Mark>), gostd::Error> {
    let want = parse_edit(html)?;
    let refs = want
        .paras
        .iter()
        .flat_map(|p| &p.runs)
        .filter(|r| !r.ref_.is_empty());
    let kept = refs
        .filter_map(|r| mark_under(&r.ref_, ats, ANY_NUMBER))
        .collect();
    let gone = del
        .iter()
        .filter_map(|ref_| mark_under(ref_, ats, ANY_NUMBER))
        .collect();
    Ok((kept, gone))
}
