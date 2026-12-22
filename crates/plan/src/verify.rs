use crate::*;
use gostd::{Error, Result};
use ooxml_splice::Span;
use ooxml_tree::{Document, Kind, Node};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

gostd::sentinel! {
    /// ErrUndeclared is returned by Verify when the working copy changed
    /// something no operation declared.
    pub fn err_undeclared = "plan: change outside the plan's write set"
}

/// Units is a format's division of its parts into units, the elements the
/// verifier compares on their own: for pptx the shape tree, each object,
/// each object-level mc:AlternateContent and its branches.
pub trait Units {
    /// Describe names unit e in an error ("object s17", or its element
    /// name).
    fn describe(&self, e: Node) -> String;
    /// HasUnits reports whether a part, given as its original document,
    /// is divided into units; a part that is not is declared as a whole.
    fn has_units(&self, doc: Document) -> bool;
    /// IsUnit reports whether element e is a unit.
    fn is_unit(&self, e: Node) -> bool;
}

/// Verify checks the working copy pkg against the write set ws before
/// commit:
///
///   - every changed part was declared;
///   - in every changed part that has units, every unit that existed when
///     the plan started and is not a declared target is byte for byte
///     unchanged (its own content: nested units are compared on their
///     own), and still in the same container, in the same order;
///   - every unit (the root element included) that is not declared keeps
///     its start tag, its own content and its list of child units; a
///     declared container may change only its list of child units (and,
///     with it, between the empty-element and open forms of its start
///     tag, which is otherwise compared byte for byte).
///
/// It compares bytes against the part as stored in the file, so it needs
/// no snapshot and sees changes made by any means, not only through the
/// format's edit layer.
pub fn verify(pkg: &Rc<opc::Package>, ws: &WriteSet, u: &dyn Units) -> Result<()> {
    let mut errs = Vec::new();
    for name in pkg.changed_parts()? {
        let k = part_key(&name);
        if !ws.parts.borrow().contains_key(&k) {
            let e = err_undeclared();
            errs.push(
                gostd::errorf!(wrap e; "{e}: part {name} changed but no operation declared it"),
            );
            continue;
        }
        let spans = ws.spliced.borrow().get(&k).cloned();
        let checked = match spans {
            Some(spans) => verify_spliced(pkg, &name, &spans),
            None => verify_part(pkg, ws, u, &name),
        };
        if let Err(e) = checked {
            errs.push(e);
        }
    }
    joined(errs)
}

/// verifySpliced checks a part declared spliced: it changed only by its
/// patch, and every replacement lies inside a declared span, so the bytes
/// outside the spans are the original's. It needs no tree and no copy of
/// the part: the patch's spans are offsets into the original.
pub(crate) fn verify_spliced(pkg: &Rc<opc::Package>, name: &str, declared: &[Span]) -> Result<()> {
    let undeclared = err_undeclared();
    if !pkg.has(name) {
        return Err(
            gostd::errorf!(wrap undeclared; "{undeclared}: spliced part {name} was deleted"),
        );
    }
    let Some(p) = pkg.part(name)?.patch() else {
        return Err(
            gostd::errorf!(wrap undeclared; "{undeclared}: spliced part {name} changed other than by a patch"),
        );
    };
    // The union of the declared spans, as disjoint sorted spans
    // (touching spans merged).
    let mut d = declared.to_vec();
    d.sort_by_key(|s| s.start);
    let mut union: Vec<Span> = Vec::new();
    for s in d {
        match union.last_mut() {
            Some(last) if s.start <= last.end => last.end = last.end.max(s.end),
            _ => union.push(s),
        }
    }
    let mut errs = Vec::new();
    for e in p.spans() {
        let i = union.partition_point(|s| s.start <= e.start);
        if i == 0 || union[i - 1].end < e.end {
            errs.push(gostd::errorf!(wrap undeclared; "{undeclared}: {name}: bytes [{}, {}) changed outside the declared spans", e.start, e.end));
        }
    }
    joined(errs)
}

/// content and the list of child units
pub(crate) const FULL: i64 = 0;

/// only the list of child units (a target)
pub(crate) const MARKERS: i64 = 1;

/// only the content (a container)
pub(crate) const CONTENT: i64 = 2;

pub(crate) struct Verifier<'a> {
    pub(crate) units: &'a dyn Units,
    pub(crate) part: &'a str,
    pub(crate) cur: Document,
    pub(crate) cur_by: HashMap<i64, Node>,
    pub(crate) targets: HashSet<i64>,
    pub(crate) containers: HashSet<i64>,
    /// skip holds, by an element's original byte offset, the attributes
    /// its start tag is compared without (declared repairs and root
    /// namespaces).
    pub(crate) skip: HashMap<i64, HashSet<String>>,
    pub(crate) errs: Vec<Error>,
}

