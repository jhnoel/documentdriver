use crate::*;
use ooxml_tree::Node;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

/// DocumentPart is the conventional main document part name.
pub const DOCUMENT_PART: &str = "word/document.xml";

/// packageRelsPart is the package relationships part.
pub(crate) const PACKAGE_RELS_PART: &str = "_rels/.rels";

/// Package is a docx package: its part names in zip order over an
/// internal/opc package, each part read (and parsed) lazily on first use,
/// so a read touches only the parts it needs. Part names have no leading
/// slash and compare exactly. Parsed parts are the opc package's own trees
/// (Part.Tree), parsed from the original bytes with nothing normalised:
/// the read model and the edit side share one tree per part.
#[derive(Clone)]
pub struct Package {
    pub(crate) opc: Rc<opc::Package>,
    pub(crate) names: Vec<String>,
    pub(crate) index: HashMap<String, i64>,
    pub(crate) xml: RefCell<BTreeMap<String, Rc<XML>>>,
    pub(crate) notes: RefCell<Vec<Note>>,
    /// noted holds the notes recorded, so that recording one again costs a
    /// lookup.
    pub(crate) noted: RefCell<HashSet<Note>>,
    /// rels are the parsed relationships of each part Rels was asked
    /// for, and relTargets the main document's (RelTargets): at most one
    /// entry per part of the package.
    pub(crate) rels: RefCell<BTreeMap<String, Rc<Vec<Relationship>>>>,
    pub(crate) rel_targets: RefCell<Option<Rc<BTreeMap<String, String>>>>,
}

/// Note is a fact a read could not derive because a part is damaged: the
/// part (At) and why (Reason). A damaged auxiliary part disables only its
/// own facet (styles, list numbering, comments, a header, an image); the
/// rest of the document reads, and the note says what was left out.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct Note {
    #[tag(json = "at")]
    pub at: String,
    #[tag(json = "reason")]
    pub reason: String,
}

impl Package {
    /// Note records a note once.
    pub fn note(&self, at: &str, reason: &str) {
        let note = Note {
            at: at.to_string(),
            reason: reason.to_string(),
        };
        if self.noted.borrow_mut().insert(note.clone()) {
            self.notes.borrow_mut().push(note);
        }
    }

    /// Notes returns the package's leniency notes (opc.Package.Notes, at
    /// "package") and then the notes recorded so far, in the order first
    /// recorded.
    pub fn notes(&self) -> Vec<Note> {
        let opened = self.opc.notes().into_iter().map(|reason| Note {
            at: "package".to_string(),
            reason,
        });
        let mut out: Vec<Note> = opened.collect();
        out.extend_from_slice(&self.notes.borrow());
        out
    }
}

/// Part is one part of a package.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Part {
    /// without a leading slash, as stored in the zip
    pub name: String,
}

/// Open reads the package in b with opc.DefaultLimits. A failure is
/// opc's (an *opc.OpenError or *opc.LimitError), worded by its Explain
/// as in the other tools (rule R7).
/// docxdriver decompresses every part at open, so a corrupt member it
/// never uses still fails it; this reads a part only when a view needs it,
/// and a part that cannot be read is left out with a Note (an intended
/// difference).
pub fn open(b: &(impl opc::Input + ?Sized)) -> std::result::Result<Rc<Package>, gostd::Error> {
    let p = opc::open_shared(&b.shared(), opc::Limits::default())?;
    let pkg = open_package(&p);
    // A content types stream that is missing, not well formed or under
    // another root is the input's defect (contract section 10, rule R7):
    // the document is read with a note, as in the other tools.
    if let Err(err) = p.registers_types() {
        let Some(detail) = err.with_as(|cte: &opc::ContentTypesError| cte.detail()) else {
            return Err(err);
        };
        pkg.note(
            &opc::CONTENT_TYPES_NAME[1..],
            &format!("{detail}: no content type is read from it"),
        );
    }
    Ok(pkg)
}

