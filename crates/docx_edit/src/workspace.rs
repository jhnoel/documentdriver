use crate::*;
use ooxml_tree::{Document, Node};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// Workspace is a plan's editing view of a docx package: the edit core's
/// workspace over the WordprocessingML Format, with the main document
/// part found. It never saves: plan transactions do.
pub struct Workspace {
    pub(crate) pkg: Rc<opc::Package>,
    pub(crate) core: Rc<ooxml_edit::Workspace>,
    /// main document part name
    pub(crate) doc: String,
    pub(crate) opt: Options,
    /// ids is the identity of every paragraph of every story, resolved when
    /// the workspace opened and bound to its node; repaired
    /// marks those whose id is not (yet) in the document.
    pub(crate) ids: RefCell<HashMap<Node, docx_model::ParaID>>,
    pub(crate) repaired: RefCell<HashMap<Node, bool>>,
    /// stories is the part and the node of each paragraph outside the main
    /// document part, by its address when the workspace opened.
    pub(crate) stories: RefCell<HashMap<String, (String, Node)>>,
    pub(crate) alloc: RefCell<AllocState>,
    /// dangling are the ids used without a definition, once read
    /// (danglingIDs).
    pub(crate) dangling: OnceCell<IdSets>,
    /// commentParaIDs is CommentParaID's allocator, until DropParaIDs.
    pub(crate) comment_para_ids: RefCell<Option<ParaIDs>>,
    /// reg is set by new, once: the registry holds the workspace too.
    pub(crate) reg: OnceCell<Rc<Registry>>,
    pub(crate) joins: RefCell<Vec<Join>>,
    /// made are the keys of the parts this plan added (DropUnused).
    pub(crate) made: RefCell<HashSet<String>>,
    /// released are the relationship ids of the headers and footers that
    /// sections stopped naming (release_story).
    pub(crate) released: RefCell<HashSet<String>>,
    /// implied are the elements operations made as side effects
    /// (MarkImplied).
    pub(crate) implied: RefCell<HashSet<Node>>,
    /// splits are the paragraphs comment.add split runs in, by comment
    /// id (comment_splits.go).
    pub(crate) splits: RefCell<HashMap<String, Vec<CommentSplit>>>,
    /// copied is the cost of the story parts CopyStory has copied
    /// (storyCost).
    pub(crate) copied: Cell<usize>,
}

impl plan::Workspace for Workspace {
    fn verify(&self) -> gostd::Result<()> {
        Workspace::verify(self)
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
pub fn new(pkg: &Rc<opc::Package>, opt: Options) -> gostd::Result<Rc<Workspace>> {
    let doc = main_part(pkg)?;
    let w = Rc::new(Workspace {
        pkg: pkg.clone(),
        core: ooxml_edit::new(pkg, &format()),
        doc,
        opt,
        ids: Default::default(),
        repaired: Default::default(),
        stories: Default::default(),
        alloc: Default::default(),
        dangling: Default::default(),
        comment_para_ids: Default::default(),
        reg: OnceCell::new(),
        joins: Default::default(),
        made: Default::default(),
        released: Default::default(),
        implied: Default::default(),
        splits: Default::default(),
        copied: Default::default(),
    });
    w.resolve_para_ids()?;
    let reg = new_registry(&w)?;
    w.reg.get_or_init(|| reg);
    Ok(w)
}

/// mainPart returns the main document part's name, with a leading slash:
/// the part the read model reads (model.Package.MainDocumentPart), so that
/// read and apply agree. A package without one (no package relationships,
/// ones that are not well formed or name no main document, or a target
/// the package does not hold) is MainDocumentPart's error.
pub(crate) fn main_part(pkg: &Rc<opc::Package>) -> gostd::Result<String> {
    Ok(format!(
        "/{}",
        docx_model::open_package(pkg).main_document_part()?
    ))
}

impl Workspace {
    /// Core returns the edit core's workspace: unit placement (SlotEnd,
    /// Insert, Move, Delete), part and container declarations, and the
    /// created-node record.
    pub fn core(&self) -> &Rc<ooxml_edit::Workspace> {
        &self.core
    }

    /// Package returns the package being edited.
    pub fn package(&self) -> &Rc<opc::Package> {
        &self.pkg
    }

    /// DocumentPart returns the main document part's name.
    pub fn document_part(&self) -> &str {
        &self.doc
    }

    /// Tree returns the working tree of a part.
    pub fn tree(&self, part: &str) -> gostd::Result<Document> {
        self.core.tree(part)
    }

    /// Target returns a handle on unit e of part, declaring it a target of the
    /// plan: its own content may change. label names it in errors.
    pub fn target(&self, part: &str, label: &str, e: Node) -> Rc<ooxml_edit::Handle> {
        self.core.target(part, label, &[e])
    }

    /// Verify checks the working copy against the plan's write set (see
    /// plan.Verify) over the docx units.
    pub fn verify(&self) -> gostd::Result<()> {
        self.core.verify()
    }
}