/// verifyPart checks that part changed only in ways the write set declared, returning an error otherwise.
pub(crate) fn verify_part(
    pkg: &Rc<opc::Package>,
    ws: &WriteSet,
    u: &dyn Units,
    name: &str,
) -> Result<()> {
    if !pkg.has(name) || !pkg.is_xml(name) {
        return Ok(()); // deleted, or not XML: declared as a whole
    }
    let pt = pkg.part(name)?;
    let Some(orig) = pt.original_string()? else {
        return Ok(()); // added parts have nothing to compare
    };
    let od = ooxml_tree::parse_string(orig)
        .map_err(|e| gostd::errorf!(wrap e; "plan: {name}: original is not well formed: {e}"))?;
    let res = verify_units(&pt, ws, u, name, od, orig);
    // The tree was made here and given to verify_units alone, whose Verifier
    // holds nodes of the working copy only (cur, cur_by) and ends with the
    // call: targets, containers and skip are byte offsets, res is text. A
    // format's Units sees nodes of od, but is a type without fields.
    od.recycle();
    res
}

/// verify_units compares part pt, called name, with od, the tree of its
/// original text orig.
fn verify_units(
    pt: &opc::Part,
    ws: &WriteSet,
    u: &dyn Units,
    name: &str,
    od: Document,
    orig: &str,
) -> Result<()> {
    if !u.has_units(od) {
        return Ok(()); // no units: declared as a whole
    }
    let undeclared = err_undeclared();
    let cur = pt.tree()?;
    if cur.original_string() != orig {
        return Err(gostd::errorf!(wrap undeclared; "{undeclared}: {name} was replaced wholesale"));
    }
    let mut v = Verifier {
        units: u,
        part: name,
        cur,
        cur_by: HashMap::new(),
        targets: HashSet::new(),
        containers: HashSet::new(),
        skip: HashMap::new(),
        errs: Vec::new(),
    };
    cur.node().walk(&mut |n| {
        if n.kind() == Kind::ElementNode
            && let Some((s, _)) = n.span_in(cur)
        {
            v.cur_by.insert(s, n);
        }
        true
    });
    let k = part_key(name);
    let offsets = |m: &NodeSets| -> HashSet<i64> {
        m.get(&k)
            .into_iter()
            .flat_map(|m| m.keys())
            .filter_map(|n| n.span_in(cur))
            .map(|(s, _)| s)
            .collect()
    };
    v.targets = offsets(&ws.targets.borrow());
    v.containers = offsets(&ws.containers.borrow());
    for RepairedAttr { node: n, q_name: q } in ws.repairs(name) {
        if let Some((s, _)) = n.span_in(cur) {
            v.skip_attr(s, &q);
            if n.attr(&q).is_none() && v.cur_by.get(&s) == Some(&n) {
                v.errs.push(gostd::errorf!(wrap undeclared; "{undeclared}: {name}: repaired attribute {q} of {} at byte {s} was removed", n.name()));
            }
        }
    }
    let decls = ws.root_namespaces(name);
    if !decls.is_empty()
        && let (Some(o), Some(c)) = (od.root(), cur.root())
    {
        v.check_root(o, c, &decls);
    }
    // The prolog and anything after the root element.
    if v.own_bytes(od.node(), od, FULL) != v.own_bytes(cur.node(), cur, FULL) {
        v.errs.push(gostd::errorf!(wrap undeclared; "{undeclared}: {name}: content outside the root element changed"));
    }
    if let Some(root) = od.root() {
        v.visit(root, od);
    }
    joined(v.errs)
}

