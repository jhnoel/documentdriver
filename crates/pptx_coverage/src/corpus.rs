use crate::decode::{from_json, unmarshal};
use crate::*;
use gostd::errorf;
use gostd::errors::PathError;
use ooxml_tree::Node;
use pptx_derive::{DML, MC, PML, child, is, select_branch};
use std::collections::{BTreeMap, HashMap};

/// Counts are occurrence counts of universe paths in a corpus.
#[derive(Clone, Debug, Default, PartialEq, Eq, godrive::ToJson)]
pub struct Counts {
    /// Corpus describes what was counted.
    #[tag(json = "corpus")]
    pub corpus: String,
    #[tag(json = "decks")]
    pub decks: i64,
    /// Missing are listed decks not found on disk; Unreadable failed to
    /// open or parse.
    #[tag(json = "missing")]
    pub missing: i64,
    #[tag(json = "unreadable")]
    pub unreadable: i64,
    #[tag(json = "slides")]
    pub slides: i64,
    #[tag(json = "objects")]
    pub objects: i64,
    /// Paths counts each universe path: elements by occurrence, attributes
    /// by occurrence. Paths under a factored type count under its
    /// pseudo-root, summed over every position.
    #[tag(json = "paths")]
    pub paths: BTreeMap<String, i64>,
    /// ObjectPaths are the counts found in objects (shapes, connectors,
    /// groups, pictures, graphic frames, content parts), without
    /// slide-level context, layouts, masters, presentation and themes.
    #[tag(json = "object_paths")]
    pub object_paths: BTreeMap<String, i64>,
    /// Values counts the values of enumerated attributes, by path.
    #[tag(json = "values")]
    pub values: BTreeMap<String, BTreeMap<String, i64>>,
    /// Outside counts elements and attributes found where the universe has
    /// no item: extensions in other namespaces, mc:AlternateContent
    /// wrappers, content below recursive items and schema violations. Only
    /// the outermost unknown element of a subtree is counted.
    #[tag(json = "outside")]
    pub outside: BTreeMap<String, i64>,
}

from_json!(Counts, "coverage.Counts", {
    "corpus" => corpus, "decks" => decks, "missing" => missing, "unreadable" => unreadable, "slides" => slides, "objects" => objects,
    "paths" => paths, "object_paths" => object_paths, "values" => values, "outside" => outside,
});

/// One line of the manifest.
#[derive(Default)]
struct ManifestEntry {
    source: String,
    path: String,
    native: bool,
}

from_json!(ManifestEntry, r#"struct { Source string "json:\"source\""; Path string "json:\"path\""; Native bool "json:\"powerpoint_native\"" }"#, {
    "source" => source, "path" => path, "powerpoint_native" => native,
});

/// The longest line of the manifest, with its end.
const MAX_LINE: usize = 1 << 20;

/// NativeDecks lists the PowerPoint-native decks of the manifest, resolved
/// under corpus/repos.
pub fn native_decks(manifest: &str, corpus: &str) -> gostd::Result<Vec<String>> {
    let b = read_file(manifest)?;
    let mut out = Vec::new();
    for line in b.split(|&c| c == b'\n') {
        if line.len() >= MAX_LINE {
            return Err(errorf!("bufio.Scanner: token too long"));
        }
        let line = gostd::strings::bytes::trim_space(line);
        if line.is_empty() {
            continue;
        }
        let mut e = ManifestEntry::default();
        unmarshal(line, &mut e)?;
        if e.native {
            out.push(gostd::path::join(&[corpus, "repos", &e.source, &e.path]));
        }
    }
    out.sort();
    Ok(out)
}

/// counter walks parts against the universe.
pub(crate) struct Counter<'a> {
    items: HashMap<&'a str, &'a Item>,
    c: Counts,
    /// inside an object
    obj: bool,
}

/// Adds one to the count of path.
fn increment(m: &mut BTreeMap<String, i64>, path: &str) {
    match m.get_mut(path) {
        Some(n) => *n += 1,
        None => {
            m.insert(path.to_string(), 1);
        }
    }
}

impl Counter<'_> {
    /// outside counts an element or attribute the universe has no item for.
    pub(crate) fn outside(&mut self, path: &str) {
        increment(&mut self.c.outside, path);
    }

    /// count increments the path's total and object counts.
    pub(crate) fn count(&mut self, path: &str) {
        increment(&mut self.c.paths, path);
        if self.obj {
            increment(&mut self.c.object_paths, path);
        }
    }
}

