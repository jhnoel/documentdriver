use crate::*;
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::rc::Rc;

/// The keys of what validate prints.
const VALIDATE_RESULTS: &[cli::ResultForm] = &[cli::ResultForm {
    of: "",
    shared: &[cli::BASE],
    keys: &[
        cli::key("valid", "true when there is no finding"),
        cli::key(
            "findings",
            "each {\"part\", \"message\", \"count\", \"at\"}, with --against also \"new\"; at lists up to five places, {\"element\", \"offset\"}",
        ),
    ],
}];

/// validateCommand is the grammar and help of docx validate.
pub(crate) fn validate_command() -> cli::Command {
    cli::Command {
        name: "validate".into(),
        args: vec!["file.docx".into()],
        json: true,
        results: VALIDATE_RESULTS,
        summary: "list every fault in the document".into(),
        flags: vec![cli::Flag {
            name: "against".into(),
            value: "original.docx".into(),
            help: "mark the faults the file has more of than this one as new".into(),
            ..Default::default()
        }],
        help: "Runs on the whole file the check apply runs on its output and lists
every fault it finds, whoever made it: XML that does not parse, markup
the schema does not allow (a w:ins without w:author, w:t inside a
deletion), broken references between parts, duplicate ids, and faults
of the package. Each finding is one kind of fault in one part, with how
often it occurs and up to five places: the element's name and the byte
offset in the part where its start tag begins (for XML that does not
parse, where parsing stopped). valid is true when there are none.

With --against, each finding also says whether it is new: whether the
file has more of it than the original. That is the rule apply refuses an
edit by; validate reports old faults too, so that a document edited by
other means, such as its XML by hand, can be repaired there.

validate never writes and exits 0 whether or not the file is valid."
            .into(),
        ..Default::default()
    }
}

/// maxPlaces is how many places a finding lists.
pub(crate) const MAX_PLACES: usize = 5;

/// Place is where a finding occurs: an element, by the offset of its start tag.
#[derive(Clone, Default, godrive::ToJson)]
pub(crate) struct Place {
    #[tag(json = "element")]
    pub element: String,
    #[tag(json = "offset")]
    pub offset: i64,
}

/// Finding is one kind of fault in one part.
#[derive(Clone, Default, godrive::ToJson)]
pub(crate) struct Finding {
    #[tag(json = "part")]
    pub part: String,
    #[tag(json = "message")]
    pub message: String,
    #[tag(json = "count")]
    pub count: i64,
    #[tag(json = "at")]
    pub at: Vec<Place>,
    #[tag(json = "new,omitempty")]
    pub new: Option<bool>,
}

/// ValidateResult is what validate prints.
#[derive(Clone, Default, godrive::ToJson)]
pub(crate) struct ValidateResult {
    #[tag(json = "base")]
    pub base: String,
    #[tag(json = "valid")]
    pub valid: bool,
    #[tag(json = "findings")]
    pub findings: Vec<Finding>,
}

/// runValidate checks the named document and writes the JSON result.
pub(crate) fn run_validate(p: &cli::Parsed, stdout: &mut dyn Write) -> gostd::Result<()> {
    let input = read_file(&p.args[0])?;
    let found = docx_integrity::check(&input);
    let mut is_new: Option<HashSet<docx_integrity::Finding>> = None;
    if p.has("against") {
        let original = read_file(p.get("against"))?;
        is_new = Some(
            docx_integrity::introduced(&docx_integrity::check(&original), &found)
                .into_iter()
                .collect(),
        );
    }
    let mut places: HashMap<docx_integrity::Finding, Vec<Place>> = HashMap::new();
    for i in found.instances() {
        let Some(node) = i.nodes.first() else {
            continue;
        };
        if places
            .get(&i.finding)
            .is_some_and(|at| at.len() == MAX_PLACES)
        {
            continue;
        }
        if let Some((element, offset)) = found.where_(&i.finding.part, *node) {
            places
                .entry(i.finding)
                .or_default()
                .push(Place { element, offset });
        }
    }
    // Opened once, when a part does not parse, not once for each such part.
    let pkg = std::cell::LazyCell::new(|| opc::open_bytes(&input, opc::default_limits()).ok());
    let mut out = ValidateResult {
        base: cli::hash(&input),
        ..Default::default()
    };
    for k in found.kinds() {
        let at = places.remove(&k).unwrap_or_else(|| {
            syntax_offset(&pkg, &k)
                .map(|offset| Place {
                    offset,
                    ..Default::default()
                })
                .into_iter()
                .collect()
        });
        let new = is_new.as_ref().map(|new| new.contains(&k));
        out.findings.push(Finding {
            count: found.count(&k),
            at,
            new,
            part: k.part,
            message: k.message,
        });
    }
    out.valid = out.findings.is_empty();
    p.write_result(stdout, &cli::marshal(&out)?)
}

/// syntaxOffset is where parsing stops in the part of a finding of XML
/// that does not parse: the check words the fault as docxdriver did,
/// without a position, so the part is parsed again for it.
pub(crate) fn syntax_offset(
    pkg: &impl std::ops::Deref<Target = Option<Rc<opc::Package>>>,
    k: &docx_integrity::Finding,
) -> Option<i64> {
    if k.part.is_empty() || !k.message.starts_with("xml:") {
        return None;
    }
    let pkg = pkg.as_ref()?;
    let b = part_bytes(pkg, &k.part).ok()?;
    if let Ok(part) = pkg.part(&k.part) {
        part.forget();
    }
    ooxml_tree::parse(&b)
        .err()?
        .with_as(|e: &ooxml_tree::SyntaxError| e.offset)
}
