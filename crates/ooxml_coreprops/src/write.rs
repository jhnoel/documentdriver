use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// PartName is where a new core properties part goes: every
/// Office-authored file of the four corpora that has the part keeps it
/// there, related from the package as "docProps/core.xml".
pub const PART_NAME: &str = "/docProps/core.xml";

/// newPart is a new core properties part with no properties: Office's
/// declaration and root, with the five namespace declarations in Office's
/// order (byte for byte the head of 999 PowerPoint files, such as
/// corpus/repos/open-xml-sdk/test/DocumentFormat.OpenXml.Tests.Assets/
/// assets/TestFiles/mcppt.pptx; 914 Excel files, such as
/// corpus/xlsx/repos/open-xml-sdk/test/DocumentFormat.OpenXml.Tests.Assets/
/// assets/TestFilesValidation/smtClean.xlsx; 1229 Word files, such as
/// corpus/lo/ooxmlimport/tdf124398.docx of DOCX_CORPUS; and all 48 Visio
/// files, such as corpus/vsdx/repos/vsdx-js/tests/DiagramWithStyles.vsdx).
pub(crate) const NEW_PART: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:dcterms=\"http://purl.org/dc/terms/\" xmlns:dcmitype=\"http://purl.org/dc/dcmitype/\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"></cp:coreProperties>";

/// Values are the properties document.set_properties writes, by key (a
/// Writable field's Key); a key that is absent keeps its value. "" writes
/// an empty value.
pub type Values = std::collections::BTreeMap<String, String>;

/// Of returns the Values of document.set_properties's seven fields, in
/// the operation's field order; a nil field is left out.
pub fn of(title: Option<&String>, subject: Option<&String>, creator: Option<&String>, keywords: Option<&String>, description: Option<&String>, category: Option<&String>, content_status: Option<&String>) -> Values {
    todo!()
}

/// writable are the keys document.set_properties writes, in its field
/// order (Of's parameters).
pub(crate) static WRITABLE: &'static [&'static str] = &["title", "subject", "creator", "keywords", "description", "category", "content_status"];

/// AddPart adds a new part of a content type to the package and relates
/// it from the package with a relationship of type relType, each declared
/// in the plan's write set: the format's edit layer, the only code that
/// may add parts (internal/archtest). A layer whose adder relates nothing
/// adds the relationship with Relate.
pub type AddPart = Rc<dyn Fn(&str, &[u8], &str, &str) -> std::result::Result<(), gostd::Error>>;

/// Relate adds a relationship of type relType from the package to part
/// name, declaring the package relationships part in w.
pub fn relate(pkg: &Rc<opc::Package>, w: &ooxml_edit::Workspace, rel_type: &str, name: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// Check returns the first value that cannot be written: a key that is
/// not a writable property, or a value XML cannot hold. path is the key.
pub fn check(v: &std::collections::BTreeMap<String, String>) -> (String, String, bool) {
    todo!()
}

/// field returns the field of key, or nil.
pub(crate) fn field(key: &str) -> Option<Field> {
    todo!()
}

/// Set writes the values into pkg's core properties through w, the
/// format's core workspace, adding the part (with addPart), its content
/// type and its package relationship when the package has none. A value
/// the part already holds writes nothing, so sending read's values back
/// changes nothing; nothing is declared until something changes. It
/// returns whether anything changed. Failures are *cli.Error:
/// invalid_operation for a value Check refuses, unreadable_target when
/// the part (or the property's element) cannot be read or the package
/// cannot take a new part, each with the key as its path where one
/// property is at fault. Core properties that cannot be read (an
/// *UnreadableError) are refused at the operation with Refused as the
/// message and what is wrong with the part as the detail.
pub fn set(pkg: &Rc<opc::Package>, w: &Rc<ooxml_edit::Workspace>, v: &std::collections::BTreeMap<String, String>, add_part: &mut dyn FnMut(&str, &[u8], &str, &str) -> std::result::Result<(), gostd::Error>) -> std::result::Result<bool, gostd::Error> {
    todo!()
}

/// create adds an empty core properties part at PartName, registered and
/// related from the package, and returns its name. It refuses before any
/// change when the content types stream cannot register it, the package
/// relationships cannot be read, or the name is taken by a part the
/// package does not relate as its core properties.
pub(crate) fn create(pkg: &Rc<opc::Package>, add_part: &mut dyn FnMut(&str, &[u8], &str, &str) -> std::result::Result<(), gostd::Error>) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// refuse is document.set_properties's refusal of core properties that
/// cannot be read (err, an *UnreadableError): unreadable_target at the
/// operation, Refused as its message and what is wrong as its detail.
pub(crate) fn refuse(err: Option<&gostd::Error>) -> std::result::Result<(), gostd::Error> {
    todo!()
}
