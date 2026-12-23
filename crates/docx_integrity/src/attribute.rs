use crate::*;
use gostd::{Error, Result};
use ooxml_tree::Node;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

/// Workspace is what the gate reads of a plan's edit workspace: the
/// working trees, whose nodes keep their identity across the edit (an
/// element parsed from the input keeps its byte span there, a created one
/// has none), the write set, the created-node record, and copy provenance
/// (SourceOf: the element a created one was copied or split from). The
/// edit core's *edit.Workspace satisfies it.
pub trait Workspace {
    fn created_new(&self, part: &str, c: &mut ooxml_edit::Cursor) -> Result<Vec<Node>>;
    fn declared(&self) -> ooxml_edit::Declared;
    fn source_of(&self, n: Node) -> Option<Node>;
    fn tree(&self, part: &str) -> Result<ooxml_tree::Document>;
}

impl Workspace for ooxml_edit::Workspace {
    fn created_new(&self, part: &str, c: &mut ooxml_edit::Cursor) -> Result<Vec<Node>> {
        ooxml_edit::Workspace::created_new(self, part, c)
    }
    fn declared(&self) -> ooxml_edit::Declared {
        ooxml_edit::Workspace::declared(self)
    }
    fn source_of(&self, n: Node) -> Option<Node> {
        ooxml_edit::Workspace::source_of(self, n)
    }
    fn tree(&self, part: &str) -> Result<ooxml_tree::Document> {
        ooxml_edit::Workspace::tree(self, part)
    }
}

/// OpLog records which operation first declared or created each element,
/// so that a refusal names the operation that introduced the fault. Call
/// Record after each operation that succeeded, always with the same
/// workspace. An empty log names no operation.
#[derive(Clone, Default)]
pub struct OpLog {
    pub(crate) nodes: RefCell<HashMap<Node, i64>>,
    /// by plan.PartKey
    pub(crate) parts: RefCell<BTreeMap<String, i64>>,
    read: RefCell<HashMap<String, PartRead>>,
}

/// partRead is how much of a part's declared units and created elements
/// the log has read: Record reads what is new.
#[derive(Clone, Default)]
struct PartRead {
    units: usize,
    created: ooxml_edit::Cursor,
}

/// NewOpLog returns an empty log.
pub fn new_op_log() -> Rc<OpLog> {
    Rc::new(OpLog::default())
}

impl OpLog {
    /// Record attributes to operation op everything ws declared or created
    /// that no earlier operation did: its declared parts, target and container
    /// units, and the elements it created in parts that have units.
    pub fn record(&self, op: i64, ws: &dyn Workspace) -> Result<()> {
        let d = ws.declared();
        for part in d.parts() {
            self.parts.borrow_mut().entry(part.clone()).or_insert(op);
            let mut read = self.read.borrow_mut();
            let read = read.entry(part.clone()).or_default();
            let units = d.units_from(&part, read.units);
            read.units += units.len();
            if read.units == 0 {
                continue; // declared as a whole: attributed by part
            }
            let created = ws.created_new(&part, &mut read.created)?;
            let mut nodes = self.nodes.borrow_mut();
            for n in units.into_iter().chain(created) {
                nodes.entry(n).or_insert(op);
            }
        }
        Ok(())
    }

    /// opOf returns the operation of n's nearest recorded ancestor-or-self,
    /// else of its part, else -1.
    pub(crate) fn op_of(&self, part: &str, n: Option<Node>) -> i64 {
        let mut at = n;
        while let Some(p) = at {
            if let Some(op) = self.nodes.borrow().get(&p).copied() {
                return op;
            }
            at = p.parent();
        }
        self.parts
            .borrow()
            .get(&plan::part_key(part))
            .copied()
            .unwrap_or(-1)
    }
}

/// Introduction is one fault an edit introduced: the error kind, the
/// element it is located at, described ("new w:r in paragraph 1A2B3C4D";
/// "" when the fault is of a part or the package as a whole), and the
/// index of the operation that introduced it (-1 when no single operation
/// can be named).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Introduction {
    pub finding: Finding,
    pub node: String,
    pub op: i64,
}

