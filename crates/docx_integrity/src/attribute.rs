use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Workspace is what the gate reads of a plan's edit workspace: the
/// working trees, whose nodes keep their identity across the edit (an
/// element parsed from the input keeps its byte span there, a created one
/// has none), the write set, the created-node record, and copy provenance
/// (SourceOf: the element a created one was copied or split from). The
/// edit core's *edit.Workspace satisfies it.
pub trait Workspace {
    fn created_in(&self, part: &str) -> std::result::Result<Vec<Node>, gostd::Error>;
    fn declared(&self) -> ooxml_edit::Declared;
    fn source_of(&self, n: Node) -> Option<Node>;
    fn tree(&self, part: &str) -> std::result::Result<Option<ooxml_tree::Document>, gostd::Error>;
}

impl Workspace for ooxml_edit::Workspace {
    fn created_in(&self, part: &str) -> std::result::Result<Vec<Node>, gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn declared(&self) -> ooxml_edit::Declared {
        todo!() // PORT: call the method of the same name
    }
    fn source_of(&self, n: Node) -> Option<Node> {
        todo!() // PORT: call the method of the same name
    }
    fn tree(&self, part: &str) -> std::result::Result<Option<ooxml_tree::Document>, gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// OpLog records which operation first declared or created each element,
/// so that a refusal names the operation that introduced the fault. Call
/// Record after each operation that succeeded. The zero value is not
/// usable; use NewOpLog. A nil *OpLog records nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OpLog {
    pub(crate) nodes: RefCell<std::collections::HashMap<Node, i64>>,
    /// by plan.PartKey
    pub(crate) parts: RefCell<std::collections::BTreeMap<String, i64>>,
}

/// NewOpLog returns an empty log.
pub fn new_op_log() -> Rc<OpLog> {
    todo!()
}

impl OpLog {
    /// Record attributes to operation op everything ws declared or created
    /// that no earlier operation did: its declared parts, target and container
    /// units, and the elements it created in parts that have units.
    pub fn record(&self, op: i64, ws: &dyn Workspace) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// opOf returns the operation of n's nearest recorded ancestor-or-self,
    /// else of its part, else -1.
    pub(crate) fn op_of(&self, part: &str, n: impl Into<Option<Node>>) -> i64 {
        todo!()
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
        todo!()
    }

    /// Detail names the introduction in one line for an agent: the part as
    /// parts lists it ("the package" for a package-level fault), the element
    /// it is at, what is wrong, and the finding's kind in parentheses after
    /// it, never as a prefix ("word/document.xml, w:p: w:p has unexpected
    /// attribute w:x (schema)").
    pub fn detail(&self) -> String {
        todo!()
    }
}