/// OpenPackage returns the read model of an opened opc package, such as
/// an edit workspace's: its views read the package's current trees.
pub fn open_package(p: &Rc<opc::Package>) -> Rc<Package> {
    let mut names = Vec::new();
    let mut index = HashMap::new();
    for name in p.names() {
        let n = name.strip_prefix('/').unwrap_or(&name).to_string();
        index.entry(n.clone()).or_insert(names.len() as i64);
        names.push(n);
    }
    Rc::new(Package {
        opc: p.clone(),
        names,
        index,
        xml: RefCell::default(),
        notes: RefCell::default(),
        noted: RefCell::default(),
        rels: RefCell::default(),
        rel_targets: RefCell::default(),
    })
}

/// zipError words a package read failure as docxdriver does where the cause
/// matches one of its zip errors; any other cause keeps its own text.
pub(crate) fn zip_error(err: &gostd::Error) -> gostd::Error {
    let msg = if err.is(&gostd::zip::err_format()) {
        "not a DOCX package: invalid Zip archive: Could not find EOCD".to_string()
    } else if err.is(&gostd::zip::err_checksum()) {
        "package I/O failed: Invalid checksum".to_string()
    } else if err.is(&gostd::zip::err_algorithm()) {
        "not a DOCX package: unsupported Zip archive: Compression method not supported".to_string()
    } else {
        format!("not a DOCX package: {err}")
    };
    gostd::Error::of(PackageError {
        msg,
        err: err.clone(),
    })
}

/// packageError is a package read failure: its message as docxdriver words
/// it, and the cause for errors.Is and errors.As.
#[derive(Clone, Debug)]
pub(crate) struct PackageError {
    pub(crate) msg: String,
    pub(crate) err: gostd::Error,
}

impl gostd::ErrorValue for PackageError {
    fn message(&self) -> String {
        self.msg.clone()
    }
    fn unwrap_errors(&self) -> Vec<gostd::Error> {
        vec![self.err.clone()]
    }
}

impl Package {
    /// Parts returns the parts in zip order.
    pub fn parts(&self) -> Vec<Part> {
        self.names
            .iter()
            .map(|n| Part { name: n.clone() })
            .collect()
    }

    /// Get returns the bytes of the part called name (no leading slash, exact
    /// case), and false if there is none or it cannot be read (a Note says
    /// why).
    pub fn get(&self, name: &str) -> Option<Vec<u8>> {
        self.readable(name, |p| p.bytes())
    }

    /// readable returns what read makes of the part called name; None where
    /// there is no such part or, with a Note, where it cannot be read.
    pub(crate) fn readable<T>(
        &self,
        name: &str,
        read: impl FnOnce(&opc::Part) -> gostd::Result<T>,
    ) -> Option<T> {
        if !self.has(name) {
            return None;
        }
        match self.opc.part(name).and_then(|p| read(&p)) {
            Ok(v) => Some(v),
            Err(err) => {
                self.note(
                    name,
                    &format!("the part could not be read: {}", zip_error(&err)),
                );
                None
            }
        }
    }

    /// read returns the bytes of part name, or the error reading it.
    pub(crate) fn read(&self, name: &str) -> std::result::Result<Vec<u8>, gostd::Error> {
        self.opc.part(name)?.bytes()
    }

    /// ParsePart returns a private, freshly parsed tree of the part called
    /// name (for a copy a view changes, such as a settled view), and false when
    /// the part is absent or damaged; a damaged part gets a Note.
    pub fn parse_part(&self, name: &str) -> Option<Rc<XML>> {
        let b = self.get(name)?;
        parse_xml(&b)
            .map_err(|err| self.note_malformed(name, &err))
            .ok()
    }

    /// noteMalformed notes that the part called name does not parse.
    fn note_malformed(&self, name: &str, err: &gostd::Error) {
        let msg = err.to_string();
        let why = msg
            .strip_prefix("document.xml parse failed: ")
            .unwrap_or(&msg);
        self.note(name, &format!("the part is not well formed: {why}"));
    }

    /// Part returns the parsed part called name (XML) for reading, and false
    /// when it is absent or damaged; a damaged part gets a Note.
    pub fn part(&self, name: &str) -> Option<Rc<XML>> {
        if !self.has(name) {
            return None;
        }
        self.xml(name)
            .map_err(|err| self.note_malformed(name, &err))
            .ok()
    }

