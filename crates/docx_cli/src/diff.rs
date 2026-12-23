use crate::*;
use std::collections::HashSet;
use std::io::Write;
use std::rc::Rc;

/// The keys of what diff prints.
const DIFF_RESULTS: &[cli::ResultForm] = &[cli::ResultForm {
    of: "",
    shared: &[],
    keys: &[
        cli::key("base", "the hash of the first file"),
        cli::key("other", "the hash of the second file"),
        cli::key(
            "changed",
            "everything new or changed in the second, in the form read shows it; with --changed ids the addresses alone",
        ),
        cli::key("deleted", "the addresses of what the second lacks"),
        cli::key("parts", "the parts that differ"),
        cli::key(
            "unchanged",
            "how many paragraphs, tables, sections, comments and parts are the same",
        ),
    ],
}];

/// diffCommand is the grammar and help of docx diff.
pub(crate) fn diff_command() -> cli::Command {
    cli::Command {
        name: "diff".into(),
        args: vec!["file.docx".into(), "other.docx".into()],
        json: true,
        results: DIFF_RESULTS,
        summary: "show what turns one document into the other".into(),
        flags: vec![changed_flag()],
        help: [
            "Compares two documents and prints what turns the first into the second,
as apply prints what it did. Paragraphs are matched by address: the copy
apply writes keeps them, and so does Word, so diff of a document and its
edited copy lists exactly what changed. A paragraph that only gained its
address counts as unchanged. diff never writes.",
        ]
        .concat(),
        ..Default::default()
    }
}

/// unchanged counts what a plan, or a diff, left as it was (docs/contract.md,
/// section 4).
#[derive(Copy, Clone, Default, godrive::ToJson)]
pub(crate) struct Unchanged {
    #[tag(json = "paragraphs")]
    pub paragraphs: i64,
    #[tag(json = "tables")]
    pub tables: i64,
    #[tag(json = "sections")]
    pub sections: i64,
    #[tag(json = "comments")]
    pub comments: i64,
    #[tag(json = "parts")]
    pub parts: i64,
}

impl Unchanged {
    /// keep takes the counts of the units left as they were.
    pub(crate) fn keep(&mut self, kept: docx_apply::Kept) {
        (self.tables, self.sections, self.comments) = (kept.tables, kept.sections, kept.comments);
    }
}

/// partChanges compares two packages part by part: the names of the parts
/// that differ, were added or were removed, in the order of b then a, and
/// the number that are the same. b None is a and nothing changed. A part
/// stored as the same zip member on both sides is the same without being
/// decompressed, so a corrupt member copied through compares equal; other
/// parts compare by their bytes. A part in listed (keys from opc.PartKey,
/// the parts a plan says it changed) whose bytes cannot be read counts as
/// differing; any other unreadable part is an error.
pub(crate) fn part_changes(
    a: &Rc<Vec<u8>>,
    b: Option<&Rc<Vec<u8>>>,
    listed: &HashSet<String>,
) -> gostd::Result<(Vec<String>, i64)> {
    let pa = opc::open_shared(a, opc::default_limits())?;
    let Some(b) = b else {
        return Ok((Vec::new(), pa.names().len() as i64));
    };
    let pb = opc::open_shared(b, opc::default_limits())?;
    let (mut differ, mut same) = (Vec::new(), 0);
    let mut seen = HashSet::new();
    for name in pb.names() {
        let key = opc::part_key(&name);
        let eq = match same_part(&pa, &pb, &name) {
            Err(err) if !listed.contains(&key) => return Err(err),
            eq => eq.unwrap_or(false),
        };
        seen.insert(key);
        if eq {
            same += 1;
        } else {
            differ.push(name);
        }
    }
    differ.extend(
        pa.names()
            .into_iter()
            .filter(|name| !seen.contains(&opc::part_key(name))),
    );
    Ok((differ, same))
}

/// samePart reports whether part name of b exists in a with the same
/// bytes: the same stored zip member, or else the same decompressed bytes.
pub(crate) fn same_part(
    a: &Rc<opc::Package>,
    b: &Rc<opc::Package>,
    name: &str,
) -> gostd::Result<bool> {
    if !a.has(name) {
        return Ok(false);
    }
    if a.same_stored(b, name)? {
        return Ok(true);
    }
    let (pa, pb) = (a.part(name)?, b.part(name)?);
    Ok(pa.bytes()? == pb.bytes()?)
}

