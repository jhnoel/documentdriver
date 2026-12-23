use crate::*;
use gostd::strings;
use ooxml_ctypes as ctypes;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// relationship is one relationship of a source part.
#[derive(Clone)]
pub(crate) struct Relationship {
    pub(crate) id: String,
    pub(crate) rel_type: String,
    /// resolved part name; "" when external
    pub(crate) target: String,
    pub(crate) external: bool,
    /// the Relationship element
    pub(crate) el: Rc<Element>,
}

/// pkg is a package being checked: its entries by zip name, the parsed XML
/// parts, the content types and the relationships read so far.
pub(crate) struct Pkg {
    /// the package as read
    pub(crate) archive: Rc<Archive>,
    /// entry names in zip order, duplicates included
    pub(crate) names: Vec<String>,
    /// the archive's entry by name; a later duplicate wins
    pub(crate) data: HashMap<String, usize>,
    /// lowercased name -> the first entry with it
    pub(crate) lower: HashMap<String, String>,
    /// extension -> content type
    pub(crate) defaults: HashMap<String, String>,
    /// "/lowercased part name" -> content type
    pub(crate) overrides: HashMap<String, String>,
    pub(crate) rels: RefCell<HashMap<String, Rc<Vec<Relationship>>>>,
    /// what was found, with the parsed XML parts (docs; a malformed part
    /// has none)
    pub(crate) findings: Rc<Findings>,
    pub(crate) model: Rc<ContentModel>,
}

impl Pkg {
    /// add records an "integrity: " finding located at els (none: the part
    /// as a whole).
    pub(crate) fn add(&self, part: &str, message: &str, els: &[Rc<Element>]) {
        self.findings
            .add_at(part, &format!("integrity: {message}"), els);
    }
}

/// fault is a finding of a check, located at the elements it is about.
#[derive(Clone, Default)]
pub(crate) struct Fault {
    pub(crate) message: String,
    pub(crate) els: Vec<Rc<Element>>,
}

/// at returns a fault with message and located elements.
pub(crate) fn at(message: impl Into<String>, els: &[Rc<Element>]) -> Fault {
    Fault {
        message: message.into(),
        els: els.to_vec(),
    }
}

impl Pkg {
    /// addFaults records faults found in part.
    pub(crate) fn add_faults(&self, part: &str, faults: &[Fault]) {
        for f in faults {
            self.add(part, &f.message, &f.els);
        }
    }

    /// doc returns the parsed document for part, or nil when unparsed.
    pub(crate) fn doc(&self, part: &str) -> Option<Rc<Document>> {
        self.findings.docs.borrow().get(part).cloned()
    }

    /// contentType returns the content type of a part, from its Override or
    /// its extension's Default.
    pub(crate) fn content_type(&self, part: &str) -> Option<String> {
        if let Some(ct) = self.overrides.get(&format!("/{}", strings::to_lower(part))) {
            return Some(ct.clone());
        }
        let file = part.rsplit('/').next().unwrap_or("");
        let ext = file
            .rfind('.')
            .map_or(String::new(), |i| strings::to_lower(&file[i + 1..]));
        self.defaults.get(&ext).cloned()
    }

    /// relationships returns the relationships of a part in document order;
    /// the first of duplicate ids wins.
    pub(crate) fn relationships(&self, source: &str) -> Rc<Vec<Relationship>> {
        if let Some(found) = self.rels.borrow().get(source).cloned() {
            return found;
        }
        let mut found = Vec::new();
        if let Some(d) = self.doc(&rels_name(source)) {
            let mut seen = HashSet::new();
            for n in d.elements() {
                if !n.is(PKG_RELS_NS, "Relationship") {
                    continue;
                }
                let id = n.attr_or("", "Id").to_string();
                if !seen.insert(id.clone()) {
                    continue;
                }
                let external = n.attr("", "TargetMode").is_some_and(|m| m == "External");
                let target = if external {
                    String::new()
                } else {
                    resolve_target(source, n.attr_or("", "Target"))
                };
                found.push(Relationship {
                    id,
                    rel_type: n.attr_or("", "Type").to_string(),
                    target,
                    external,
                    el: n,
                });
            }
        }
        let found = Rc::new(found);
        self.rels
            .borrow_mut()
            .insert(source.to_string(), found.clone());
        found
    }

