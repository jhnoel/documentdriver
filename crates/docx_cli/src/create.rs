use std::io::{Read, Write};

/// The keys of what create prints.
const CREATE_RESULTS: &[cli::ResultForm] = &[cli::ResultForm {
    of: "",
    shared: &[cli::NEW_BASE, cli::DRY_RUN, cli::SAVED],
    keys: &[cli::key(
        "contents",
        "what the body holds: {\"paragraphs\", \"tables\", \"figures\"}, the tables by address",
    )],
}];

/// createCommand is the grammar and help of docx create.
pub(crate) fn create_command() -> cli::Command {
    cli::Command {
        name: "create".into(),
        no_document: true,
        args: vec!["doc.html|-".into()],
        json: true,
        results: CREATE_RESULTS,
        summary: "make a new document from HTML".into(),
        flags: vec![
            cli::out_flag(),
            cli::Flag {
                name: "dry-run".into(),
                help: "check the HTML and write nothing".into(),
                ..Default::default()
            },
        ],
        help: [
            "Makes a new Word document whose body is the HTML (a file, or - for
stdin) and writes it to the file named by -o, which is required unless
--dry-run. The HTML is the dialect ",
            &cli::spell("docx", "read"),
            " shows (",
            &cli::spell("docx", "help html"),
            r#"). The
result names the file and its hash, the base of a plan on the new
document, and counts its body: {"dry_run", "saved", "new_base",
"contents": {"paragraphs", "tables", "figures"}}, tables by address.

"#,
            &docx_create::scope(),
        ]
        .concat(),
        ..Default::default()
    }
}

/// CreateResult is what create prints.
#[derive(Default, godrive::ToJson)]
struct CreateResult {
    #[tag(json = "dry_run")]
    dry_run: bool,
    #[tag(json = "saved,omitempty")]
    saved: String,
    #[tag(json = "new_base,omitempty")]
    new_base: String,
    #[tag(json = "contents")]
    contents: CreateContents,
}

/// CreateContents is what create says of the new document's body: how many
/// paragraphs and pictures it has, and its tables by address.
#[derive(Default, godrive::ToJson)]
struct CreateContents {
    #[tag(json = "paragraphs")]
    paragraphs: i64,
    #[tag(json = "tables")]
    tables: Vec<String>,
    #[tag(json = "figures")]
    figures: i64,
}

/// html_text is the HTML as text. Bytes that are not UTF-8 are refused as
/// create refuses a character a document cannot store: whichever comes
/// first in the input is the one named.
fn html_text(b: &[u8]) -> gostd::Result<&str> {
    std::str::from_utf8(b).map_err(|e| {
        let n = e.valid_up_to();
        let mut fault = cli::char_fault("html", &String::from_utf8_lossy(&b[..n]));
        if fault.is_empty() {
            fault = format!("html is not valid UTF-8 at byte {n}");
        }
        cli::Error::new(cli::CODE_INVALID_OPERATION, "html", fault).into()
    })
}

/// runCreate builds a new document from HTML and writes the JSON result.
pub(crate) fn run_create(p: &cli::Parsed, stdout: &mut dyn Write) -> gostd::Result<()> {
    let (out, dry_run) = (p.created("document")?, p.has("dry-run"));
    let html = if p.args[0] == "-" {
        let mut b = Vec::new();
        std::io::stdin()
            .read_to_end(&mut b)
            .map(|_| b)
            .map_err(|e| gostd::errors::path_error("read", "/dev/stdin", e))
    } else {
        docx_apply::read_input(&p.args[0])
    };
    let html = html.map_err(|err| cli::err!(cli::CODE_IO, "", "read the HTML: {err}"))?;
    let (doc, written) = docx_create::build_counted(html_text(&html)?).map_err(|err| {
        if let Some(several) = err.with_as(docx_create::Errors::clone) {
            let entry = |e: docx_create::Error| cli::Error::new(&e.code, &e.path, e.msg);
            return cli::Errors(several.0.into_iter().map(entry).collect()).into();
        }
        match err.with_as(docx_create::Error::clone) {
            Some(refused) => cli::Error {
                cause: Some(err),
                ..cli::Error::new(&refused.code, &refused.path, refused.msg)
            }
            .into(),
            None if err.is(&opc::err_limit()) => cli::wrap(cli::CODE_INVALID_DOCUMENT, "", err),
            None => err,
        }
    })?;
    let mut result = CreateResult {
        dry_run,
        contents: CreateContents {
            paragraphs: written.paragraphs,
            tables: (1..=written.tables).map(|n| format!("table:{n}")).collect(),
            figures: written.figures,
        },
        ..Default::default()
    };
    if !dry_run {
        opc::write_file(out, &doc, 0o644).map_err(|err| cli::wrap(cli::CODE_IO, "--out", err))?;
        (result.saved, result.new_base) = (out.into(), cli::hash(&doc));
    }
    p.write_result(stdout, &cli::marshal(&result)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_byte_that_cannot_be_stored_is_named() {
        let fault = |b: &[u8]| {
            html_text(b)
                .unwrap_err()
                .with_as(cli::Error::clone)
                .unwrap()
        };
        for (html, want) in [
            (&b"<p>a\xffb</p>"[..], "html is not valid UTF-8 at byte 4"),
            (b"<p>\xe2\x82</p>", "html is not valid UTF-8 at byte 3"),
            (b"\xff\x01", "html is not valid UTF-8 at byte 0"),
            (
                b"<p>a\x01b\xff</p>",
                "html holds the character U+0001 at byte 4, which a document cannot store (XML has no such character)",
            ),
        ] {
            let e = fault(html);
            assert_eq!(
                (e.code.as_str(), e.path.as_str(), e.message.as_str()),
                ("invalid_operation", "html", want)
            );
        }
        assert_eq!(
            html_text("<p>\u{fffd}</p>".as_bytes()).unwrap(),
            "<p>\u{fffd}</p>"
        );
    }
}