/// checkParts compares the input and the output part by part and counts
/// the identical ones into kept. A part that differs but is not in listed
/// (the parts the plan changed) is a broken promise: the run is refused
/// with internal rather than reported as if nothing else changed.
pub(crate) fn check_parts(
    input: &Rc<Vec<u8>>,
    output: Option<&Rc<Vec<u8>>>,
    listed: &[String],
    kept: &mut Unchanged,
) -> gostd::Result<()> {
    let keys: HashSet<String> = listed.iter().map(|l| opc::part_key(l)).collect();
    let (differ, same) = part_changes(input, output, &keys).map_err(|err| {
        cli::err!(
            cli::CODE_INTERNAL,
            "",
            "compare the output with the input: {err}"
        )
    })?;
    if let Some(d) = differ.iter().find(|d| !keys.contains(&opc::part_key(d))) {
        return Err(cli::err!(
            cli::CODE_INTERNAL,
            "",
            "part {d} changed but the plan did not list it"
        )
        .into());
    }
    kept.parts = same;
    Ok(())
}

/// DiffResult is what diff prints.
#[derive(Clone, Default, godrive::ToJson)]
pub(crate) struct DiffResult {
    #[tag(json = "base")]
    pub base: String,
    #[tag(json = "other")]
    pub other: String,
    #[tag(json = "changed")]
    pub changed: Vec<gostd::json::Value>,
    #[tag(json = "deleted")]
    pub deleted: Vec<String>,
    #[tag(json = "parts")]
    pub parts: Vec<String>,
    #[tag(json = "unchanged")]
    pub unchanged: Unchanged,
}

/// invalid_document is the error for a file that does not open, in opc's
/// words (cli.Explain).
pub(crate) fn invalid_document(err: gostd::Error) -> gostd::Error {
    cli::Error {
        cause: Some(err.clone()),
        ..cli::Error::new(cli::CODE_INVALID_DOCUMENT, "", cli::explain(&err))
    }
    .into()
}

/// openForDiff reads and models one of diff's two documents. A file that
/// does not open is invalid_document in opc's words (cli.Explain), as
/// read and apply give it (rule R7): never the internal error chain or
/// the file's path.
pub(crate) fn open_for_diff(path: &str) -> gostd::Result<(Rc<Vec<u8>>, Rc<docx_model::Document>)> {
    let b = Rc::new(read_file(path)?);
    let d = docx_model::open_document(&b).map_err(invalid_document)?;
    Ok((b, d))
}

/// runDiff compares the two named documents and writes the JSON result.
pub(crate) fn run_diff(
    p: &cli::Parsed,
    stdout: &mut dyn Write,
    ropt: &docx_read::Options,
) -> gostd::Result<()> {
    let (a, da) = open_for_diff(&p.args[0])?;
    let (b, db) = open_for_diff(&p.args[1])?;
    let mut out = DiffResult {
        base: da.source_string(),
        other: db.source_string(),
        ..Default::default()
    };
    let (paras, gone) = docx_apply::compare(&da, &db)?;
    let markup = docx_view::affected_markup(
        &db,
        &paras,
        &docx_view::Options {
            equation: ropt.equation.clone(),
            ..Default::default()
        },
    )?;
    out.unchanged.paragraphs = docx_apply::paragraph_count(&db) - paras.len() as i64;
    let mut kept = docx_apply::Kept::default();
    let ids_only = p.get("changed") == "ids";
    (out.changed, out.deleted) = docx_apply::unit_changes(
        &docx_read::units(&da),
        Some(&docx_read::units(&db)),
        &paras,
        &gone,
        &markup,
        ids_only,
        None,
        &mut kept,
    );
    out.unchanged.keep(kept);
    (out.parts, out.unchanged.parts) = part_changes(&a, Some(&b), &HashSet::new())
        .map_err(|err| cli::err!(cli::CODE_INVALID_DOCUMENT, "", "{err}"))?;
    p.write_result(stdout, &cli::marshal(&out)?)
}
