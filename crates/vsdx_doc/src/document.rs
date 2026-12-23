use crate::*;
use gostd::{bail, errorf};
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// Kind is the package kind, from the document part's content type.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Kind(pub u8);

/// .vsdx, .vsdm
pub const DRAWING: Kind = Kind(1);

/// .vstx, .vstm
pub const TEMPLATE: Kind = Kind(2);

/// .vssx, .vssm
pub const STENCIL: Kind = Kind(3);

/// Document is an open Visio package: the parts lists, the style
/// sheets and the notes about what could not be read. Masters' trees
/// are parsed on first use and kept (they are small and shared by every
/// page); page trees are not kept.
#[derive(Clone, Default)]
pub struct Document {
    pub pkg: Option<Rc<opc::Package>>,
    pub kind: Cell<Kind>,
    pub macro_: Cell<bool>,
    /// the document part, /visio/document.xml
    pub part: RefCell<String>,
    pub pages: RefCell<Vec<PageEntry>>,
    pub masters: RefCell<Vec<MasterEntry>>,
    /// why the page list and the master list cannot be read (unlisted)
    pub(crate) no_pages: RefCell<Option<String>>,
    pub(crate) no_masters: RefCell<Option<String>>,
    pub styles: RefCell<std::collections::BTreeMap<u32, Rc<StyleSheet>>>,
    /// FaceNames are the NameU of document.xml's FaceName elements in
    /// stored order. A Font cell stores the face name itself ("Calibri",
    /// "Themed"), never an index; FaceName elements carry no ID.
    pub face_names: RefCell<Vec<String>>,
    /// Colors are document.xml's ColorEntry RGB values by IX (24 and up;
    /// 0 to 23 are vsd.BuiltinColor and never stored).
    pub colors: RefCell<std::collections::BTreeMap<i64, String>>,
    /// Recalc is true when docProps/custom.xml holds RecalcDocument true
    /// (read shows the hazard stale_values).
    pub recalc: Cell<bool>,
    pub notes: RefCell<Vec<Note>>,
    pub(crate) masters_: RefCell<std::collections::BTreeMap<u32, ooxml_tree::Document>>,
    pub(crate) theme: RefCell<ThemeState>,
}

/// Note is something the reader left out: the nearest address or part
/// name, and why (contract section 4).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Note {
    pub at: String,
    pub reason: String,
}

/// Open reads the package structure of p: the document part (refused as
/// an error, which the caller reports as invalid_document, when the
/// package has no Visio document relationship or its part is
/// malformed), then pages.xml, masters.xml, document.xml's StyleSheets
/// and FaceNames, the custom properties, and whether document.xml holds
/// comments (a note). A malformed pages or masters
/// part is a note, not an error (contract section 10). Uses ctypes
/// constants generated in chunk S0. Chunk D1.
pub fn open(p: &Rc<opc::Package>) -> std::result::Result<Rc<Document>, gostd::Error> {
    let d = Document {
        pkg: Some(p.clone()),
        ..Document::default()
    };
    let root = d.open_document()?;
    d.read_pages()?;
    d.read_masters()?;
    d.read_styles(root);
    d.read_custom();
    d.note_comments(root);
    Ok(Rc::new(d))
}

impl Document {
    /// noteComments adds a note at document when the document part's root
    /// holds a Comments element (the pinned visio.xsd's Comments_Type):
    /// read does not show comments, and says so (ruling D5).
    pub(crate) fn note_comments(&self, root: Node) {
        if child_main(root, vsdx_vsd::ELEM_COMMENTS).is_some() {
            self.note("document", "comments not read");
        }
    }

