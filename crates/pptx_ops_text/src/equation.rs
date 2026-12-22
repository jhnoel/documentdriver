use crate::*;
use ooxml_tree::Node;

/// RefError is a placeholder's data-ref, or an entry of the delete list,
/// that names no equation of the text being replaced, or names one twice.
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

/// MissingError is an html that leaves out equations of the text it
/// replaces without listing them in delete: leaving something out is
/// refused, not a deletion.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MissingError {
    /// Refs are the addresses left out, in document order.
    pub refs: Vec<String>,
}

impl gostd::ErrorValue for MissingError {
    fn message(&self) -> String {
        format!(
            "the html leaves out {}; send each placeholder back as read shows it, or list it in delete to remove the equation",
            self.refs.join(", ")
        )
    }
}

/// objChar stands for an equation in a paragraph's plain text, as in
/// docx's selectable text (docs/contract.md, section 6).
pub(crate) const OBJ_CHAR: char = '\u{fffc}';

/// eqAddress is the address of equation k of the text at the address at.
pub(crate) fn eq_address(at: &str, k: i64) -> String {
    eq_ref(
        at,
        &Run {
            eq: k,
            ..Run::default()
        },
    )
}

/// eqNumber returns the number of the equation ref names under the
/// address at, among n equations, or false.
pub(crate) fn eq_number(ref_: &str, at: &str, n: i64) -> Option<i64> {
    let rest = if at.is_empty() {
        ref_
    } else {
        ref_.strip_prefix(at)?.strip_prefix('/')?
    };
    let s = rest.strip_prefix("equation:")?;
    if s.is_empty() || s.starts_with('0') {
        return None;
    }
    let k = gostd::strconv::atoi(s).ok()?;
    (1..=n).contains(&k).then_some(k)
}

/// ParseAt is Parse for the html read shows of the text at the address
/// at (the inverse of RenderAt): a placeholder whose data-ref is
/// at/equation:n is read as equation n (Run.Eq), so the body shows the
/// same as ReadBody of that text. A data-ref under another address keeps
/// it (Run.Ref), as Parse reads it.
pub fn parse_at(h: &str, at: &str) -> std::result::Result<Body, gostd::Error> {
    let mut b = parse(h)?;
    for r in b.paras.iter_mut().flat_map(|p| &mut p.runs) {
        // The body is not known here, so any n the grammar allows.
        if let Some(k) = eq_number(&r.ref_, at, i64::MAX) {
            r.eq = k;
            r.ref_.clear();
        }
    }
    Ok(b)
}

/// resolve numbers the equation placeholders of want (Run.Ref) as the
/// equations they name among the n equations of the text at the address
/// at, and checks that each of the n is sent back exactly once or listed
/// in del, never both. It returns the numbers del lists.
///
/// ats are the names of the text: its address as read shows it first,
/// then any other name the plan gives it (an alias, $d, for an object
/// the plan made), each taking the same equation:n suffixes.
pub(crate) fn resolve(
    want: &mut Body,
    ats: &[String],
    n: i64,
    del: &[String],
) -> std::result::Result<std::collections::BTreeMap<i64, bool>, gostd::Error> {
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
        let Some(k) = number_in(&r.ref_, ats, n) else {
            return fault(&r.ref_, -1, no_equation(at, n));
        };
        if !sent.insert(k) {
            return fault(
                &r.ref_,
                -1,
                "sent back twice; an equation stands in one place".into(),
            );
        }
        r.eq = k;
        r.ref_.clear();
    }
    let mut gone = std::collections::BTreeMap::new();
    for (j, ref_) in del.iter().enumerate() {
        let Some(k) = number_in(ref_, ats, n) else {
            return fault(ref_, j as i64, no_equation(at, n));
        };
        if sent.contains(&k) {
            return fault(ref_, j as i64, "the html sends it back".into());
        }
        if gone.insert(k, true).is_some() {
            return fault(ref_, j as i64, "listed twice".into());
        }
    }
    let refs: Vec<String> = (1..=n)
        .filter(|k| !sent.contains(k) && !gone.contains_key(k))
        .map(|k| eq_address(at, k))
        .collect();
    if !refs.is_empty() {
        return Err(gostd::Error::of(MissingError { refs }));
    }
    Ok(gone)
}

/// by_number lists the equations of body by number: entry k-1 is
/// equation k.
pub(crate) fn by_number(body: Node) -> Vec<Node> {
    let mut eqs: Vec<(Node, i64)> = equations(body).into_iter().collect();
    eqs.sort_by_key(|&(_, k)| k);
    eqs.into_iter().map(|(n, _)| n).collect()
}

/// eqList returns the equations of a text body in document order (nil
/// for a nil body).
pub(crate) fn eq_list(body: impl Into<Option<Node>>) -> Vec<Node> {
    body.into().map(by_number).unwrap_or_default()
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

/// renumbered returns want with its equations numbered in the order they
/// stand, from 1, as a read of the text written shows them (want itself
/// is not changed).
pub(crate) fn renumbered(want: &Body) -> Body {
    let mut out = want.clone();
    let mut k = 0;
    for r in out.paras.iter_mut().flat_map(|p| &mut p.runs) {
        if Run::eq(r) {
            k += 1;
            r.eq = k;
            r.ref_.clear();
        }
    }
    out
}

/// noEquation says that an address names none of the n equations of the
/// text at the address at, naming the ones it has.
pub(crate) fn no_equation(at: &str, n: i64) -> String {
    let what = if at.is_empty() {
        "the text replaced"
    } else {
        at
    };
    match n {
        0 => format!("names no equation of {what}, which has none"),
        1 => format!(
            "names no equation of {what}, whose one equation is {}",
            eq_address(at, 1)
        ),
        _ => format!(
            "names no equation of {what}, whose equations are {} to {}",
            eq_address(at, 1),
            eq_address(at, n)
        ),
    }
}

/// numberIn returns the number of the equation ref names under any of
/// the names ats, among n equations, or false.
pub(crate) fn number_in(ref_: &str, ats: &[String], n: i64) -> Option<i64> {
    ats.iter().find_map(|a| eq_number(ref_, a, n))
}

/// Kept returns what an html SetAt accepted for the text named ats (its
/// address first, then the plan's other names for it) does to the
/// text's equations: kept holds, in document order, the number each
/// equation of the new text had before (its placeholder's), and gone
/// the numbers del lists, in its order. Callers use it to follow an
/// equation's number through the plan's renumberings.
pub fn kept(
    html: &str,
    ats: &[String],
    del: &[String],
) -> std::result::Result<(Vec<i64>, Vec<i64>), gostd::Error> {
    let want = parse_edit(html)?;
    let refs = want
        .paras
        .iter()
        .flat_map(|p| &p.runs)
        .filter(|r| !r.ref_.is_empty());
    let kept = refs
        .filter_map(|r| number_in(&r.ref_, ats, i64::MAX))
        .collect();
    let gone = del
        .iter()
        .filter_map(|ref_| number_in(ref_, ats, i64::MAX))
        .collect();
    Ok((kept, gone))
}
