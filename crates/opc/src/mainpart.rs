use crate::*;
use gostd::errors::PathError;
use gostd::{Error, ErrorValue, Result};
use ooxml_ctypes as ctypes;

/// MainDocument is the kind word of a main part whose format is not
/// named: MainPartError then says the package names no main document.
pub const MAIN_DOCUMENT: &str = "main document";

impl Package {
    /// MainPart returns the name of the package's one main part: the target
    /// of its one internal package relationship of a type in relTypes
    /// (ctypes.RelOfficeDocument, Transitional or Strict, or Visio's
    /// ctypes.RelDocument), which the package must hold. It is the one
    /// resolver of the main part (rule R7, rulings B67 and C-batch3-8), for
    /// the four tools and for Recognise, so recognising a file and opening it
    /// cannot disagree about which part is the main one. kind names the part
    /// in words ("document", "presentation", "workbook", "Visio document", or
    /// MainDocument). Package relationships that cannot be read are Rels'
    /// error; none or several main relationships, a target that names no part
    /// and one the package does not hold are a *MainPartError of kind. An
    /// external relationship names no part and is not counted. Part names
    /// compare without ASCII case (PartKey); the name returned is the one the
    /// relationship gives.
    pub fn main_part(&self, kind: &str, rel_types: &[&str]) -> Result<String> {
        self.main_part_of(kind, &self.rels("/")?.all(), rel_types)
    }

    /// MainPartOf is MainPart over package relationships the caller read
    /// itself: docx reads a relationships part in UTF-16, which Rels does not.
    pub fn main_part_of(
        &self,
        kind: &str,
        rels: &[Relationship],
        rel_types: &[&str],
    ) -> Result<String> {
        let fail = |e: MainPartError| {
            Error::of(MainPartError {
                kind: kind.into(),
                ..e
            })
        };
        let mut main = rels
            .iter()
            .filter(|r| !r.external() && rel_types.iter().any(|want| ctypes::is(&r.type_, want)));
        let Some(first) = main.next() else {
            return Err(Error::of(self.disagreement(MainPartError {
                kind: kind.into(),
                ..Default::default()
            })));
        };
        let name = resolve_target("/", first).and_then(|name| match name.as_str() {
            "/" => Err(gostd::errorf!(
                "opc: relationship {} names no part",
                first.id
            )),
            _ => Ok(name),
        });
        let name = name.map_err(|e| {
            fail(MainPartError {
                err: Some(e),
                ..Default::default()
            })
        })?;
        let more = main.count() as i64;
        if more > 0 {
            let rel = if kind == MAIN_DOCUMENT {
                "main-document"
            } else {
                ctypes::last(&first.type_)
            };
            return Err(fail(MainPartError {
                name,
                several: more + 1,
                rel: rel.into(),
                ..Default::default()
            }));
        }
        if !self.has(&name) {
            return Err(fail(MainPartError {
                name,
                err: Some(err_no_part()),
                ..Default::default()
            }));
        }
        Ok(name)
    }
}

/// stated is what a main part is, for a reader: its kind word in
/// MainPartError, and the phrase StatesOther gives.
pub(crate) struct Stated {
    pub(crate) kind: &'static str,
    pub(crate) phrase: &'static str,
}

/// statedForms gives the words for each format of ctypes.FormatOf.
pub(crate) fn stated_forms(format: &str) -> Option<Stated> {
    let (kind, phrase) = match format {
        "docx" => ("document", "a word-processing document (docx)"),
        "pptx" => ("presentation", "a presentation (pptx)"),
        "xlsx" => ("workbook", "a spreadsheet workbook (xlsx)"),
        "vsdx" => ("Visio document", "a Visio drawing (vsdx)"),
        _ => return None,
    };
    Some(Stated { kind, phrase })
}