    /// openDocument finds and checks the document part, sets Kind, Macro
    /// and Part, and returns the document part's root for readStyles. S0's
    /// drawing content types decide Drawing and Macro; any other Visio
    /// document (no S0 constant for template or stencil types) is a
    /// template when it relates a pages part and a stencil otherwise,
    /// macro-enabled when it relates a vbaProject part.
    pub(crate) fn open_document(&self) -> std::result::Result<Node, gostd::Error> {
        let pkg = self.package()?;
        let part = pkg.main_part(MAIN_KIND, &[ooxml_ctypes::REL_DOCUMENT])?;
        *self.part.borrow_mut() = part.clone();
        let doc = part_tree(pkg, &part).map_err(|err| document_part_error(&part, err))?;
        let Some(root) = doc
            .root()
            .filter(|root| is_main(*root, vsdx_vsd::ELEM_VISIO_DOCUMENT))
        else {
            return Err(gostd::Error::of(pkg.wrong_root(
                MAIN_KIND,
                &part,
                vsdx_vsd::ELEM_VISIO_DOCUMENT,
            )));
        };
        // A content types stream that is missing, not well formed or under
        // another root is the input's defect (contract section 10, rule
        // R7): the drawing is read with a note, and its kind comes from
        // its relationships alone.
        let mut ct = String::new();
        if let Err(err) = pkg.registers_types() {
            let detail = err.with_as(opc::ContentTypesError::detail);
            let Some(detail) = detail.filter(|_| !err.is(&opc::err_limit())) else {
                return Err(err);
            };
            self.note(
                &opc::CONTENT_TYPES_NAME[1..],
                format!("{detail}: no content type is read from it"),
            );
        } else {
            let stated = pkg.part(&part).and_then(|pt| pt.content_type());
            ct = stated.map_err(|err| document_part_error(&part, err))?;
        }
        match ct.as_str() {
            ooxml_ctypes::CTMS_VISIO_DRAWING_MAIN => self.kind.set(DRAWING),
            ooxml_ctypes::CTMS_VISIO_DRAWING_MACRO_ENABLED_MAIN => {
                self.kind.set(DRAWING);
                self.macro_.set(true);
            }
            _ => {
                // Relationships that cannot be read name neither: list_root
                // notes them, and the document is no stencil for it.
                let related = |want| match pkg.rels(&part) {
                    Ok(rels) => Ok(rel_by_type(&rels, want).is_some()),
                    Err(err) if err.is(&opc::err_limit()) => Err(err),
                    Err(_) => Ok(want == ooxml_ctypes::REL_PAGES),
                };
                let pages = related(ooxml_ctypes::REL_PAGES)?;
                self.kind.set(if pages { TEMPLATE } else { STENCIL });
                self.macro_.set(related(ooxml_ctypes::REL_VBA_PROJECT)?);
            }
        }
        Ok(root)
    }
}

/// mainKind names the Visio document part in opc's open failure wording.
pub(crate) const MAIN_KIND: &str = "Visio document";

/// documentPartError is the error for the document part, which cannot
/// be read because of err: an *opc.MainPartError, whose wording is opc's
/// (rule R7), wrapping err as an *opc.PartError naming the part unless
/// it already is one.
pub(crate) fn document_part_error(part: &str, mut err: gostd::Error) -> gostd::Error {
    if err.find::<opc::PartError>().is_none() {
        err = gostd::Error::of(opc::PartError {
            name: part.to_string(),
            err,
        });
    }
    gostd::Error::of(opc::MainPartError {
        kind: MAIN_KIND.to_string(),
        name: part.to_string(),
        err: Some(err),
        ..opc::MainPartError::default()
    })
}

/// partTree parses the part's original bytes, never Part.Tree: a tree for
/// reading only, which the packages Package::open_again gives share.
pub(crate) fn part_tree(
    p: &Rc<opc::Package>,
    part: &str,
) -> std::result::Result<ooxml_tree::Document, gostd::Error> {
    let Some(doc) = p.part(part)?.original_tree()? else {
        bail!("vsdx: {part} has no original bytes");
    };
    Ok(doc)
}

/// The part's original text, None for an added part. Bytes that are not
/// UTF-8 give the bare syntax error parsing them gives, as Go does: the
/// opc error would name the part a second time.
pub fn original_text(pt: &opc::Part) -> std::result::Result<Option<&'static str>, gostd::Error> {
    pt.original_string().map_err(|err| match pt.original() {
        Ok(b) => ooxml_tree::check(&b).err().unwrap_or(err),
        Err(_) => err,
    })
}

/// relByType returns the first internal relationship of rels of type
/// want (a ctypes relationship constant, in either vocabulary).
pub(crate) fn rel_by_type(rels: &opc::Rels, want: &str) -> Option<opc::Relationship> {
    rels.all()
        .into_iter()
        .find(|rel| !rel.external() && ooxml_ctypes::is(&rel.type_, want))
}

/// relTarget resolves rel through rels to a part name.
pub(crate) fn rel_target(rels: &opc::Rels, rel: &opc::Relationship) -> Option<String> {
    rels.target_part(rel).ok()
}

/// isMain reports whether n is an element of local name in a Visio main
/// namespace (either spelling).
pub(crate) fn is_main(n: impl Into<Option<Node>>, local: &str) -> bool {
    n.into()
        .is_some_and(|n| n.local_is(local) && vsdx_vsd::is_main(n.space()))
}

/// childMain returns the first element child of parent of local name in
/// a Visio main namespace, or nil.
pub(crate) fn child_main(parent: Node, local: &str) -> Option<Node> {
    parent.elements_seq().find(|e| is_main(*e, local))
}

/// uintAttr parses element n's attribute name as a uint32.
pub(crate) fn uint_attr(n: Node, name: &str) -> Option<u32> {
    let u = gostd::strconv::parse_uint(&n.attr(name)?, 10, 32).ok()?;
    u32::try_from(u).ok()
}