impl Introduction {
    /// String names the introduction in one line.
    pub fn string(&self) -> String {
        let part = if self.finding.part.is_empty() {
            "package"
        } else {
            &self.finding.part
        };
        let message = &self.finding.message;
        if self.node.is_empty() {
            return format!("{part}: {message}");
        }
        format!("{part}: {}: {message}", self.node)
    }

    /// Detail names the introduction in one line for an agent: the part as
    /// parts lists it ("the package" for a package-level fault), the element
    /// it is at, what is wrong, and the finding's kind in parentheses after
    /// it, never as a prefix ("word/document.xml, w:p: w:p has unexpected
    /// attribute w:x (schema)").
    pub fn detail(&self) -> String {
        let part = self
            .finding
            .part
            .strip_prefix('/')
            .unwrap_or(&self.finding.part);
        let mut at = if part.is_empty() {
            "the package".to_string()
        } else {
            part.to_string()
        };
        if !self.node.is_empty() {
            at.push_str(", ");
            at.push_str(&self.node);
        }
        match self.finding.message.split_once(": ") {
            Some((kind, what)) => format!("{at}: {what} ({kind})"),
            None => format!("{at}: {}", self.finding.message),
        }
    }
}

/// GateEdit is the commit rule of a plan, with its faults attributed to
/// what the plan did. before and after are the input and output packages;
/// ws is the plan's workspace after its last operation, whose trees after
/// was written from; log (may be empty) names operations.
///
/// A finding of after is refused only when all of these hold:
///
///   - it is located in an element the edit created or changed (the
///     element or anything inside it), or in an unchanged element whose
///     reference or pairing the edit broke (a fault an unchanged element
///     did not have can only come from a change elsewhere);
///   - that element did not have it in before: the same message, as often,
///     at the same element (identity through the working tree: an element
///     parsed from the input keeps its byte span there even when moved);
///   - for a created element, it is not a copy of an input element that
///     had the same message: the edit core's provenance (SourceOf, followed
///     through copies of copies) leads from the new half of a split or a
///     Copy to the element it came from. An element parsed or placed fresh
///     has no provenance and is never a copy, however much it resembles
///     one. Moved content keeps its identity, so its findings too.
///
/// Faults of a part as a whole, of the package, or of a part the working
/// tree does not account for (written as bytes, not through a tree) are
/// compared by count per part and message, as Gate does, a schema message
/// any input part had being known. Pre-existing faults never count.
///
/// It returns nil or a *GateFailure with Located set.
pub fn gate_edit(before: &[u8], after: &[u8], ws: &dyn Workspace, log: &OpLog) -> Result<()> {
    gate_edit_report(before, after, ws, log, opc::default_limits()).map(|_| ())
}

/// GateEditReport is GateEdit with explicit reading limits (zero fields
/// take their opc.DefaultLimits value) that also returns the findings of
/// after it read, so a caller can report the findings of the parts an edit
/// changed without checking the output again. They are complete for every
/// part whose bytes differ between the packages, and for a part added or
/// removed (the gate then checks whole packages); a part outside that is
/// listed only as far as the scoped check read it.
pub fn gate_edit_report(
    before: &[u8],
    after: &[u8],
    ws: &dyn Workspace,
    log: &OpLog,
    l: opc::Limits,
) -> Result<Rc<Findings>> {
    gate_edit_report_at(before, after, ws, log, l, None)
}

/// Mark is called with the name of each checkpoint a gate reaches.
pub type Mark = Rc<dyn Fn(&str)>;

/// GateOptions control the plan gate (GateEditWith).
#[derive(Clone, Default)]
pub struct GateOptions {
    /// Limits bound reading the packages; zero fields take their
    /// opc.DefaultLimits value.
    pub limits: opc::Limits,
    /// Mark (when not nil) is called once each package's check is done,
    /// while its view is held: the checkpoints of the memory budget
    /// (laws.WithinMemory).
    pub mark: Option<Mark>,
    /// Sealed says after is the workspace's own package as sealed
    /// (opc.Package.Seal) after its last change, so the working trees
    /// account for every part of it without serialising them again.
    pub sealed: bool,
    /// Eager checks the input whether or not the output has findings:
    /// the reference the lazy gate is tested against.
    pub eager: bool,
}

