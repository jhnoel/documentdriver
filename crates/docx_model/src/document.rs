use crate::*;
use ooxml_tree::Node;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

gostd::sentinel! {
    /// ErrStrict is docxdriver's refusal of ISO Strict documents. The read
    /// model reads Strict (docxdriver refuses it at open, a limitation not
    /// copied); operations that cannot yet write Strict refuse with it
    /// (IsStrict).
    pub fn err_strict = "this document is saved as Strict Open XML, which docxdriver does not support; save it as a standard Word Document (.docx) and try again"
}

/// Document is the read model of one docx: the package, its parsed main
/// document, the input hash, and the derived facts every view (read, find,
/// the HTML projection) shares, each computed once on first use.
#[derive(Clone)]
pub struct Document {
    pub pkg: Rc<Package>,
    pub xml: Rc<XML>,
    /// SHA-256 of the input bytes
    pub source: [u8; 32],
    pub(crate) ids: RefCell<Option<Rc<ParaIDIndex>>>,
    pub(crate) numbering: RefCell<Option<Rc<Numbering>>>,
    pub(crate) markers: RefCell<BTreeMap<View, Rc<HashMap<Node, String>>>>,
    pub(crate) lists: RefCell<BTreeMap<View, Rc<HashMap<Node, ListInfo>>>>,
}

/// OpenDocument opens the package in b and parses its main document. Its
/// errors are opc's (Open, and an *opc.MainPartError for the main
/// document part), worded by cli.Explain as in the other tools (rule R7).
pub fn open_document(
    b: &(impl opc::Input + ?Sized),
) -> std::result::Result<Rc<Document>, gostd::Error> {
    let b = b.shared();
    open_hashed(&b, gostd::hash::sha256(&b))
}

/// open_hashed is open_document for bytes whose SHA-256 the caller has.
pub fn open_hashed(
    b: &(impl opc::Input + ?Sized),
    source: [u8; 32],
) -> std::result::Result<Rc<Document>, gostd::Error> {
    new_document(&open(b)?, source)
}

/// recycle_document ends the use of d, a model open_document gave, and
/// takes the nodes of its trees back (ooxml_tree::Document::recycle, whose
/// rule the caller must keep). A model still shared is left alone.
pub fn recycle_document(d: Rc<Document>) {
    if let Ok(d) = Rc::try_unwrap(d) {
        // The model's own indexes by node (paragraph ids, numbering, notes)
        // go with it. The package is left alone if anything else has it.
        let pkg = d.pkg.opc.clone();
        drop(d);
        pkg.recycle();
    }
}

/// NewDocument returns the read model of an opened package whose input
/// bytes hash to source (an edit workspace's package, after edits: its
/// views read the working trees).
pub fn new_document(
    pkg: &Rc<Package>,
    source: [u8; 32],
) -> std::result::Result<Rc<Document>, gostd::Error> {
    let (_, xml) = pkg.main_document()?;
    Ok(Rc::new(Document {
        pkg: pkg.clone(),
        xml,
        source,
        ids: RefCell::default(),
        numbering: RefCell::default(),
        markers: RefCell::default(),
        lists: RefCell::default(),
    }))
}

impl Document {
    /// SourceString is "sha256:<hex>" of the input bytes.
    pub fn source_string(&self) -> String {
        format!("sha256:{}", gostd::hex::encode_to_string(&self.source))
    }

    /// ParaIDs is the main document's paragraph identity resolution, seeded by
    /// the input hash: the stable address of every paragraph.
    pub fn para_ids(&self) -> Rc<ParaIDIndex> {
        let resolved = self.ids.borrow().clone();
        if let Some(ids) = resolved {
            return ids;
        }
        let ids = self
            .xml
            .resolve_paragraph_ids(&self.pkg.document_part_name(), self.source);
        *self.ids.borrow_mut() = Some(ids.clone());
        for p in self.xml.all_paragraphs() {
            if ids.unstable.contains_key(&p) {
                self.note_unstable_id(p, ids.ids.get(&p).map_or("", |id| &id.id));
            }
        }
        ids
    }

    /// note_unstable_id notes that address at of paragraph p is provisional:
    /// its stored w14:paraId is not an id.
    pub fn note_unstable_id(&self, p: Node, at: &str) {
        let stored = gostd::strconv::quote(&attr_or(p, "paraId"));
        self.pkg.note(
            at,
            &format!(
                "the stored w14:paraId {stored} is not eight hexadecimal digits, so this address is provisional \
                 and changes when the file is saved"
            ),
        );
    }

    /// has_unstable_ids reports whether para_ids finds a stored w14:paraId
    /// that is no address, which it notes.
    pub fn has_unstable_ids(&self) -> bool {
        self.xml
            .all_paragraphs()
            .into_iter()
            .any(|p| attr(p, "paraId").is_some_and(|v| !is_stored_para_id(&v)))
    }

    /// Scope is the body, or the document element when there is none.
    pub fn scope(&self) -> Option<Node> {
        self.xml.body().or_else(|| self.xml.root())
    }

    /// Numbering is the package's numbering and paragraph-style tables.
    pub fn numbering(&self) -> Rc<Numbering> {
        let loaded = self.numbering.borrow().clone();
        loaded.unwrap_or_else(|| {
            let n = load_numbering(&self.pkg);
            *self.numbering.borrow_mut() = Some(n.clone());
            n
        })
    }

    /// ListMarkers is the rendered list label of every numbered body paragraph
    /// as view v counts them.
    pub fn list_markers(&self, v: View) -> Rc<HashMap<Node, String>> {
        let rendered = self.markers.borrow().get(&v).cloned();
        rendered.unwrap_or_else(|| {
            let m = Rc::new(self.numbering().list_markers(self.scope(), v));
            self.markers.borrow_mut().insert(v, m.clone());
            m
        })
    }

    /// Lists is the list membership of every numbered body paragraph as view v
    /// counts them.
    pub fn lists(&self, v: View) -> Rc<HashMap<Node, ListInfo>> {
        let counted = self.lists.borrow().get(&v).cloned();
        counted.unwrap_or_else(|| {
            let m = Rc::new(self.numbering().list_info(self.scope(), v));
            self.lists.borrow_mut().insert(v, m.clone());
            m
        })
    }

    /// IsStrict reports whether the main document is ISO Strict
    /// WordprocessingML.
    pub fn is_strict(&self) -> bool {
        self.xml.root().is_some_and(|r| r.space() == NS_STRICT_W)
    }
}
