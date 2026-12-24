use crate::*;
use std::io::Write;
use std::rc::Rc;

/// xmlCommand is the grammar and help of docx xml.
pub(crate) fn xml_command() -> cli::Command {
    cli::Command {
        name: "xml".into(),
        xml: true,
        args: vec!["file.docx".into()],
        optional: vec!["part|address".into()],
        summary: "list the parts, or print the XML of a part, a paragraph or a table".into(),
        help: [
            "With the file alone, lists the package's parts as JSON: the result
below. With a part's name (/word/document.xml; the slash may be left out,
case is ignored), prints the part's bytes exactly as the file holds them.
With a paragraph's address, the id ",
            &cli::spell("docx", "read"),
            " shows in the main document, a header, a
footer or a note (02ADD37D), prints that paragraph's <w:p> element as
the part writes it. A paragraph whose address the file does not hold
yet prints without w14:paraId; the tool writes it on the first save. The
namespaces its prefixes stand for are declared on the part's root, not
here. The address of a table, row or cell (table:1, table:1/row:2,
table:1/row:2/cell:3) prints its <w:tbl>, <w:tr> or <w:tc>.

",
            &cli::spell("docx", "read"),
            " is a projection of this XML: each id in its markup is a
paragraph here, so a fact read leaves out can be looked up in the XML
without unzipping the file. The output is the XML itself, not JSON;
--pretty sets each element that holds no text on a line of its own.",
            &crate::help_rows::result("result with the file alone:", crate::result_keys::XML),
        ]
        .concat(),
        ..Default::default()
    }
}

/// PartEntry is one part of a package as xml lists it.
#[derive(Clone, Default, godrive::ToJson)]
pub(crate) struct PartEntry {
    #[tag(json = "name")]
    pub name: String,
    #[tag(json = "content_type")]
    pub content_type: String,
    #[tag(json = "size")]
    pub size: i64,
}

/// Parts is what xml prints for a file alone.
#[derive(Clone, Default, godrive::ToJson)]
struct Parts {
    #[tag(json = "base")]
    base: String,
    #[tag(json = "parts")]
    parts: Vec<PartEntry>,
}

/// runXML lists the parts, or prints the source XML of a part, a
/// paragraph, a table, a row or a cell.
pub(crate) fn run_xml(p: &cli::Parsed, stdout: &mut dyn Write) -> gostd::Result<()> {
    let input = Rc::new(read_file(&p.args[0])?);
    let pkg = opc::open_shared(&input, opc::default_limits()).map_err(invalid_document)?;
    let Some(target) = p.args.get(1) else {
        return list_parts(p, &pkg, &input, stdout);
    };
    if let Some(target) = &pkg.named(target) {
        if !pkg.is_xml(target) {
            return Err(cli::err!(cli::CODE_USAGE, "", "{target} is not an XML part").into());
        }
        return Ok(stdout.write_all(&p.xml(part_bytes(&pkg, target).map_err(invalid_document)?))?);
    }
    let d = docx_model::open_document(&input).map_err(invalid_document)?;
    let index = d.para_ids();
    let mut paragraphs = d.xml.all_paragraphs().into_iter();
    let mut found = paragraphs.find(|para| index.ids.get(para).is_some_and(|id| id.id == *target));
    if found.is_none() {
        found = docx_view::story_paragraphs(&d)
            .into_iter()
            .find(|sp| sp.id == *target)
            .map(|sp| sp.node);
    }
    if found.is_none() && target.starts_with("table:") {
        let mut tables = docx_view::table_positions(&d.xml).into_iter();
        found = tables.find(|(_, at)| at == target).map(|(node, _)| node);
    }
    if let Some(node) = found {
        return Ok(stdout.write_all(&p.xml(node.bytes()))?);
    }
    let hint = format!(
        "run {} for the parts; {} gives the id of each paragraph and table; a row is table:1/row:2, a cell table:1/row:2/cell:3",
        cli::spell("docx", "xml <file>"),
        cli::spell("docx", "read")
    );
    Err(cli::err!(
        cli::CODE_NOT_FOUND,
        "",
        "{target} is no part, paragraph, table, row or cell of the file"
    )
    .with_hint(hint)
    .into())
}

/// listParts writes the package's parts, in zip order.
pub(crate) fn list_parts(
    p: &cli::Parsed,
    pkg: &Rc<opc::Package>,
    input: &[u8],
    stdout: &mut dyn Write,
) -> gostd::Result<()> {
    let mut out = Parts {
        base: cli::hash(input),
        ..Default::default()
    };
    for name in pkg.names() {
        let part = pkg.part(&name)?;
        // A part the content types stream gives no type, or a package
        // without the stream, has the type "".
        let content_type = part.content_type().unwrap_or_default();
        let size = part.bytes().map_err(invalid_document)?.len() as i64;
        out.parts.push(PartEntry {
            name: part.name(),
            content_type,
            size,
        });
    }
    p.write_result(stdout, &cli::marshal(&out)?)
}

/// partBytes reads one part's bytes.
pub(crate) fn part_bytes(pkg: &Rc<opc::Package>, name: &str) -> gostd::Result<Vec<u8>> {
    pkg.part(name)?.bytes()
}