    /// targets returns the non-empty internal targets of the relationships of
    /// source whose type matches.
    pub(crate) fn targets(&self, source: &str, match_: &dyn Fn(&str) -> bool) -> Vec<String> {
        let rels = self.relationships(source);
        rels.iter()
            .filter(|r| match_(&r.rel_type) && !r.external && !r.target.is_empty())
            .map(|r| r.target.clone())
            .collect()
    }
}

/// typeIs matches one relationship type exactly.
pub(crate) fn type_is(rel: &str) -> impl Fn(&str) -> bool + '_ {
    move |t| t == rel
}

impl Pkg {
    /// actual returns the stored name of a resolved target (part names are
    /// case-insensitive).
    pub(crate) fn actual(&self, target: &str) -> Option<String> {
        self.lower.get(&strings::to_lower(target)).cloned()
    }

    /// firstTarget returns the stored name of the first target of source's
    /// relationships of a type.
    pub(crate) fn first_target(
        &self,
        source: &str,
        match_: &dyn Fn(&str) -> bool,
    ) -> Option<String> {
        self.actual(self.targets(source, match_).first()?)
    }

    /// adoptedPart returns the part the engine edits for a relationship type:
    /// the related part, or, when the main document has no such relationship,
    /// the part at the name the engine adopts (word/comments.xml). Faults
    /// already latent in an unlinked part are then pre-existing, not
    /// introduced by the edit that links it.
    pub(crate) fn adopted_part(
        &self,
        main: &str,
        match_: &dyn Fn(&str) -> bool,
        file: &str,
    ) -> Option<String> {
        if let Some(target) = self.targets(main, match_).first() {
            return self.actual(target);
        }
        match main.rfind('/') {
            Some(i) if i > 0 => self.actual(&format!("{}/{file}", &main[..i])),
            _ => self.actual(file),
        }
    }
}

/// isXMLName reports whether name ends in .xml or .rels.
pub(crate) fn is_xml_name(name: &str) -> bool {
    let lower = ascii::lower(name);
    lower.ends_with(".xml") || lower.ends_with(".rels")
}

/// partNameFault applies the OPC part-name rules (ECMA-376 Part 2, 6.2.2)
/// to a zip entry name.
pub(crate) fn part_name_fault(name: &str) -> bool {
    if name.is_empty() || name.starts_with('/') || name.contains('\\') {
        return true;
    }
    // A segment that is empty, "." or ".." is empty or ends in a dot.
    name.trim_end_matches('/')
        .split('/')
        .any(|seg| seg.is_empty() || seg.ends_with('.'))
}

/// percentDecode decodes %XX escapes; a result that is not UTF-8 leaves the
/// value as it was.
pub(crate) fn percent_decode(v: &str) -> String {
    let b = v.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Some(c) = hex_byte(&b[i + 1..i + 3])
        {
            out.push(c);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| v.to_string())
}

/// hexByte parses two characters as Rust's u8::from_str_radix(_, 16) does:
/// an optional + and hex digits.
pub(crate) fn hex_byte(s: &[u8]) -> Option<u8> {
    let v = parse_rust_uint(std::str::from_utf8(s).ok()?, 16, 0xFF)?;
    u8::try_from(v).ok()
}

/// resolveTarget returns the part name a relationship of source targets.
pub(crate) fn resolve_target(source: &str, target: &str) -> String {
    let target = percent_decode(target.split('#').next().unwrap_or(""));
    let joined = if let Some(abs) = target.strip_prefix('/') {
        abs.to_string()
    } else {
        match source.rfind('/') {
            Some(i) if i > 0 => format!("{}/{target}", &source[..i]),
            _ => target,
        }
    };
    let mut parts: Vec<&str> = Vec::new();
    for seg in joined.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(seg),
        }
    }
    parts.join("/")
}

