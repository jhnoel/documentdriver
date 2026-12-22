use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Workspace is a plan's editing view of a docx package: the edit core's
/// workspace over the WordprocessingML Format, with the main document
/// part found. It never saves: plan transactions do.
#[derive(Clone)]
pub struct Workspace {
    pub(crate) pkg: Rc<opc::Package>,
    pub(crate) core: Rc<ooxml_edit::Workspace>,
    /// main document part name
    pub(crate) doc: String,
    pub(crate) opt: Options,
    /// ids is the identity of every paragraph of the main document part,
    /// resolved when the workspace opened and bound to its node; repaired
    /// marks those whose id is not (yet) in the document.
    pub(crate) ids: RefCell<std::collections::HashMap<Node, docx_model::ParaID>>,
    pub(crate) repaired: RefCell<std::collections::HashMap<Node, bool>>,
    pub(crate) alloc: RefCell<AllocState>,
    pub(crate) reg: Option<Rc<Registry>>,
    pub(crate) joins: RefCell<Vec<Join>>,
    /// made are the keys of the parts this plan added (DropUnused).
    pub(crate) made: RefCell<std::collections::BTreeMap<String, bool>>,
    /// implied are the elements operations made as side effects
    /// (MarkImplied).
    pub(crate) implied: RefCell<std::collections::HashMap<Node, bool>>,
    /// splits are the paragraphs comment.add split runs in, by comment
    /// id (comment_splits.go).
    pub(crate) splits: RefCell<std::collections::BTreeMap<String, CommentSplit>>,
}

impl plan::Workspace for Workspace {
    fn verify(&self) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// Options are the inputs of a workspace's deterministic ids.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Options {
    /// Source is the SHA-256 of the input package's bytes: the seed of repaired and inserted paragraph ids.
    /// Content-derived ids come from the source document and the
    /// operation's position in the plan only, never from the plan's bytes.
    pub source: [u8; 32],
}

/// New returns a workspace over pkg. The main document part is the one
/// the read model reads (see mainPart). Every paragraph of that
/// part gets its identity now (see ParaID): valid w14:paraIds are kept,
/// and missing, malformed or duplicate ones are repaired from opt.Source,
/// bound to their paragraphs, and written at Finish.
pub fn new(pkg: &Rc<opc::Package>, opt: Options) -> std::result::Result<Rc<Workspace>, gostd::Error> {
    todo!()
}

/// mainPart returns the main document part's name, with a leading slash:
/// the part the read model reads (model.Package.MainDocumentPart), so that
/// read and apply agree. A package without one (no package relationships,
/// ones that are not well formed or name no main document, or a target
/// the package does not hold) is MainDocumentPart's error.
pub(crate) fn main_part(pkg: &Rc<opc::Package>) -> std::result::Result<String, gostd::Error> {
    todo!()
}

impl Workspace {
    /// Core returns the edit core's workspace: unit placement (SlotEnd,
    /// Insert, Move, Delete), part and container declarations, and the
    /// created-node record.
    pub fn core(&self) -> Rc<ooxml_edit::Workspace> {
        todo!()
    }

    /// Package returns the package being edited.
    pub fn package(&self) -> Rc<opc::Package> {
        todo!()
    }

    /// DocumentPart returns the main document part's name.
    pub fn document_part(&self) -> String {
        todo!()
    }

    /// Tree returns the working tree of a part.
    pub fn tree(&self, part: &str) -> std::result::Result<Option<Document>, gostd::Error> {
        todo!()
    }

    /// Target returns a handle on unit e of part, declaring it a target of the
    /// plan: its own content may change. label names it in errors.
    pub fn target(&self, part: &str, label: &str, e: Node) -> Rc<ooxml_edit::Handle> {
        todo!()
    }

    /// Verify checks the working copy against the plan's write set (see
    /// plan.Verify) over the docx units.
    pub fn verify(&self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