    /// XML returns the parsed part called name: the opc package's tree of it,
    /// parsed once from its original bytes. A part with a UTF-16 byte order
    /// mark is transcoded into a private tree instead (the working tree reads
    /// UTF-8 only, so the edit side cannot open such a part). Errors are
    /// ParseXML's.
    pub fn xml(&self, name: &str) -> std::result::Result<Rc<XML>, gostd::Error> {
        let parsed = self.xml.borrow().get(name).cloned();
        if let Some(x) = parsed {
            return Ok(x);
        }
        if !self.has(name) {
            let err = opc::err_no_part();
            return Err(gostd::errorf!(wrap err; "{}: {}", err, name));
        }
        let b = self.read(name).map_err(|err| zip_error(&err))?;
        let x = if is_utf16(&b) {
            parse_xml(&b)?
        } else {
            let doc: Option<ooxml_tree::Document> = match self.opc.part(name)?.tree() {
                Ok(doc) => doc.into(),
                Err(_) => None,
            };
            Rc::new(XML {
                doc: doc.ok_or_else(|| parse_failure(&b))?,
            })
        };
        self.xml.borrow_mut().insert(name.to_string(), x.clone());
        Ok(x)
    }

    /// Has reports whether the part called name exists.
    pub fn has(&self, name: &str) -> bool {
        self.index.contains_key(name)
    }

    /// DocumentPartName returns the main document part's name: the target of
    /// the package's officeDocument relationship (its first one), whether or
    /// not the package has that part, so that a relationship naming a missing
    /// part is a missing main document. A target that differs from a part's
    /// name only in ASCII case names that part. A package whose relationships
    /// are absent, not well formed or name no main document has no main part
    /// and does not open (MainDocumentPart, ruling B67); the name is then
    /// DocumentPart, which no opened document reaches.
    pub fn document_part_name(&self) -> String {
        let name = match self.main_part() {
            Ok(name) => name,
            // A relationship naming a missing part.
            Err(err) => err
                .with_as(|me: &opc::MainPartError| me.name.clone())
                .unwrap_or_default(),
        };
        let name = name.strip_prefix('/').unwrap_or(&name);
        if name.is_empty() {
            return DOCUMENT_PART.to_string();
        }
        if !self.has(name)
            && let Some(n) = self.names.iter().find(|n| ascii::equal_fold(n, name))
        {
            return n.clone();
        }
        name.to_string()
    }

    /// mainPart is opc's MainPart, the resolver the four tools share, for the
    /// officeDocument relationship. Package relationships in UTF-16, which
    /// the engine does not read, are read here through the model's private
    /// transcoded tree (XML) and resolved by the same rule.
    pub(crate) fn main_part(&self) -> std::result::Result<String, gostd::Error> {
        let main = self
            .opc
            .main_part(MAIN_KIND, &[ooxml_ctypes::REL_OFFICE_DOCUMENT]);
        if main
            .as_ref()
            .is_err_and(|err| err.find::<opc::PartError>().is_some())
            && self.read(PACKAGE_RELS_PART).is_ok_and(|b| is_utf16(&b))
            && let Some(x) = self.part(PACKAGE_RELS_PART)
        {
            return self.opc.main_part_of(
                MAIN_KIND,
                &package_rels(&x),
                &[ooxml_ctypes::REL_OFFICE_DOCUMENT],
            );
        }
        main
    }
}

/// mainKind names the main document part in opc's open failure wording.
pub(crate) const MAIN_KIND: &str = "document";

/// packageRels returns the relationships x, a relationships part, holds.
pub(crate) fn package_rels(x: &XML) -> Vec<opc::Relationship> {
    let mut out = Vec::new();
    x.doc.node().walk(&mut |n| {
        if is_local(n, "Relationship") {
            out.push(opc::Relationship {
                id: attr_or(n, "Id").into_owned(),
                type_: attr_or(n, "Type").into_owned(),
                target: attr_or(n, "Target").into_owned(),
                target_mode: attr_or(n, "TargetMode").into_owned(),
            });
        }
        true
    });
    out
}