/// GateEditReportAt is GateEditReport that calls mark (when not nil) once
/// each package's check is done (GateOptions.Mark).
pub fn gate_edit_report_at(
    before: &[u8],
    after: &[u8],
    ws: &dyn Workspace,
    log: &OpLog,
    l: opc::Limits,
    mark: Option<Mark>,
) -> Result<Rc<Findings>> {
    gate_edit_with(
        before,
        after,
        ws,
        log,
        &GateOptions {
            limits: l,
            mark,
            ..Default::default()
        },
    )
}

/// GateEditWith is GateEditReport with options.
///
/// The output is checked first, in full over the scope; the input only
/// when the output has a finding (unless o.Eager). Every fault the gate
/// can refuse is an instance of the output, and the input's findings only
/// excuse, so an output without findings is accepted without reading the
/// input. The answer is the eager one (a law of the apply tests and of
/// the attribution tests).
pub fn gate_edit_with(
    before: &[u8],
    after: &[u8],
    ws: &dyn Workspace,
    log: &OpLog,
    o: &GateOptions,
) -> Result<Rc<Findings>> {
    let mark = |at: &str| {
        if let Some(mark) = &o.mark {
            mark(at);
        }
    };
    let l = with_defaults(o.limits);
    let out = unzip(after, l);
    let scope = changed_scope(&unzip(before, l), &out);
    // The input is read again when its findings are needed, not held.
    let check_in = || {
        let in_ = unzip(before, l);
        // Of the input, only what attribution reads is kept (its findings
        // and where its elements start), not its parsed parts.
        let found = check_(&in_, scope.as_ref());
        let docs = found.docs.take();
        let mut starts = HashMap::new();
        for (name, d) in docs {
            if let Some(offsets) = d.element_starts() {
                starts.insert(name, offsets);
            }
            d.clear();
        }
        mark("gate input checked");
        (in_, found, starts)
    };
    let eager = o.eager.then(check_in);
    let found = check_(&out, scope.as_ref());
    mark("gate output checked");
    if found.empty() {
        // Nothing to refuse: every introduction is an output instance.
        found.drop_docs();
        return Ok(found);
    }
    let (in_, in_found, in_starts) = eager.unwrap_or_else(check_in);
    let mut g = Attribution {
        ws,
        log,
        before: in_.clone(),
        scoped: scope.is_some(),
        sealed: o.sealed,
        in_all: count_all(&in_found),
        in_: in_found,
        out: found.clone(),
        in_parts: entry_map(&in_),
        out_parts: entry_map(&out),
        corr: HashMap::new(),
        in_at: NodeCounts::new(),
        out_at: NodeCounts::new(),
        full_all: None,
        full_in: None,
        in_starts,
        known_schema: None,
        index: BTreeMap::new(),
        unlocated_in: HashMap::new(),
        unlocated_out: HashMap::new(),
        unlocated_order: Vec::new(),
    };
    let located = g.run();
    found.drop_docs(); // only the findings are returned
    if located.is_empty() {
        return Ok(found);
    }
    let introduced: BTreeSet<Finding> = located.iter().map(|i| i.finding.clone()).collect();
    Err(Error::of(GateFailure {
        introduced: introduced.into_iter().collect(),
        located,
    }))
}

/// entryMap returns a package's entries by name (the last of duplicates;
/// a package with duplicate names is never located by part anyway).
pub(crate) fn entry_map(a: &Archive) -> BTreeMap<&str, &Entry> {
    a.entries.iter().map(|e| (e.name.as_str(), e)).collect()
}

/// NodeCounts counts instances per error kind and element.
pub(crate) type NodeCounts = HashMap<Finding, HashMap<i64, i64>>;

