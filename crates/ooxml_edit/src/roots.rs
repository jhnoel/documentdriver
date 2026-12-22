use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// rootRecord is what this plan added to one part's root element.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RootRecord {
    /// root is the element the additions were made on; a part whose tree
    /// was replaced since is left alone.
    pub(crate) root: Node,
    /// decls are the prefixes whose xmlns:prefix declaration the plan
    /// added, in the order added (the mc prefix of a new list included).
    pub(crate) decls: RefCell<Vec<String>>,
    /// list is the qualified name of the root's mc:Ignorable attribute
    /// when the plan appended to it or made it, and tokens the prefixes
    /// it appended there, in order.
    pub(crate) list: RefCell<String>,
    pub(crate) tokens: RefCell<Vec<String>>,
    /// mc is the prefix of the markup-compatibility declaration the plan
    /// added for a list it made, "" when it added none.
    pub(crate) mc: RefCell<String>,
}

impl Workspace {
    /// rootRecordFor returns the record of part's root element root, making
    /// it when absent or when the part's root has changed since.
    pub(crate) fn root_record_for(&self, part: &str, root: Node) -> Rc<RootRecord> {
        todo!()
    }
}

impl RootRecord {
    /// noteDecl records that the plan declared prefix on part's root.
    pub(crate) fn note_decl(&self, prefix: &str) {
        todo!()
    }

    /// noteToken records that the plan appended prefix to the root's
    /// mc:Ignorable list named list.
    pub(crate) fn note_token(&self, list: &str, prefix: &str) {
        todo!()
    }
}

impl Workspace {
    /// DropUnusedRootNamespaces takes back, in every part whose root element
    /// this plan gave a namespace declaration or an mc:Ignorable entry, each
    /// such addition nothing needs any more:
    ///
    ///   - an mc:Ignorable entry the plan appended, when nothing the plan made
    ///     uses its prefix: no element it made, and no attribute whose value
    ///     is not the input's, has the prefix in its name or in a
    ///     markup-compatibility list (Requires, ProcessContent and the like).
    ///     The input's own uses never needed the entry, since it lacked it;
    ///   - a declaration the plan added, when no element or attribute name of
    ///     the part, nor any markup-compatibility list outside the root's own
    ///     mc:Ignorable, uses its prefix where it resolves to the root's
    ///     declaration (a use under a nearer declaration of the prefix does
    ///     not count);
    ///   - the mc:Ignorable attribute and the mc declaration the plan made for
    ///     it, once the list holds none of the plan's entries.
    ///
    /// What is taken back is restored to the input's bytes
    /// (tree.Node.RestoreAttr): with nothing left to keep, the root reads byte
    /// for byte as the input's. Declarations and entries the input had are
    /// never touched. Each part with a record is walked once; a part the plan
    /// deleted, or whose tree was replaced since, is skipped. A format calls
    /// it after its last operation, before anything that decides whether the
    /// plan wrote a part (its own id repairs, ChangedParts).
    pub fn drop_unused_root_namespaces(&self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

impl RootRecord {
    /// drop takes back the record's additions that u shows nothing needs, as
    /// DropUnusedRootNamespaces says.
    pub(crate) fn drop(&self, u: &Uses) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// mcLists are the markup-compatibility attributes whose values list
/// prefixes or qualified names (ECMA-376 Part 3): a prefix they name is
/// in use.
pub(crate) static MC_LISTS: LazyLock<std::collections::BTreeMap<&'static str, bool>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("Ignorable", true),
    ("MustUnderstand", true),
    ("PreserveAttributes", true),
    ("PreserveElements", true),
    ("ProcessContent", true),
    ("Requires", true),
]));

/// uses are the prefixes a part's content uses, as
/// DropUnusedRootNamespaces weighs them: root, the uses that resolve to a
/// declaration on the root element, and made, the uses the plan made.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Uses {
    pub(crate) root: std::collections::BTreeMap<String, bool>,
    pub(crate) made: std::collections::BTreeMap<String, bool>,
}

impl RootRecord {
    /// usesIn walks the record's part doc once and returns its uses. The
    /// root's own list attribute is left out: its entries are what is being
    /// decided.
    pub(crate) fn uses_in(&self, doc: Document) -> Uses {
        todo!()
    }

    /// shadowing returns the record's prefixes that element e or an element
    /// above it (below the root) declares, given those of e's parent: a use
    /// of one of them inside e does not resolve to the root. It returns
    /// above itself, unchanged, when e declares none of them.
    pub(crate) fn shadowing(&self, e: Node, above: &std::collections::BTreeMap<String, bool>) -> std::collections::BTreeMap<String, bool> {
        todo!()
    }
}

/// sameAsInput reports whether attribute name of input element e holds
/// the value it held in the input.
pub(crate) fn same_as_input(e: Node, name: &str) -> bool {
    todo!()
}