/// CountCorpus counts universe paths in the given decks: every object on
/// every slide (objects in groups included, the mc:AlternateContent branch
/// the read model projects), the slide-level items of slides, the colour
/// map overrides of layouts, the colour map and text styles of masters,
/// the slide size and default text style of the presentation, and the
/// colour, font and format schemes of themes. Layout and master
/// placeholders are not counted as objects.
pub fn count_corpus(u: &Universe, decks: &[String], label: &str) -> gostd::Result<Counts> {
    let mut k = Counter {
        items: u.by_path(),
        c: Counts {
            corpus: label.to_string(),
            ..Counts::default()
        },
        obj: false,
    };
    for d in decks {
        if std::fs::metadata(d).is_err() {
            k.c.missing += 1;
        } else if k.deck(d).is_err() {
            k.c.unreadable += 1;
        } else {
            k.c.decks += 1;
        }
    }
    Ok(k.c)
}

impl Counter<'_> {
    /// deck counts universe paths in the deck file at path.
    pub(crate) fn deck(&mut self, path: &str) -> gostd::Result<()> {
        let zr = gostd::zip::Reader::open_file(path)?;
        let mut docs = Vec::new();
        for f in &zr.file {
            let n = f.header.name_str();
            if !n.starts_with("ppt/") || !n.ends_with(".xml") || n.contains("_rels/") {
                continue;
            }
            if !matches!(
                gostd::path::dir(&n).as_str(),
                "ppt" | "ppt/slides" | "ppt/slideLayouts" | "ppt/slideMasters" | "ppt/theme"
            ) {
                continue;
            }
            let b = f.read_all()?;
            docs.push(ooxml_tree::parse(&b).map_err(|e| errorf!(wrap e; "{n}: {e}"))?);
        }
        // Count only after every part parsed, so an unreadable deck adds
        // nothing.
        for doc in docs {
            let Some(root) = doc.root() else { continue };
            if is(root, PML, "sld") {
                self.c.slides += 1;
                self.walk(root, "");
            } else if is(root, PML, "sldLayout") {
                self.sub(root, "p:sldLayout", "clrMapOvr");
            } else if is(root, PML, "sldMaster") {
                self.sub(root, "p:sldMaster", "clrMap");
                self.sub(root, "p:sldMaster", "txStyles");
            } else if is(root, PML, "presentation") {
                self.sub(root, "p:presentation", "sldSz");
                self.sub(root, "p:presentation", "defaultTextStyle");
            } else if is(root, DML, "theme") {
                let te = child(root, DML, "themeElements");
                self.sub(te, "a:theme/a:themeElements", "clrScheme");
                self.sub(te, "a:theme/a:themeElements", "fontScheme");
                self.sub(te, "a:theme/a:themeElements", "fmtScheme");
            }
        }
        Ok(())
    }

    /// sub counts the first child named local of parent (in parent's own
    /// namespace family) as the root parentPath/prefix:local.
    pub(crate) fn sub(&mut self, parent: impl Into<Option<Node>>, parent_path: &str, local: &str) {
        let Some(parent) = parent.into() else { return };
        if let Some(c) = parent
            .elements_seq()
            .find(|c| c.local() == local && c.space() == parent.space())
        {
            self.walk(c, parent_path);
        }
    }
}

/// qname is an element's or attribute's name with the universe's prefix
/// for its namespace (strict namespaces fold onto transitional ones), or
/// its own prefixed name for namespaces outside the universe.
pub(crate) fn qname(space: &str, local: &str, written: &str) -> String {
    match canonical_prefix(space) {
        Some(p) => format!("{p}:{local}"),
        None => written.to_string(),
    }
}

/// The prefixes of the Strict namespaces.
const STRICT_PREFIX: &[(&str, &str)] = &[
    ("http://purl.oclc.org/ooxml/presentationml/main", "p"),
    ("http://purl.oclc.org/ooxml/drawingml/main", "a"),
    (
        "http://purl.oclc.org/ooxml/officeDocument/relationships",
        "r",
    ),
    ("http://purl.oclc.org/ooxml/officeDocument/sharedTypes", "s"),
];

/// canonicalPrefix returns the universe prefix for a namespace URI.
pub(crate) fn canonical_prefix(uri: &str) -> Option<&'static str> {
    NS_PREFIX
        .iter()
        .chain(STRICT_PREFIX)
        .find(|(ns, _)| *ns == uri)
        .map(|(_, p)| *p)
}

