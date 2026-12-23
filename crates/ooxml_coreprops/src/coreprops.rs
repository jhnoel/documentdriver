use crate::*;
use gostd::{ErrorValue, Result};
use ooxml_tree::{Document, Node};
use std::collections::BTreeMap;
use std::rc::Rc;

/// The namespaces of the core properties part, as Office declares them on
/// its root.
pub const NS_CORE: &str = "http://schemas.openxmlformats.org/package/2006/metadata/core-properties";

pub const NSDC: &str = "http://purl.org/dc/elements/1.1/";

pub const NSDC_TERMS: &str = "http://purl.org/dc/terms/";

pub const NSDCMI_TYPE: &str = "http://purl.org/dc/dcmitype/";

pub const NSXSI: &str = "http://www.w3.org/2001/XMLSchema-instance";

/// Field is one core property: its key in read and plans (cli.Snake of the
/// element's local name), its element, and whether
/// document.set_properties writes it.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Field {
    pub key: &'static str,
    pub space: &'static str,
    pub prefix: &'static str,
    pub local: &'static str,
    pub writable: bool,
}

/// Fields are the core properties read shows, in the order Office writes
/// them (corpus/repos/shapecrawler/ShapeCrawler.Tests/Assets/018.pptx,
/// corpus/xlsx/repos/open-xml-sdk/test/DocumentFormat.OpenXml.Tests.Assets/
/// assets/TestFiles/missingcalcchainpart.xlsx and
/// ooxmlexport/custom-properties.docx of DOCX_CORPUS each list title,
/// subject, creator, keywords, ..., created, modified, category,
/// contentStatus in this order). last_modified_by, revision, created and
/// modified record what an application did, so document.set_properties
/// does not write them; a save sets modified (stamp_modified).
pub static FIELDS: &[Field] = &[
    f("title", NSDC, "dc", "title", true),
    f("subject", NSDC, "dc", "subject", true),
    f("creator", NSDC, "dc", "creator", true),
    f("keywords", NS_CORE, "cp", "keywords", true),
    f("description", NSDC, "dc", "description", true),
    f("last_modified_by", NS_CORE, "cp", "lastModifiedBy", false),
    f("revision", NS_CORE, "cp", "revision", false),
    f("created", NSDC_TERMS, "dcterms", "created", false),
    f("modified", NSDC_TERMS, "dcterms", "modified", false),
    f("category", NS_CORE, "cp", "category", true),
    f("content_status", NS_CORE, "cp", "contentStatus", true),
];

/// Builds an entry of FIELDS. The keys are cli::snake of the local names,
/// which a test checks.
const fn f(
    key: &'static str,
    space: &'static str,
    prefix: &'static str,
    local: &'static str,
    writable: bool,
) -> Field {
    Field {
        key,
        space,
        prefix,
        local,
        writable,
    }
}

/// Props is the read model: each property's value, present only when the
/// part holds its element (and the element holds text only). Get and
/// Pairs read it by key.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Props {
    pub(crate) values: BTreeMap<&'static str, String>,
}

impl Props {
    /// Get returns the value of the property key and whether the part holds
    /// it.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(String::as_str)
    }

    /// Len returns the number of properties present.
    pub fn len(&self) -> i64 {
        self.values.len() as i64
    }

    /// Reports whether no property is present.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// Pairs returns the present properties as key and value, in Fields
    /// order.
    pub fn pairs(&self) -> Vec<(&'static str, &str)> {
        FIELDS
            .iter()
            .filter_map(|f| Some((f.key, self.get(f.key)?)))
            .collect()
    }

    /// Map returns the present properties by key (a new map).
    pub fn map(&self) -> BTreeMap<&'static str, String> {
        self.values.clone()
    }
}

/// Note is a fact read could not derive: the part (without a leading
/// slash, as read shows parts) and why.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Note {
    pub at: String,
    pub reason: String,
}

/// The one wording of core properties that cannot be read, in every
/// tool (rules R6 and R7): read's note starts with LeftOut and goes on
/// with what is wrong; document.set_properties's refusal has Refused as
/// its message and what is wrong as its detail.
pub const LEFT_OUT: &str = "the document's properties cannot be read and are left out: ";

pub const REFUSED: &str =
    "the document's properties cannot be read, so document.set_properties cannot set them";

