use crate::*;
use pptx_apply::Opened;
use std::io::Write;

/// The keys of what find prints.
const FIND_RESULTS: &[cli::ResultForm] = &[cli::ResultForm {
    of: "",
    shared: &[cli::BASE, cli::NOTES, cli::TRUNCATED],
    keys: &[cli::key(
        "matches",
        "the texts that hold the query, each {\"at\", \"text\"}, with not_replaceable when text.replace refuses it",
    )],
}];

/// findCommand is the grammar and help of pptx find.
pub(crate) fn find_command() -> cli::Command {
    cli::Command {
        name: "find".into(),
        args: vec!["deck.pptx".into(), "query".into()],
        arg_hint: format!(
            "the query is the text to look for: `{}`",
            cli::spell("pptx", "find <file> <text>")
        ),
        json: true,
        results: FIND_RESULTS,
        summary: "list the shapes, table cells and speaker notes whose text contains the query"
            .into(),
        flags: vec![
            flag(
                "ignore-case",
                "",
                &[],
                "match letters of either case (simple Unicode case folding)",
            ),
            flag(
                "slide",
                "slideN",
                &[],
                "search one slide (default every slide, in presentation order)",
            ),
            cli::limit_flag("matches"),
            cli::find_format_flag(),
        ],
        help: format!(
            r#"Prints {{"base", "matches", "notes"}}: one entry per text that contains the
query, as {{"at", "text"}}. text.replace at that address takes the query, spelled
as text shows it, as select. After "Q3 plan" is found at slide3/s17:
  {{"ops": [{{"op": "text.replace", "at": "slide3/s17", "select": "Q3 plan", "with": "Q4 plan"}}]}}
text.replace at "document" takes every match at once, with "all": true.
{}A cut search has truncated.after, the last match returned.

Matches are in the order of the slides, on each in paint order, then its
speaker notes. text is the whole text there: a paragraph or line break is a
line feed, a field the text it shows, an equation U+FFFC, whose content is
not searched. The empty query matches every text that is not empty. What
cannot be read is left out, with a note."#,
            pptx_apply::not_replaceable_help("pptx")
        ),
        ..Default::default()
    }
}

/// runFind searches the deck, or the slide --slide names, and writes JSON or
/// text.
pub(crate) fn run_find(p: &cli::Parsed, stdout: &mut dyn Write) -> gostd::Result<()> {
    let limit = p.limit()?;
    let (pkg, d, base) = open_deck(&p.args[0])?;
    let _open = Opened(pkg);
    let req = pptx_model::FindRequest {
        query: p.args[1].clone(),
        ignore_case: p.has("ignore-case"),
        limit,
    };
    let res = if p.has("slide") {
        let s = read_slide(&d, p.get("slide"), "--slide")?;
        d.find_in(&s, &base, &req)
    } else {
        d.find(&base, &req)
    };
    if p.is_text() {
        let lines = res.matches.iter().map(|m| (m.at.as_str(), m.text.as_str()));
        return p.write_matches(stdout, lines, res.truncated.as_ref());
    }
    p.write_result(stdout, &cli::marshal(&res)?)
}