impl Counter<'_> {
    /// walk counts element e found below parentPath, whose own path is
    /// parentPath/qname (or qname alone when parentPath is "").
    pub(crate) fn walk(&mut self, e: Node, parent_path: &str) {
        if is(e, MC, "AlternateContent") {
            self.outside(&join(parent_path, "mc:AlternateContent"));
            if let Some(b) = select_branch(e).node {
                for c in b.elements_seq() {
                    self.walk(c, parent_path);
                }
            }
            return;
        }
        let path = join(parent_path, &qname(e.space(), e.local(), e.name()));
        let Some(&it) = self.items.get(path.as_str()) else {
            self.outside(&path);
            return;
        };
        if parent_path.is_empty() && OBJECT_ELEMS.contains(&path.as_str()) {
            self.c.objects += 1;
            let was = std::mem::replace(&mut self.obj, true);
            self.walk_item(e, &path, it);
            self.obj = was;
        } else {
            self.walk_item(e, &path, it);
        }
    }

    /// Counts element e, which is the item it at path, and its content.
    fn walk_item(&mut self, e: Node, path: &str, it: &Item) {
        self.count(path);
        if it.object {
            // An object in a group or shape tree: counted again as a root.
            self.walk(e, "");
            return;
        }
        if it.recursive || !it.stop.is_empty() {
            return;
        }
        let mut base = path;
        if !it.factored.is_empty() {
            base = &it.factored;
            self.count(base);
        }
        for a in e.attrs() {
            if a.name == "xmlns" || a.name.starts_with("xmlns:") {
                continue;
            }
            let an = match a.name.split_once(':') {
                Some((pfx, local)) => {
                    qname(e.lookup_prefix(pfx).unwrap_or_default(), local, a.name)
                }
                None => a.name.to_string(),
            };
            let ap = format!("{base}/@{an}");
            let Some(ai) = self.items.get(ap.as_str()) else {
                self.outside(&ap);
                continue;
            };
            let listed = !ai.enum_.is_empty();
            self.count(&ap);
            if listed {
                increment(self.c.values.entry(ap).or_default(), &a.value);
            }
        }
        let any = format!("{base}/*");
        let has_any = self.items.contains_key(any.as_str());
        for c in e.elements_seq() {
            if has_any
                && !self
                    .items
                    .contains_key(join(base, &qname(c.space(), c.local(), c.name())).as_str())
            {
                // Content of an xsd:any (extension bodies, graphic data).
                self.count(&any);
                continue;
            }
            self.walk(c, base);
        }
    }
}

/// join appends name to parent with a slash.
pub(crate) fn join(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_string()
    } else {
        format!("{parent}/{name}")
    }
}

/// LoadCounts reads a counts file; a missing file gives empty counts.
pub fn load_counts(path: &str) -> gostd::Result<Counts> {
    match load_json(path) {
        Err(e)
            if e.with_as(|e: &PathError| e.err.kind() == std::io::ErrorKind::NotFound)
                == Some(true) =>
        {
            Ok(Counts::default())
        }
        r => r,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A slide with elements in a namespace the universe has no item for,
    /// at slide level and inside a shape.
    const OUTSIDE_SLIDE: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:x="urn:example:outside">
<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>
<p:sp><p:nvSpPr><p:cNvPr id="2" name="A"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/><x:unknown/></p:sp>
</p:spTree></p:cSld><x:unknown/></p:sld>"#;

    /// Counts a deck that holds one slide.
    fn count_slide(name: &str, slide: &str) -> Counts {
        let u = load_universe(&format!(
            "{}/../../eval/coverage/{UNIVERSE_FILE}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        let mut zw = gostd::zip::Writer::new(Vec::new());
        zw.create("ppt/slides/slide1.xml").unwrap();
        std::io::Write::write_all(&mut zw, slide.as_bytes()).unwrap();
        zw.close().unwrap();
        let path =
            std::env::temp_dir().join(format!("pptx-coverage-{}-{name}.pptx", std::process::id()));
        std::fs::write(&path, zw.into_inner()).unwrap();
        let c = count_corpus(
            &u,
            &[
                path.to_str().unwrap().to_string(),
                "absent.pptx".to_string(),
            ],
            "",
        )
        .unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!((c.decks, c.missing, c.unreadable, c.slides), (1, 1, 0, 1));
        c
    }

    /// counter.walk goes one level deeper per element, and again per object
    /// in a group, as deep as the tokenizer allows.
    #[test]
    fn count_deep_groups() {
        let groups = ooxml_tree::MAX_DEPTH as usize - 8;
        let head = r#"<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:spTree>"#;
        let sp = r#"<p:sp><p:txBody><a:p><a:r><a:t>deep</a:t></a:r></a:p></p:txBody></p:sp>"#;
        let slide = format!(
            "{head}{}{sp}{}</p:spTree></p:cSld></p:sld>",
            "<p:grpSp>".repeat(groups),
            "</p:grpSp>".repeat(groups)
        );
        assert_eq!(count_slide("deep", &slide).objects, groups as i64 + 1);
    }

    #[test]
    fn count_outside() {
        let c = count_slide("outside", OUTSIDE_SLIDE);
        assert_eq!(
            c.outside,
            BTreeMap::from([
                ("p:sld/x:unknown".to_string(), 1),
                ("p:sp/x:unknown".to_string(), 1)
            ])
        );
        assert_eq!(c.object_paths.get("p:sp/p:nvSpPr/p:cNvPr/@name"), Some(&1));
        assert_eq!(c.object_paths.get("p:sld"), None);
    }
}