/// UnreadableError is core properties that cannot be read: the package
/// relationships do not locate one part that is in the package, or the
/// part is not a well-formed cp:coreProperties. It is a cli.Explainer:
/// Explain (and Error) is Detail, what is wrong in words, naming parts
/// as read shows them and never the engine's error chain; Unwrap keeps
/// the cause for errors.Is (a safety limit).
#[derive(Clone, Debug, Default)]
pub struct UnreadableError {
    /// At is where the fault is, as read shows parts: the core
    /// properties part, or _rels/.rels when the package relationships
    /// do not locate one.
    pub at: String,
    /// Detail says what is wrong.
    pub detail: String,
    /// Err is the cause, or nil.
    pub err: Option<gostd::Error>,
}

impl gostd::ErrorValue for UnreadableError {
    fn message(&self) -> String {
        self.detail.clone()
    }
    fn unwrap_errors(&self) -> Vec<gostd::Error> {
        self.err.iter().cloned().collect()
    }
    fn explain(&self) -> Option<String> {
        Some(self.detail.clone())
    }
}

/// relsName is the package relationships part as read shows parts.
pub(crate) const RELS_NAME: &str = "_rels/.rels";

/// relsFault returns the UnreadableError at the package relationships
/// saying detail, caused by err.
pub(crate) fn rels_fault(detail: &str, err: Option<&gostd::Error>) -> UnreadableError {
    UnreadableError {
        at: RELS_NAME.to_string(),
        detail: detail.to_string(),
        err: err.cloned(),
    }
}

/// Locate returns the name of the core properties part: the target of
/// the package's one internal relationship of the OPC core-properties
/// type (or, when it has none, of its one relationship of another
/// spelling ending in /core-properties), or "" when there is none. It
/// fails with an *UnreadableError when the package relationships cannot
/// be read, when there are several, or when the target is not a part of
/// the package.
pub fn locate(pkg: &Rc<opc::Package>) -> Result<String> {
    let fault =
        |detail: &str, err: Option<&gostd::Error>| gostd::Error::of(rels_fault(detail, err));
    let rels = pkg.rels("/").map_err(|e| {
        fault(
            &format!(
                "the package relationships cannot be read: {}",
                cli::explain(&e)
            ),
            Some(&e),
        )
    })?;
    let (mut exact, mut other) = (Vec::new(), Vec::new());
    for r in rels.all() {
        if r.external() {
            continue;
        }
        if r.type_ == ooxml_ctypes::REL_METADATA_CORE_PROPERTIES {
            exact.push(r);
        } else if ooxml_ctypes::is(&r.type_, ooxml_ctypes::REL_METADATA_CORE_PROPERTIES) {
            other.push(r);
        }
    }
    let found = if exact.is_empty() { other } else { exact };
    let rel = match found.as_slice() {
        [] => return Ok(String::new()),
        [r] => r,
        _ => {
            let detail = format!(
                "the package has {} relationships to core properties; it may have one",
                found.len()
            );
            return Err(fault(&detail, None));
        }
    };
    let name = rels.target_part(rel).map_err(|e| {
        fault(
            "the package relationship to the core properties names no part",
            Some(&e),
        )
    })?;
    if !pkg.has(&name) {
        let detail = format!(
            "the package relationship to the core properties names {}, which is not in the package",
            trim_slash(&name)
        );
        return Err(fault(&detail, None));
    }
    Ok(name)
}

/// Read returns the package's core properties. ok is false when the
/// package has none or they cannot be read; notes say what was left out
/// (core properties that cannot be read, LeftOut and what is wrong; or a
/// property that cannot be read on its own), so a damaged part never
/// fails the read.
pub fn read(pkg: &Rc<opc::Package>) -> (Props, bool, Vec<Note>) {
    match read_(pkg) {
        Err(e) => {
            let u = unreadable_of(&e);
            (
                Props::default(),
                false,
                vec![Note {
                    at: u.at,
                    reason: format!("{LEFT_OUT}{}", u.detail),
                }],
            )
        }
        Ok((_, at, _)) if at.is_empty() => (Props::default(), false, Vec::new()),
        Ok((p, at, bad)) => {
            let notes = bad
                .into_iter()
                .map(|reason| Note {
                    at: at.clone(),
                    reason,
                })
                .collect();
            (p, true, notes)
        }
    }
}

