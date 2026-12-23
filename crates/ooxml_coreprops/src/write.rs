use crate::*;
use gostd::Result;
use ooxml_tree::Node;
use std::collections::BTreeMap;
use std::rc::Rc;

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
pub type Values = BTreeMap<String, String>;

/// Of returns the Values of document.set_properties's seven fields, in
/// the operation's field order; a nil field is left out.
pub fn of(
    title: Option<&str>,
    subject: Option<&str>,
    creator: Option<&str>,
    keywords: Option<&str>,
    description: Option<&str>,
    category: Option<&str>,
    content_status: Option<&str>,
) -> Values {
    let given = [
        title,
        subject,
        creator,
        keywords,
        description,
        category,
        content_status,
    ];
    WRITABLE
        .iter()
        .zip(given)
        .filter_map(|(k, v)| Some((k.to_string(), v?.to_string())))
        .collect()
}

/// writable are the keys document.set_properties writes, in its field
/// order (Of's parameters).
pub(crate) static WRITABLE: &[&str] = &[
    "title",
    "subject",
    "creator",
    "keywords",
    "description",
    "category",
    "content_status",
];

/// AddPart adds a new part of a content type to the package and relates
/// it from the package with a relationship of type relType, each declared
/// in the plan's write set: the format's edit layer, the only code that
/// may add parts (internal/archtest). A layer whose adder relates nothing
/// adds the relationship with Relate.
pub type AddPart<'a> = dyn FnMut(&str, &[u8], &str, &str) -> Result<()> + 'a;

/// Relate adds a relationship of type relType from the package to part
/// name, declaring the package relationships part in w.
pub fn relate(
    pkg: &Rc<opc::Package>,
    w: &ooxml_edit::Workspace,
    rel_type: &str,
    name: &str,
) -> Result<()> {
    let rels = pkg.rels("/")?;
    w.declare_part(&rels.name());
    rels.add(rel_type, name.trim_start_matches('/'), false)?;
    Ok(())
}

/// Check returns the first value that cannot be written: a key that is
/// not a writable property, or a value XML cannot hold. path is the key.
pub fn check(v: &Values) -> Option<(String, String)> {
    if v.is_empty() {
        return Some((
            "document.set_properties takes at least one property".to_string(),
            String::new(),
        ));
    }
    for f in FIELDS {
        let Some(s) = v.get(f.key) else {
            continue;
        };
        let why = if !f.writable {
            "is recorded by the application that saves the document and is not set by a plan"
        } else if !ooxml_xmlscan::valid_chars(s) {
            "holds a character XML cannot store (a control character other than tab, line feed or carriage return, or invalid UTF-8)"
        } else {
            continue;
        };
        return Some((format!("{} {why}", f.key), f.key.to_string()));
    }
    let unknown = v.keys().find(|k| field(k).is_none())?;
    Some((format!("unknown property {unknown}"), unknown.clone()))
}

/// field returns the field of key, or nil.
pub(crate) fn field(key: &str) -> Option<&'static Field> {
    FIELDS.iter().find(|f| f.key == key)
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
pub fn set(
    pkg: &Rc<opc::Package>,
    w: &Rc<ooxml_edit::Workspace>,
    v: &Values,
    add_part: &mut AddPart<'_>,
) -> Result<bool> {
    if let Some((msg, path)) = check(v) {
        return Err(cli::Error::new(cli::CODE_INVALID_OPERATION, &path, msg).into());
    }
    let mut name = locate(pkg).map_err(|e| refuse(&e))?;
    let mut root = None;
    if !name.is_empty() {
        let doc = w.tree(&name).map_err(|e| refuse(&part_fault(&name, &e)))?;
        root = Some(root_of(doc, &name).map_err(|e| refuse(&e))?);
    }
    // The properties to change, each with its element (None: a new one).
    let mut changes: Vec<(&Field, Option<Node>, &str)> = Vec::new();
    for f in FIELDS {
        let Some(val) = v.get(f.key) else {
            continue;
        };
        let mut e = None;
        if let Some(root) = root {
            e = find(root, f, &name).map_err(|err| {
                let msg = format!("{} cannot be read in the document's properties, so document.set_properties cannot set it", f.key);
                cli::because(cli::CODE_UNREADABLE_TARGET, f.key, &msg, &err)
            })?;
        }
        if e.is_some_and(|e| e.text() == val.as_str()) {
            continue;
        }
        changes.push((f, e, val));
    }
    if changes.is_empty() {
        return Ok(false);
    }
    if name.is_empty() {
        name = create(pkg, add_part)?;
    }
    let h = w.part(&name)?;
    let root = h.elem(0);
    for (f, e, val) in changes {
        if let Some(e) = e {
            h.set_text(e, val)?;
            continue;
        }
        let frag = format!(
            "<{0}:{1}>{2}</{0}:{1}>",
            f.prefix,
            f.local,
            ooxml_xmlscan::escape_text(val)
        );
        let ns = BTreeMap::from([(f.prefix.to_string(), f.space.to_string())]);
        let nodes = w.parse(root, frag.as_bytes(), &ns)?;
        let [node] = nodes[..] else {
            gostd::bail!("coreprops: a new property did not parse as one element");
        };
        w.insert(&name, ooxml_edit::into(root), node, &[])?;
    }
    Ok(true)
}

/// create adds an empty core properties part at PartName, registered and
/// related from the package, and returns its name. It refuses before any
/// change when the content types stream cannot register it, the package
/// relationships cannot be read, or the name is taken by a part the
/// package does not relate as its core properties.
pub(crate) fn create(pkg: &Rc<opc::Package>, add_part: &mut AddPart<'_>) -> Result<String> {
    if let Err(e) = pkg.registers_types() {
        let detail = e
            .with_as(opc::ContentTypesError::detail)
            .unwrap_or_else(|| e.to_string());
        let msg = "a core properties part must be added, but the package's content types cannot be edited safely";
        return Err(cli::Error::new(cli::CODE_UNREADABLE_TARGET, "", msg)
            .with_detail(detail)
            .into());
    }
    if let Err(e) = pkg.rels("/") {
        let msg =
            "a core properties part must be added, but the package relationships cannot be read";
        return Err(cli::because(cli::CODE_UNREADABLE_TARGET, "", msg, &e).into());
    }
    if pkg.has(PART_NAME) {
        let msg = format!(
            "a core properties part must be added, but {} exists and the package does not relate it as its core properties",
            PART_NAME
        );
        return Err(cli::Error::new(cli::CODE_OPERATION_FAILED, "", msg).into());
    }
    add_part(
        PART_NAME,
        NEW_PART.as_bytes(),
        ooxml_ctypes::CT_PACKAGE_CORE_PROPERTIES,
        ooxml_ctypes::REL_METADATA_CORE_PROPERTIES,
    )
    .map_err(|e| gostd::errorf!(wrap e; "coreprops: {e}"))?;
    Ok(PART_NAME.to_string())
}

/// refuse is document.set_properties's refusal of core properties that
/// cannot be read (err, an *UnreadableError): unreadable_target at the
/// operation, Refused as its message and what is wrong as its detail.
pub(crate) fn refuse(err: &gostd::Error) -> gostd::Error {
    let detail = unreadable_of(err).detail;
    let e = cli::Error {
        cause: Some(err.clone()),
        ..cli::Error::new(cli::CODE_UNREADABLE_TARGET, "", REFUSED)
    };
    e.with_detail(detail).into()
}