impl Package {
    /// StatesOther says, in one clause, which other kind of document the
    /// package states its main part is, when the tool asked for a main part
    /// of kind: "the package states its main part is a spreadsheet workbook
    /// (xlsx)". It is "" when the package states kind, or no format the
    /// generated table knows. It explains a refusal; it never changes one.
    pub fn states_other(&self, kind: &str) -> String {
        let format = self.format("").unwrap_or_default();
        match stated_forms(&format) {
            Some(s) if s.kind != kind => {
                format!("the package states its main part is {}", s.phrase)
            }
            _ => String::new(),
        }
    }

    /// disagreement returns e with what the package states its main part is
    /// instead, when that is another kind than e's (StatesOther).
    pub(crate) fn disagreement(&self, mut e: MainPartError) -> MainPartError {
        if e.kind != MAIN_DOCUMENT {
            e.states = self.states_other(&e.kind);
        }
        e
    }

    /// WrongRoot is the error for the main part called name, of kind, whose
    /// root element is not root, with what the package states the part is
    /// instead (StatesOther).
    pub fn wrong_root(&self, kind: &str, name: &str, root: &str) -> MainPartError {
        self.disagreement(MainPartError {
            kind: kind.into(),
            name: name.into(),
            root: root.into(),
            ..Default::default()
        })
    }
}

/// UnrecognisedError is a usable package whose format cannot be stated
/// (Recognise): its main part has no readable content type, or one that
/// is not in the generated table. The remedy is to name the format.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct UnrecognisedError {
    /// Path is the file, as the caller gave it.
    pub path: String,
    /// Why says what is missing or not known.
    pub why: String,
}

impl ErrorValue for UnrecognisedError {
    fn message(&self) -> String {
        format!("opc: {}", self.explain().unwrap_or_default())
    }
    fn explain(&self) -> Option<String> {
        Some(format!(
            "cannot recognise the format of {}: {}; name the format",
            self.path, self.why
        ))
    }
}

/// Recognise returns the format ("docx", "pptx", "xlsx" or "vsdx") of the
/// file at path, from what the package states about itself and nothing
/// else: the content type of its one main part (MainPart), looked up in
/// the table generated from Office-authored files (ctypes.FormatOf). It
/// never looks at the file's extension, at part names or at a part's
/// content, and has no fallback. It reads the zip directory and two small
/// parts, under DefaultLimits. A file that is not a package, trips a
/// limit or names no one main part is the error every tool gives for it;
/// a package whose main content type cannot be stated is an
/// *UnrecognisedError; a file that cannot be read is the file system's
/// error.
pub fn recognise(path: &str) -> Result<String> {
    let p = open(path).map_err(|e| e.find::<PathError>().unwrap_or(e))?;
    let format = p.format(path);
    p.close()?;
    format
}

/// maxShownType is how many bytes of a content type a message shows.
pub(crate) const MAX_SHOWN_TYPE: usize = 200;

impl Package {
    /// format is Recognise of the open package, which path names.
    pub(crate) fn format(&self, path: &str) -> Result<String> {
        let main = self.main_part(
            MAIN_DOCUMENT,
            &[ctypes::REL_OFFICE_DOCUMENT, ctypes::REL_DOCUMENT],
        )?;
        let unrecognised = |why: String| {
            Err(Error::of(UnrecognisedError {
                path: path.into(),
                why,
            }))
        };
        if let Err(e) = self.registers_types() {
            return match e.with_as(|c: &ContentTypesError| c.detail()) {
                Some(why) if !e.is(&err_limit()) => unrecognised(why),
                _ => Err(e),
            };
        }
        let typ = self.content_types()?.lookup(&main).unwrap_or_default();
        if typ.is_empty() {
            let main = main.strip_prefix('/').unwrap_or(&main);
            return unrecognised(format!(
                "the content types stream [Content_Types].xml gives the main part {main} no type"
            ));
        }
        if let Some(format) = ctypes::format_of(&typ) {
            return Ok(format.to_string());
        }
        let mut shown = typ.to_string();
        if shown.len() > MAX_SHOWN_TYPE {
            shown.truncate(shown.floor_char_boundary(MAX_SHOWN_TYPE));
            shown.push_str("...");
        }
        unrecognised(format!(
            "the main part's content type is `{shown}`, which is not one this tool knows"
        ))
    }
}