/// read locates and reads pkg's core properties: the properties, the
/// part's name as read shows parts ("" when the package has none), and
/// the reasons a property is left out. It fails with an
/// *UnreadableError when they cannot be read.
pub(crate) fn read_(pkg: &Rc<opc::Package>) -> Result<(Props, String, Vec<String>)> {
    let name = locate(pkg)?;
    if name.is_empty() {
        return Ok((Props::default(), String::new(), Vec::new()));
    }
    let doc = part_tree(pkg, &name).map_err(|e| part_fault(&name, &e))?;
    let (p, bad) = from_doc(doc, &name)?;
    Ok((p, trim_slash(&name).to_string(), bad))
}

/// partTree returns the parsed core properties part name of pkg.
pub(crate) fn part_tree(pkg: &Rc<opc::Package>, name: &str) -> Result<Document> {
    pkg.part(name)?.tree()
}

/// partFault returns the UnreadableError of the core properties part
/// name (with its leading slash) that cannot be read or parsed: what is
/// wrong in opc's words (cli.Explain: not well formed at a line, a
/// safety limit, a damaged zip member), naming the part, without the
/// engine's error chain or a byte offset.
pub(crate) fn part_fault(name: &str, err: &gostd::Error) -> gostd::Error {
    let detail = cli::explained(err).unwrap_or_else(|| {
        let e = opc::PartError {
            name: name.to_string(),
            err: err.clone(),
        };
        e.explain().unwrap_or_default()
    });
    gostd::Error::of(UnreadableError {
        at: trim_slash(name).to_string(),
        detail,
        err: Some(err.clone()),
    })
}

/// Parse returns the core properties of a core properties part's bytes,
/// with the reasons for each property left out. It fails with an
/// *UnreadableError (named PartName) when the bytes are not a
/// well-formed cp:coreProperties.
pub fn parse(b: &[u8]) -> Result<(Props, Vec<String>)> {
    let doc = ooxml_tree::parse(b).map_err(|e| part_fault(PART_NAME, &e))?;
    from_doc(doc, PART_NAME)
}

/// fromDoc reads the properties of a parsed core properties part called
/// name (with its leading slash).
pub(crate) fn from_doc(doc: Document, name: &str) -> Result<(Props, Vec<String>)> {
    let root = root_of(doc, name)?;
    let mut p = Props::default();
    let mut bad = Vec::new();
    for f in FIELDS {
        match find(root, f, name) {
            Err(e) => bad.push(format!("{} is left out: {e}", f.key)),
            Ok(Some(e)) => {
                p.values.insert(f.key, e.text().into_owned());
            }
            Ok(None) => {}
        }
    }
    Ok((p, bad))
}

/// rootOf returns the cp:coreProperties root of doc, the part called
/// name, or an *UnreadableError saying it is not one.
pub(crate) fn root_of(doc: Document, name: &str) -> Result<Node> {
    let found = match doc.root() {
        Some(root) if root.is(NS_CORE, "coreProperties") => return Ok(root),
        Some(root) => format!("its root is <{}>", root.name()),
        None => "it has none".to_string(),
    };
    let at = trim_slash(name);
    Err(gostd::Error::of(UnreadableError {
        at: at.to_string(),
        detail: format!("{at} has no cp:coreProperties root ({found})"),
        err: None,
    }))
}

/// find returns the element of field f in root (nil when absent), or
/// what is wrong with it in the part called name: the schema allows one
/// of each, holding text.
pub(crate) fn find(root: Node, f: &Field, name: &str) -> Result<Option<Node>> {
    let mut found = None;
    for e in root.elements_seq() {
        if !e.is(f.space, f.local) {
            continue;
        }
        if found.is_some() {
            gostd::bail!(
                "{} holds more than one {}:{}",
                trim_slash(name),
                f.prefix,
                f.local
            );
        }
        found = Some(e);
    }
    if found.is_some_and(|e| e.has_elements()) {
        gostd::bail!(
            "{}:{} in {} holds elements, not only text",
            f.prefix,
            f.local,
            trim_slash(name)
        );
    }
    Ok(found)
}

/// trimSlash returns a part name without its leading slash.
pub(crate) fn trim_slash(name: &str) -> &str {
    name.strip_prefix('/').unwrap_or(name)
}

/// unreadableOf returns the *UnreadableError in err's chain; every
/// fault read finds is one, and any other error is taken as one at the
/// package relationships, in its explained words.
pub(crate) fn unreadable_of(err: &gostd::Error) -> UnreadableError {
    err.with_as(UnreadableError::clone)
        .unwrap_or_else(|| rels_fault(&cli::explain(err), Some(err)))
}