/// count_at returns how often counts has the error kind k at element node.
fn count_at(counts: &NodeCounts, k: &Finding, node: i64) -> i64 {
    counts
        .get(k)
        .and_then(|nodes| nodes.get(&node))
        .copied()
        .unwrap_or(0)
}

/// count_instance counts inst once at each of its elements.
fn count_instance(counts: &mut NodeCounts, inst: &Instance) {
    if inst.nodes.is_empty() {
        return;
    }
    if !counts.contains_key(&inst.finding) {
        counts.insert(inst.finding.clone(), HashMap::new());
    }
    if let Some(nodes) = counts.get_mut(&inst.finding) {
        for n in &inst.nodes {
            *nodes.entry(*n).or_default() += 1;
        }
    }
}

pub(crate) struct Attribution<'a> {
    pub(crate) ws: &'a dyn Workspace,
    pub(crate) log: &'a OpLog,
    pub(crate) before: Rc<Archive>,
    pub(crate) scoped: bool,
    pub(crate) sealed: bool,
    pub(crate) in_: Rc<Findings>,
    pub(crate) out: Rc<Findings>,
    pub(crate) in_parts: BTreeMap<&'a str, &'a Entry>,
    pub(crate) out_parts: BTreeMap<&'a str, &'a Entry>,
    /// corr has the parts that are located; a part it maps to none is
    /// compared by count.
    pub(crate) corr: HashMap<String, Option<Rc<Correspondence>>>,
    /// inAt and outAt count instances per part, message and element.
    pub(crate) in_at: NodeCounts,
    pub(crate) out_at: NodeCounts,
    /// inAll counts every input instance per part, message and element;
    /// fullAll the same over the whole input (fullIn), built when a scoped
    /// check needs it.
    pub(crate) in_all: NodeCounts,
    pub(crate) full_all: Option<NodeCounts>,
    pub(crate) full_in: Option<Rc<Findings>>,
    /// inStarts are the element offsets of the input parts check parsed
    /// as they are.
    pub(crate) in_starts: HashMap<String, Rc<Vec<i64>>>,
    /// schema messages of the whole input
    pub(crate) known_schema: Option<HashSet<String>>,
    /// index maps an input element of a part (its byte offset in the
    /// part) to its position, for the parts whose working trees were read
    /// (none for a tree that does not have the input's bytes).
    pub(crate) index: BTreeMap<String, Option<Rc<PartIndex>>>,
    /// unlocatedIn and unlocatedOut count the findings compared by count,
    /// unlocatedOrder lists the output's in the order found.
    pub(crate) unlocated_in: HashMap<Finding, i64>,
    pub(crate) unlocated_out: HashMap<Finding, i64>,
    pub(crate) unlocated_order: Vec<Finding>,
}

/// correspondence maps the elements of an output part (document order) to
/// the input: origin is the input element's position, or -1 for an
/// element the edit created; nodes are the working tree's elements (nil
/// for a part the edit left unchanged).
#[derive(Default)]
pub(crate) struct Correspondence {
    pub(crate) origin: Vec<i64>,
    pub(crate) nodes: Vec<Option<Node>>,
}

/// partIndex is a part's working tree and its input elements' positions
/// by start offset in the input bytes.
pub(crate) struct PartIndex {
    pub(crate) cur: ooxml_tree::Document,
    pub(crate) offsets: HashMap<i64, i64>,
}