impl Package {
    /// MainDocumentPart returns the main document part's name
    /// (DocumentPartName), which the package must hold: the main part is
    /// found only by relationship, never by a conventional name (ruling B67).
    /// Package relationships that are not well formed are opc's error, as the
    /// other tools give it; package relationships that are absent or name no
    /// main document or more than one (ruling C-batch3-8), and a target the
    /// package does not hold, are an *opc.MainPartError, worded by opc as in
    /// the other tools (rule R7).
    pub fn main_document_part(&self) -> std::result::Result<String, gostd::Error> {
        self.main_part()?;
        Ok(self.document_part_name())
    }

    /// mainDocument returns the main document part's name (MainDocumentPart)
    /// and its parsed tree. A package without a main part is
    /// MainDocumentPart's error; a main part that cannot be read or is not
    /// well formed, and one whose root is not w:document, are an
    /// *opc.MainPartError, worded by opc as in the other tools (rule R7).
    pub(crate) fn main_document(&self) -> std::result::Result<(String, Rc<XML>), gostd::Error> {
        let name = self.main_document_part()?;
        let part = format!("/{name}");
        let x = self.xml(&name).map_err(|err| {
            gostd::Error::of(opc::MainPartError {
                kind: MAIN_KIND.to_string(),
                name: part.clone(),
                err: Some(gostd::Error::of(opc::PartError {
                    name: part.clone(),
                    err,
                })),
                ..Default::default()
            })
        })?;
        if !is_w(x.root(), "document") {
            return Err(gostd::Error::of(
                self.opc.wrong_root(MAIN_KIND, &part, "document"),
            ));
        }
        Ok((name, x))
    }
}

gostd::sentinel! {
    /// ErrNoDocument is the cause of every missing main document failure
    /// (errors.Is); the error's message names the part.
    pub fn err_no_document = "package has no word/document.xml"
}

/// noDocument is the failure of a package that lacks name, its main
/// document part.
pub(crate) fn no_document(name: &str) -> gostd::Error {
    gostd::Error::of(PackageError {
        msg: format!("package has no {name}"),
        err: err_no_document(),
    })
}

impl Package {
    /// DocumentXML returns the main document part's bytes.
    pub fn document_xml(&self) -> std::result::Result<Vec<u8>, gostd::Error> {
        let name = self.document_part_name();
        self.get(&name).ok_or_else(|| no_document(&name))
    }

    /// SiblingPart returns the part named file in the main document part's
    /// directory ("word/styles.xml" for "styles.xml").
    pub fn sibling_part(&self, file: &str) -> String {
        match self.document_part_name().rsplit_once('/') {
            None => file.to_string(),
            Some((dir, _)) => format!("{dir}/{file}"),
        }
    }
}

/// RelsPartFor returns the relationships part of a part
/// ("word/_rels/document.xml.rels" for "word/document.xml").
pub fn rels_part_for(part: &str) -> String {
    match part.rsplit_once('/') {
        None => format!("_rels/{part}.rels"),
        Some((dir, file)) => format!("{dir}/_rels/{file}.rels"),
    }
}

/// ResolveRelTarget resolves a relationship target relative to the
/// directory of the part that owns the relationship ("media/image1.png"
/// from "word/document.xml" is "word/media/image1.png"); an absolute target
/// drops its leading slash. "." segments and empty segments are skipped,
/// ".." removes the previous segment.
pub fn resolve_rel_target(source_part: &str, target: &str) -> String {
    if let Some(abs) = target.strip_prefix('/') {
        return abs.to_string();
    }
    let mut segs: Vec<&str> = source_part
        .rsplit_once('/')
        .map_or(Vec::new(), |(dir, _)| dir.split('/').collect());
    for s in target.split('/') {
        match s {
            "" | "." => {}
            ".." => {
                segs.pop();
            }
            _ => segs.push(s),
        }
    }
    segs.join("/")
}

/// Relationship is one Relationship element of a relationships part, its
/// attributes as written (no defaults applied).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Relationship {
    pub id: String,
    pub type_: String,
    pub target: String,
    pub target_mode: String,
    pub has_id: bool,
    pub has_type: bool,
    pub has_target: bool,
}