/// GateEdit is the commit rule of a plan, with its faults attributed to
/// what the plan did. before and after are the input and output packages;
/// ws is the plan's workspace after its last operation, whose trees after
/// was written from; log (may be nil) names operations.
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
pub fn gate_edit(before: &[u8], after: &[u8], ws: Rc<dyn Workspace>, log: &Rc<OpLog>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// GateEditReport is GateEdit with explicit reading limits (zero fields
/// take their opc.DefaultLimits value) that also returns the findings of
/// after it read, so a caller can report the findings of the parts an edit
/// changed without checking the output again. They are complete for every
/// part whose bytes differ between the packages, and for a part added or
/// removed (the gate then checks whole packages); a part outside that is
/// listed only as far as the scoped check read it.
pub fn gate_edit_report(before: &[u8], after: &[u8], ws: Rc<dyn Workspace>, log: &Rc<OpLog>, l: opc::Limits) -> std::result::Result<Rc<Findings>, gostd::Error> {
    todo!()
}

/// GateOptions control the plan gate (GateEditWith).
#[derive(Clone, Default)]
pub struct GateOptions {
    /// Limits bound reading the packages; zero fields take their
    /// opc.DefaultLimits value.
    pub limits: opc::Limits,
    /// Mark (when not nil) is called once each package's check is done,
    /// while its view is held: the checkpoints of the memory budget
    /// (laws.WithinMemory).
    pub mark: Option<Rc<dyn Fn(&str)>>,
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
pub fn gate_edit_report_at(before: &[u8], after: &[u8], ws: Rc<dyn Workspace>, log: &Rc<OpLog>, l: opc::Limits, mark: Option<Rc<dyn Fn(&str)>>) -> std::result::Result<Rc<Findings>, gostd::Error> {
    todo!()
}

/// GateEditWith is GateEditReport with options.
///
/// The output is checked first, in full over the scope; the input only
/// when the output has a finding (unless o.Eager). Every fault the gate
/// can refuse is an instance of the output, and the input's findings only
/// excuse, so an output without findings is accepted without reading the
/// input. The answer is the eager one (a law of the apply tests and of
/// the attribution tests).
pub fn gate_edit_with(before: &[u8], after: &[u8], ws: Rc<dyn Workspace>, log: &Rc<OpLog>, o: &GateOptions) -> std::result::Result<Rc<Findings>, gostd::Error> {
    todo!()
}

/// entryMap returns a package's entries by name (the last of duplicates;
/// a package with duplicate names is never located by part anyway).
pub(crate) fn entry_map(a: &Archive) -> std::collections::BTreeMap<String, String> {
    todo!()
}

#[derive(Clone)]
pub(crate) struct Attribution {
    pub(crate) ws: Rc<dyn Workspace>,
    pub(crate) log: Rc<OpLog>,
    pub(crate) before: Rc<Archive>,
    pub(crate) scoped: bool,
    pub(crate) sealed: bool,
    pub(crate) in_: Option<Rc<Findings>>,
    pub(crate) out: Option<Rc<Findings>>,
    pub(crate) in_parts: std::collections::BTreeMap<String, String>,
    pub(crate) out_parts: std::collections::BTreeMap<String, String>,
    pub(crate) corr: std::collections::BTreeMap<String, Rc<Correspondence>>,
    /// inAt and outAt count instances per part, message and element.
    pub(crate) in_at: std::collections::BTreeMap<NodeKey, i64>,
    pub(crate) out_at: std::collections::BTreeMap<NodeKey, i64>,
    /// inAll counts every input instance per part, message and element;
    /// fullAll the same over the whole input (fullIn), built when a scoped
    /// check needs it.
    pub(crate) in_all: std::collections::BTreeMap<NodeKey, i64>,
    pub(crate) full_all: std::collections::BTreeMap<NodeKey, i64>,
    pub(crate) full_in: Option<Rc<Findings>>,
    /// inStarts are the element offsets of the input parts check parsed
    /// as they are.
    pub(crate) in_starts: std::collections::BTreeMap<String, Vec<i64>>,
    /// schema messages of the whole input
    pub(crate) known_schema: std::collections::BTreeMap<String, bool>,
    /// index maps an input element of a part (its byte offset in the
    /// part) to its position, for the parts whose working trees were read.
    pub(crate) index: std::collections::BTreeMap<String, Rc<PartIndex>>,
    /// unlocatedIn and unlocatedOut count the findings compared by count,
    /// unlocatedOrder lists the output's in the order found.
    pub(crate) unlocated_in: std::collections::BTreeMap<Finding, i64>,
    pub(crate) unlocated_out: std::collections::BTreeMap<Finding, i64>,
    pub(crate) unlocated_order: Vec<Finding>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct NodeKey {
    pub(crate) part: String,
    pub(crate) message: String,
    pub(crate) node: i64,
}

/// correspondence maps the elements of an output part (document order) to
/// the input: origin is the input element's position, or -1 for an
/// element the edit created; nodes are the working tree's elements (nil
/// for a part the edit left unchanged).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct Correspondence {
    pub(crate) origin: Vec<i64>,
    pub(crate) nodes: Vec<Node>,
}

/// partIndex is a part's working tree and its input elements' positions
/// by start offset in the input bytes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PartIndex {
    pub(crate) cur: Option<ooxml_tree::Document>,
    pub(crate) offsets: std::collections::BTreeMap<i64, i64>,
}

impl Attribution {
    /// run matches output instances to inputs and returns the introductions.
    pub(crate) fn run(&mut self) -> Vec<Introduction> {
        todo!()
    }

    /// contributes reports whether element n of an output instance makes it
    /// new: an existing element that has the message more often than its
    /// input counterpart had, or a created element that is no copy of an input
    /// element with the message.
    pub(crate) fn contributes(&mut self, inst: &Instance, c: &Correspondence, n: i64) -> bool {
        todo!()
    }

    /// inputOrigin returns the part and input position of s when s is an
    /// element parsed from the input: from the part being checked first, then
    /// from the other parts whose trees the gate or the plan read.
    pub(crate) fn input_origin(&mut self, part: &str, s: Node) -> Option<(String, i64)> {
        todo!()
    }

    /// partIndex returns the index of a part present in the input whose
    /// working tree still has the input's bytes as its original, or nil.
    pub(crate) fn part_index(&mut self, part: &str) -> Option<Rc<PartIndex>> {
        todo!()
    }

    /// inputHas reports whether the input had the message at the element,
    /// reading the whole input when a scoped check did not cover the part.
    pub(crate) fn input_has(&mut self, k: &NodeKey) -> bool {
        todo!()
    }
}

/// countAll counts every located instance of f per part, message and
/// element.
pub(crate) fn count_all(f: &Findings) -> std::collections::BTreeMap<NodeKey, i64> {
    todo!()
}

impl Attribution {
    /// counted compares the unlocated findings by count per part and message.
    pub(crate) fn counted(&mut self) -> Vec<Introduction> {
        todo!()
    }

    /// correspond maps an output part's elements to the input through the
    /// working tree. It returns nil, and the part's findings are compared by
    /// count, when the tree does not account for the part's bytes: the part
    /// was written as bytes rather than through its tree, the workspace cannot
    /// parse it, or it was replaced wholesale.
    pub(crate) fn correspond(&mut self, part: &str) -> Option<Rc<Correspondence>> {
        todo!()
    }
}

/// walkElements calls fn on every element of d in document order.
pub(crate) fn walk_elements(d: ooxml_tree::Document, fn_: &mut dyn FnMut(Node)) {
    todo!()
}

/// describe names an element for a refusal: its name, "new" when the edit
/// created it, and the paragraph it is in when that has a w14:paraId.
pub(crate) fn describe(e: &Element, created: bool) -> String {
    todo!()
}