impl Attribution<'_> {
    /// run matches output instances to inputs and returns the introductions.
    pub(crate) fn run(&mut self) -> Vec<Introduction> {
        let (in_, found) = (self.in_.instances(), self.out.instances());
        // Which output parts are located: decided before the inputs are
        // indexed, since a part without correspondence is counted on both
        // sides.
        for inst in &found {
            let part = &inst.finding.part;
            if !inst.nodes.is_empty() && !self.corr.contains_key(part) {
                let c = self.correspond(part);
                self.corr.insert(part.clone(), c);
            }
        }
        for inst in &in_ {
            if inst.nodes.is_empty() || self.located(&inst.finding.part).is_none() {
                *self.unlocated_in.entry(inst.finding.clone()).or_default() += 1;
            } else {
                count_instance(&mut self.in_at, inst);
            }
        }
        for inst in &found {
            if inst.nodes.is_empty() || self.located(&inst.finding.part).is_none() {
                let n = self.unlocated_out.entry(inst.finding.clone()).or_default();
                if *n == 0 {
                    self.unlocated_order.push(inst.finding.clone());
                }
                *n += 1;
            } else {
                count_instance(&mut self.out_at, inst);
            }
        }

        let mut out = Vec::new();
        let mut seen: HashMap<&Finding, HashSet<i64>> = HashMap::new();
        for inst in &found {
            let part = &inst.finding.part;
            if inst.nodes.is_empty() {
                continue;
            }
            let Some(c) = self.located(part) else {
                continue;
            };
            let Some(doc) = self.out.docs.borrow().get(part).cloned() else {
                continue;
            };
            // The elements that make the instance new. When created elements do
            // (a new paragraph repeating an existing id), they alone are named:
            // the existing ones are only what they collided with.
            let mut news = Vec::new();
            for &n in &inst.nodes {
                let Some(&origin) = usize::try_from(n).ok().and_then(|n| c.origin.get(n)) else {
                    continue;
                };
                if n < doc.size() && self.contributes(inst, &c, n) {
                    news.push((n, origin < 0));
                }
            }
            if news.iter().any(|(_, created)| *created) {
                news.retain(|(_, created)| *created);
            }
            for (n, created) in news {
                if !seen.entry(&inst.finding).or_default().insert(n) {
                    continue;
                }
                let Some(e) = doc.at(n) else { continue };
                out.push(Introduction {
                    finding: inst.finding.clone(),
                    node: describe(&e, created),
                    op: self
                        .log
                        .op_of(part, c.nodes.get(n as usize).copied().flatten()),
                });
            }
        }
        out.extend(self.counted());
        out.sort_by(|a, b| {
            compare_findings(&a.finding, &b.finding).then_with(|| a.node.cmp(&b.node))
        });
        out
    }

    /// located returns the correspondence of a part whose findings are
    /// located, or none when they are compared by count.
    fn located(&self, part: &str) -> Option<Rc<Correspondence>> {
        self.corr.get(part).cloned().flatten()
    }

    /// contributes reports whether element n of an output instance makes it
    /// new: an existing element that has the message more often than its
    /// input counterpart had, or a created element that is no copy of an input
    /// element with the message.
    pub(crate) fn contributes(&mut self, inst: &Instance, c: &Correspondence, n: i64) -> bool {
        let k = &inst.finding;
        let origin = c.origin[n as usize];
        if origin >= 0 {
            return count_at(&self.out_at, k, n) > count_at(&self.in_at, k, origin);
        }
        // Follow the provenance to an input element (bounded: a chain longer
        // than the elements created is a cycle, which the core never makes).
        let mut seen = HashSet::new();
        let mut source = c.nodes[n as usize].and_then(|n| self.ws.source_of(n));
        while let Some(s) = source {
            if !seen.insert(s) {
                break;
            }
            if let Some((part, o)) = self.input_origin(&k.part, s) {
                return !self.input_has(
                    &Finding {
                        part,
                        message: k.message.clone(),
                    },
                    o,
                );
            }
            source = self.ws.source_of(s);
        }
        true
    }

    /// inputOrigin returns the part and input position of s when s is an
    /// element parsed from the input: from the part being checked first, then
    /// from the other parts whose trees the gate or the plan read.
    pub(crate) fn input_origin(&mut self, part: &str, s: Node) -> Option<(String, i64)> {
        if let Some(o) = self.origin_in(part, s) {
            return Some((part.to_string(), o));
        }
        let mut names: BTreeSet<String> = self.index.keys().cloned().collect();
        names.extend(
            self.ws
                .declared()
                .parts()
                .iter()
                .map(|key| key.strip_prefix('/').unwrap_or(key).to_string()),
        );
        for p in names {
            let same: Vec<String> = self
                .in_parts
                .keys()
                .filter(|name| **name != part && gostd::strings::equal_fold(name, &p))
                .map(|name| name.to_string())
                .collect();
            for name in same {
                if let Some(o) = self.origin_in(&name, s) {
                    return Some((name, o));
                }
            }
        }
        None
    }

    /// origin_in returns the input position of s when s was parsed from the
    /// input's part.
    fn origin_in(&mut self, part: &str, s: Node) -> Option<i64> {
        let ix = self.part_index(part)?;
        let (start, _) = s.span_in(ix.cur)?;
        ix.offsets.get(&start).copied()
    }

    /// partIndex returns the index of a part present in the input whose
    /// working tree still has the input's bytes as its original, or nil.
    pub(crate) fn part_index(&mut self, part: &str) -> Option<Rc<PartIndex>> {
        if let Some(ix) = self.index.get(part) {
            return ix.clone();
        }
        let ix = self.new_part_index(part).map(Rc::new);
        self.index.insert(part.to_string(), ix.clone());
        ix
    }

    /// new_part_index builds the index part_index caches.
    fn new_part_index(&self, part: &str) -> Option<PartIndex> {
        let e = self.in_parts.get(part)?;
        let cur = self.ws.tree(part).ok()?;
        let src = cur.original_string();
        if src.as_bytes() != &*e.data() {
            return None;
        }
        let mut offsets = HashMap::new();
        if let Some(starts) = self.in_starts.get(part) {
            // The input check parsed the part as it is: its elements'
            // offsets are these, in document order.
            offsets.extend(starts.iter().copied().zip(0..));
            return Some(PartIndex { cur, offsets });
        }
        let mut i = 0;
        walk_elements(ooxml_tree::parse_string(src).ok()?, &mut |n| {
            offsets.insert(n.span().map_or(0, |(start, _)| start), i);
            i += 1;
        });
        Some(PartIndex { cur, offsets })
    }

    /// full_input returns the findings of the whole input, read once.
    fn full_input(&mut self) -> Rc<Findings> {
        if let Some(f) = &self.full_in {
            return f.clone();
        }
        let f = check_(&self.before, None);
        f.drop_docs();
        self.full_in = Some(f.clone());
        f
    }

    /// inputHas reports whether the input had the message at the element,
    /// reading the whole input when a scoped check did not cover the part.
    pub(crate) fn input_has(&mut self, k: &Finding, node: i64) -> bool {
        if count_at(&self.in_all, k, node) > 0 {
            return true;
        }
        if !self.scoped {
            return false;
        }
        if self.full_all.is_none() {
            self.full_all = Some(count_all(&self.full_input()));
        }
        self.full_all
            .as_ref()
            .is_some_and(|all| count_at(all, k, node) > 0)
    }
}