impl Verifier<'_> {
    /// visit compares the unit n of the original document od with its current
    /// counterpart, then the units below it. A removed target takes the units
    /// inside it with it; they are not visited.
    pub(crate) fn visit(&mut self, n: Node, od: Document) {
        if n.kind() != Kind::ElementNode {
            return;
        }
        if Some(n) == od.root() || self.units.is_unit(n) {
            let s = n.span().map_or(0, |s| s.0);
            let (tgt, ctr) = (self.targets.contains(&s), self.containers.contains(&s));
            let Some(&c) = self.cur_by.get(&s) else {
                if !tgt {
                    self.fail(n, "was removed but not targeted");
                }
                return;
            };
            // Nothing in it changed: it is written as its original bytes.
            if !c.modified() {
                return;
            }
            let compared = match (tgt, ctr) {
                (true, true) => None,
                (true, false) => Some((
                    MARKERS,
                    "changed its child objects but is not a declared container",
                )),
                (false, true) => Some((
                    CONTENT,
                    "is a declared container but its own content changed",
                )),
                (false, false) => Some((FULL, "changed but was not targeted")),
            };
            if let Some((mode, what)) = compared
                && self.own_bytes(n, od, mode) != self.own_bytes(c, self.cur, mode)
            {
                self.fail(n, what);
            }
        }
        for c in n.children_seq() {
            self.visit(c, od);
        }
    }

    /// fail records an undeclared change to node n, described by what.
    pub(crate) fn fail(&mut self, n: Node, what: &str) {
        let s = n.span().map_or(0, |s| s.0);
        let e = err_undeclared();
        self.errs.push(gostd::errorf!(wrap e; "{e}: {}: {} at byte {s} {what}", self.part, self.units.describe(n)));
    }

    /// ownBytes serialises n's own bytes in doc: its content with each nested
    /// unit replaced by a marker naming it (its byte offset in the original,
    /// or "new"), or only the content, or only the markers.
    pub(crate) fn own_bytes(&self, n: Node, doc: Document, mode: i64) -> Vec<u8> {
        let mut b = Vec::new();
        self.write_own(&mut b, n, doc, mode, true);
        b
    }
}

impl Verifier<'_> {
    /// write_own appends own_bytes of n to b; top is set for the node
    /// own_bytes was asked for.
    fn write_own(&self, b: &mut Vec<u8>, n: Node, doc: Document, mode: i64, top: bool) {
        if n.kind() != Kind::ElementNode && n.kind() != Kind::DocumentNode {
            if mode != MARKERS {
                b.extend_from_slice(n.raw_string().as_bytes());
            }
            return;
        }
        if !top
            && (self.units.is_unit(n) || n.parent().is_some_and(|p| p.kind() == Kind::DocumentNode))
        {
            if mode != CONTENT {
                match n.span_in(doc) {
                    Some((s, _)) => b.extend_from_slice(format!("\0unit {s}\0").as_bytes()),
                    None => b.extend_from_slice(b"\0new\0"),
                }
            }
            return;
        }
        let tags = n.kind() == Kind::ElementNode && mode != MARKERS;
        // A declared container's own tags are compared in the open form:
        // its first child turns <X/> into <X>...</X> (and removing its
        // last may turn it back), which is not a change of its own
        // content. The start tag is otherwise compared byte for byte.
        let mut open_end = None;
        if tags {
            let mut st = self.start_tag(n, doc);
            if top && mode == CONTENT {
                let (start, end) = open_form(st);
                st = start;
                open_end = Some(end);
            }
            b.extend_from_slice(&st);
        }
        for c in n.children_seq() {
            self.write_own(b, c, doc, mode, false);
        }
        if tags {
            match open_end {
                Some(end) => b.extend_from_slice(&end),
                None => b.extend_from_slice(&n.end_tag()),
            }
        }
    }
}

/// joined is Go's errors.Join as a result: Ok when errs is empty.
fn joined(errs: Vec<Error>) -> Result<()> {
    gostd::errors::join(errs).map_or(Ok(()), Err)
}

/// openForm returns start tag tag in the open form, with the end tag
/// that closes it in that form: an empty-element tag <X a="1" /> becomes
/// <X a="1" > (only its "/" is dropped, so the name, the attributes and
/// the whitespace inside the tag stay byte for byte) and </X>. A start
/// tag is returned as it is, with </X> whatever its own end tag's
/// whitespace. Bytes that do not lex as one tag are returned unchanged,
/// with no end tag, so they compare only with themselves.
pub(crate) fn open_form(tag: Cow<'static, [u8]>) -> (Cow<'static, [u8]>, Vec<u8>) {
    let Ok(s) = std::str::from_utf8(&tag) else {
        return (tag, Vec::new());
    };
    let t = match ooxml_xmlscan::next(s, 0) {
        Ok(t) if t.end == s.len() as i64 && t.is_element() => t,
        _ => return (tag, Vec::new()),
    };
    let end = format!("</{}>", t.name(s)).into_bytes();
    if t.kind == ooxml_xmlscan::Kind::EmptyTag {
        let mut start = tag.into_owned();
        start.truncate(start.len() - 2);
        start.push(b'>');
        return (start.into(), end);
    }
    (tag, end)
}