/// relsName returns the relationships part of a part ("" for the package).
pub(crate) fn rels_name(part: &str) -> String {
    if part.is_empty() {
        return "_rels/.rels".to_string();
    }
    match part.rfind('/') {
        Some(i) => format!("{}/_rels/{}.rels", &part[..i], &part[i + 1..]),
        None => format!("_rels/{part}.rels"),
    }
}

/// relsSource returns the source part of a relationships part, and false
/// when the name is not one.
pub(crate) fn rels_source(name: &str) -> Option<String> {
    if name == "_rels/.rels" {
        return Some(String::new());
    }
    let (head, file) = name.rsplit_once('/')?;
    let source = file.strip_suffix(".rels")?;
    let dir = head.strip_suffix("_rels")?;
    Some(format!("{dir}{source}"))
}

impl Pkg {
    /// namesMain reports whether the package relationships have an
    /// officeDocument relationship, Transitional or Strict.
    pub(crate) fn names_main(&self) -> bool {
        !self
            .targets("", &type_is(ctypes::REL_OFFICE_DOCUMENT))
            .is_empty()
            || !self
                .targets("", &type_is(&strict_rel(ctypes::REL_OFFICE_DOCUMENT)))
                .is_empty()
    }

    /// mainPart returns the stored name of the main document part the checks
    /// cover: the target of the first Transitional officeDocument
    /// relationship; or, when the package relationships name no main document
    /// at all, the part read and apply take as the main document
    /// (model.DocumentPart), so that validate and the apply gate check the
    /// part an edit changes. It reports false when that part is missing.
    pub(crate) fn main_part(&self) -> Option<String> {
        if let Some(main) = self
            .targets("", &type_is(ctypes::REL_OFFICE_DOCUMENT))
            .first()
        {
            return self.actual(main);
        }
        if self.names_main() {
            return None;
        }
        self.actual(docx_model::DOCUMENT_PART)
    }
}

/// children_of yields the element children of e in document order.
pub(crate) fn children_of(e: &Element) -> impl Iterator<Item = Rc<Element>> {
    std::iter::successors(e.first_el(), |c| c.next_el())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn part_names() {
        for bad in ["", "/a", "a\\b", "a//b", "a/./b", "a/../b", "a/b.", "a./b"] {
            assert!(part_name_fault(bad), "{bad:?}");
        }
        for good in ["a", "a/b.xml", "a/", "a/b//", ".a/..b"] {
            assert!(!part_name_fault(good), "{good:?}");
        }
    }

    #[test]
    fn targets_resolve() {
        for (source, target, want) in [
            ("word/document.xml", "styles.xml", "word/styles.xml"),
            ("word/document.xml", "/word/./a//b.xml#frag", "word/a/b.xml"),
            ("word/document.xml", "../../../x.xml", "x.xml"),
            ("word/document.xml", "a%20b.xml", "word/a b.xml"),
            ("", "word/document.xml", "word/document.xml"),
            ("/a", "b", "b"),
            // Cut short, not hexadecimal, or not UTF-8: left as written.
            ("", "a%2", "a%2"),
            ("", "a%é", "a%é"),
            ("", "%FFx%20", "%FFx%20"),
        ] {
            assert_eq!(
                resolve_target(source, target),
                want,
                "{source:?} {target:?}"
            );
        }
    }

    #[test]
    fn rels_names_round_trip() {
        for (part, rels) in [
            ("", "_rels/.rels"),
            ("a.xml", "_rels/a.xml.rels"),
            ("word/a.xml", "word/_rels/a.xml.rels"),
        ] {
            assert_eq!(rels_name(part), rels);
            assert_eq!(rels_source(rels).as_deref(), Some(part));
        }
        for name in ["bar.rels", "baz/x.rels", "word/_rels/a.xml"] {
            assert_eq!(rels_source(name), None, "{name}");
        }
    }
}