/// countAll counts every located instance of f per part, message and
/// element.
pub(crate) fn count_all(f: &Findings) -> NodeCounts {
    let mut out = NodeCounts::new();
    for inst in f.instances.borrow().iter() {
        count_instance(&mut out, inst);
    }
    out
}

impl Attribution<'_> {
    /// counted compares the unlocated findings by count per part and message.
    pub(crate) fn counted(&mut self) -> Vec<Introduction> {
        let mut out = Vec::new();
        for k in std::mem::take(&mut self.unlocated_order) {
            if self.unlocated_out.get(&k) <= self.unlocated_in.get(&k) {
                continue;
            }
            if k.message.starts_with(SCHEMA) {
                if self.known_schema.is_none() {
                    let full = if self.scoped {
                        self.full_input()
                    } else {
                        self.in_.clone()
                    };
                    self.known_schema = Some(full.messages().into_iter().collect());
                }
                if self
                    .known_schema
                    .as_ref()
                    .is_some_and(|known| known.contains(&k.message))
                {
                    continue;
                }
            }
            let op = self.log.op_of(&k.part, None);
            out.push(Introduction {
                finding: k,
                node: String::new(),
                op,
            });
        }
        out
    }

    /// correspond maps an output part's elements to the input through the
    /// working tree. It returns nil, and the part's findings are compared by
    /// count, when the tree does not account for the part's bytes: the part
    /// was written as bytes rather than through its tree, the workspace cannot
    /// parse it, or it was replaced wholesale.
    pub(crate) fn correspond(&mut self, part: &str) -> Option<Rc<Correspondence>> {
        let out = self.out_parts.get(part)?.data();
        let size = self.out.docs.borrow().get(part).cloned()?.size();
        let existed = self.in_parts.get(part).copied();
        if existed.is_some_and(|e| *e.data() == *out) {
            // Unchanged: every element is its own counterpart.
            return Some(Rc::new(Correspondence {
                origin: (0..size).collect(),
                nodes: vec![None; size as usize],
            }));
        }
        let cur = self.ws.tree(part).ok()?;
        if !self.sealed && cur.bytes() != *out {
            return None;
        }
        // A part replaced wholesale has no index: no identity.
        let ix = if existed.is_some() {
            Some(self.part_index(part)?)
        } else {
            None
        };
        let mut c = Correspondence::default();
        walk_elements(cur, &mut |n| {
            let origin = ix
                .as_ref()
                .and_then(|ix| ix.offsets.get(&n.span_in(cur)?.0).copied());
            c.origin.push(origin.unwrap_or(-1));
            c.nodes.push(Some(n));
        });
        if size != c.origin.len() as i64 {
            return None;
        }
        Some(Rc::new(c))
    }
}