impl Document {
    /// entryPart resolves the Rel child of elem through rels to the part it
    /// points at. An element with no Rel child, or whose relationship id
    /// rels does not hold or does not resolve, gets Part "" and a note at
    /// at; the entry itself is kept either way.
    pub(crate) fn entry_part(&self, rels: Option<&opc::Rels>, elem: Node, at: &str) -> String {
        let part = child_main(elem, vsdx_vsd::ELEM_REL)
            .and_then(|rel_elem| rel_elem.attr_ns(vsdx_vsd::NS_REL, "id"))
            .filter(|id| !id.is_empty())
            .and_then(|id| {
                let rels = rels?;
                rel_target(rels, &rels.get(&id)?)
            });
        part.unwrap_or_else(|| {
            self.note(at, "no part");
            String::new()
        })
    }

    /// listRoot loads a list part of the document (pages.xml, masters.xml)
    /// related by want and checks its root local name, returning the root,
    /// the list part's own relationships and the part name. It is None
    /// with a note when the list part is absent, missing or malformed, or
    /// the document's own relationships are (one note for both lists).
    #[allow(clippy::type_complexity)]
    pub(crate) fn list_root(
        &self,
        want: &str,
        local: &str,
    ) -> std::result::Result<Option<(Node, Option<Rc<opc::Rels>>, String)>, gostd::Error> {
        let pkg = self.package()?;
        let doc_part = self.part.borrow().clone();
        let unlisted = |why: &str| {
            let list = if want == ooxml_ctypes::REL_PAGES {
                &self.no_pages
            } else {
                &self.no_masters
            };
            list.replace(Some(why.to_string()));
        };
        let doc_rels = match pkg.rels(&doc_part) {
            Ok(rels) => rels,
            Err(err) if err.is(&opc::err_limit()) => {
                return Err(errorf!(wrap err; "vsdx: document relationships: {err}"));
            }
            Err(err) => {
                let why = cli::explain(&err);
                unlisted(&why);
                if want == ooxml_ctypes::REL_PAGES {
                    self.note(
                        &opc::rels_name(&doc_part),
                        format!("unreadable: {why}: no pages or masters can be found"),
                    );
                }
                return Ok(None);
            }
        };
        let Some(rel) = rel_by_type(&doc_rels, want) else {
            // A drawing's pages are found through the document part's
            // relationships: when that part is missing, say so once, so
            // that an empty page list is not silent (contract section 10).
            let rp = opc::rels_name(&doc_part);
            if want == ooxml_ctypes::REL_PAGES && !pkg.has(&rp) {
                self.note(
                    &rp,
                    format!("{rp} is not in the package: no pages or masters can be found"),
                );
            }
            return Ok(None);
        };
        let Some(part) = rel_target(&doc_rels, &rel) else {
            self.note(&doc_part, "no part");
            return Ok(None);
        };
        if !pkg.has(&part) {
            self.note(&part, "no part");
            return Ok(None);
        }
        let doc = match part_tree(pkg, &part) {
            Ok(doc) => doc,
            Err(err) => {
                let why = cli::explain(&err);
                unlisted(&why);
                self.note(&part, format!("unreadable: {why}"));
                return Ok(None);
            }
        };
        let Some(root) = doc.root().filter(|root| is_main(*root, local)) else {
            self.note(&part, format!("not a {local} part"));
            return Ok(None);
        };
        let rels = match pkg.rels(&part) {
            Ok(rels) => Some(rels),
            Err(err) => {
                self.note(&part, format!("unreadable: {}", cli::explain(&err)));
                None
            }
        };
        Ok(Some((root, rels, part)))
    }

    /// unlisted says why the list of pages, or of masters, cannot be read,
    /// None when it can: an address in it cannot then be said to name
    /// nothing.
    pub fn unlisted(&self, masters: bool) -> Option<String> {
        let list = if masters {
            &self.no_masters
        } else {
            &self.no_pages
        };
        list.borrow().clone()
    }

    /// Page returns the page entry with stored ID id, and false when there is
    /// none.
    pub fn page(&self, id: u32) -> Option<PageEntry> {
        self.pages.borrow().iter().find(|p| p.id == id).cloned()
    }

    /// Master returns the master entry with stored ID id, and false when
    /// there is none.
    pub fn master(&self, id: u32) -> Option<MasterEntry> {
        self.masters.borrow().iter().find(|m| m.id == id).cloned()
    }
}

/// string_attr returns element n's attribute name, "" without it.
pub(crate) fn string_attr(n: Node, name: &str) -> String {
    n.attr(name).map(|v| v.into_owned()).unwrap_or_default()
}

impl Document {
    /// package returns the open package; open always sets it.
    pub(crate) fn package(&self) -> std::result::Result<&Rc<opc::Package>, gostd::Error> {
        self.pkg
            .as_ref()
            .ok_or_else(|| gostd::errors::new("vsdx: no package"))
    }

    /// note adds a note about something the reader left out.
    pub(crate) fn note(&self, at: &str, reason: impl Into<String>) {
        self.notes.borrow_mut().push(Note {
            at: at.to_string(),
            reason: reason.into(),
        });
    }
}