impl Relationship {
    /// External reports whether the relationship targets an external resource.
    pub fn external(&self) -> bool {
        self.target_mode == "External"
    }
}

impl Package {
    /// Rels parses the relationships part of part, returning nil when it is
    /// absent or not well formed. Every element whose local name is
    /// Relationship counts, in document order. The package parses each
    /// relationships part once; callers share the slice and must not modify
    /// it.
    pub fn rels(&self, part: &str) -> Rc<Vec<Relationship>> {
        let parsed = self.rels.borrow().get(part).cloned();
        if let Some(rels) = parsed {
            return rels;
        }
        let rels = Rc::new(self.parse_rels(part));
        self.rels
            .borrow_mut()
            .insert(part.to_string(), rels.clone());
        rels
    }

    /// parseRels returns the relationships of part, or nil when absent or not well formed.
    pub(crate) fn parse_rels(&self, part: &str) -> Vec<Relationship> {
        let Some(x) = self.part(&rels_part_for(part)) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        x.doc.node().walk(&mut |n| {
            if is_local(n, "Relationship") {
                let (id, type_, target) = (attr(n, "Id"), attr(n, "Type"), attr(n, "Target"));
                out.push(Relationship {
                    has_id: id.is_some(),
                    has_type: type_.is_some(),
                    has_target: target.is_some(),
                    id: id.unwrap_or_default().into_owned(),
                    type_: type_.unwrap_or_default().into_owned(),
                    target: target.unwrap_or_default().into_owned(),
                    target_mode: attr_or(n, "TargetMode").into_owned(),
                });
            }
            true
        });
        out
    }

    /// RelTargets maps relationship ids of the main document part to their
    /// targets as written; a later duplicate id wins. The map is built once
    /// and shared: callers must not modify it.
    pub fn rel_targets(&self) -> Rc<BTreeMap<String, String>> {
        let built = self.rel_targets.borrow().clone();
        if let Some(targets) = built {
            return targets;
        }
        let mut out = BTreeMap::new();
        for r in self.rels(&self.document_part_name()).iter() {
            if r.has_id && r.has_target {
                out.insert(r.id.clone(), r.target.clone());
            }
        }
        let out = Rc::new(out);
        *self.rel_targets.borrow_mut() = Some(out.clone());
        out
    }

    /// PartOf returns the name of the parsed part whose tree holds n, and
    /// false when n is in none of them (a private copy, such as a settled
    /// view's).
    pub fn part_of(&self, n: Node) -> Option<String> {
        let root = std::iter::successors(Some(n), |a| a.parent()).last()?;
        let parsed: Vec<(String, Rc<XML>)> = self
            .xml
            .borrow()
            .iter()
            .map(|(k, x)| (k.clone(), x.clone()))
            .collect();
        parsed
            .into_iter()
            .find(|(_, x)| x.doc.node() == root)
            .map(|(name, _)| name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rel_target_resolution() {
        for (source, target, want) in [
            ("word/document.xml", "media/a.png", "word/media/a.png"),
            ("word/document.xml", "../customXml/x.xml", "customXml/x.xml"),
            ("word/document.xml", "/word/x.xml", "word/x.xml"),
            ("document.xml", "./a//b.xml", "a/b.xml"),
            ("word/document.xml", "../../x", "x"),
        ] {
            assert_eq!(
                resolve_rel_target(source, target),
                want,
                "{source} {target}"
            );
        }
        assert_eq!(
            rels_part_for("word/document.xml"),
            "word/_rels/document.xml.rels"
        );
        assert_eq!(rels_part_for("doc.xml"), "_rels/doc.xml.rels");
    }

    #[test]
    fn zip_errors() {
        let err = gostd::zip::err_checksum();
        let got = zip_error(&gostd::errorf!(wrap err; "x: {}", err));
        assert_eq!(got.to_string(), "package I/O failed: Invalid checksum");
        assert!(got.is(&err));
        assert_eq!(
            zip_error(&gostd::errorf!("boom")).to_string(),
            "not a DOCX package: boom"
        );
        assert!(no_document("a.xml").is(&err_no_document()));
    }
}