/// walkElements calls fn on every element of d in document order.
pub(crate) fn walk_elements(d: ooxml_tree::Document, fn_: &mut dyn FnMut(Node)) {
    let Some(root) = d.root() else { return };
    root.walk(&mut |n| {
        if n.kind() != ooxml_tree::Kind::ElementNode {
            return false;
        }
        fn_(n);
        true
    });
}

/// describe names an element for a refusal: its name, "new" when the edit
/// created it, and the paragraph it is in when that has a w14:paraId.
pub(crate) fn describe(e: &Element, created: bool) -> String {
    let mut name = label(&e.ns, &e.local);
    if created {
        name = format!("new {name}");
    }
    if e.is(W_NS, "p") {
        return match e.attr(W14_NS, "paraId") {
            Some(id) => format!("{name} {id}"),
            None => name,
        };
    }
    let paragraph = std::iter::successors(e.up(), |p| p.up()).find(|p| p.is(W_NS, "p"));
    match paragraph.and_then(|p| p.attr(W14_NS, "paraId").map(|id| id.to_string())) {
        Some(id) => format!("{name} in paragraph {id}"),
        None => name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn introduction(part: &str, node: &str, message: &str) -> Introduction {
        Introduction {
            finding: Finding {
                part: part.to_string(),
                message: message.to_string(),
            },
            node: node.to_string(),
            op: -1,
        }
    }

    #[test]
    fn introductions_read_as_one_line() {
        let i = introduction(
            "/word/document.xml",
            "w:p",
            "schema: w:p has unexpected attribute w:x",
        );
        assert_eq!(
            i.string(),
            "/word/document.xml: w:p: schema: w:p has unexpected attribute w:x"
        );
        assert_eq!(
            i.detail(),
            "word/document.xml, w:p: w:p has unexpected attribute w:x (schema)"
        );
        let i = introduction("", "", "not a zip");
        assert_eq!(
            (i.string().as_str(), i.detail().as_str()),
            ("package: not a zip", "the package: not a zip")
        );
    }

    #[test]
    fn instances_count_per_element() {
        let f = Findings::default();
        f.add("a", "m", &[1, 2]);
        f.add("a", "m", &[2]);
        f.add("a", "m", &[]);
        let all = count_all(&f);
        let k = |part: &str| Finding {
            part: part.to_string(),
            message: "m".to_string(),
        };
        assert_eq!([1, 2, 3].map(|n| count_at(&all, &k("a"), n)), [1, 2, 0]);
        assert_eq!(count_at(&all, &k("b"), 1), 0);
    }
}
