use crate::*;
use pptx_apply::Opened;
use std::io::Write;

/// findCommand is the grammar and help of pptx find.
pub(crate) fn find_command() -> cli::Command {
    cli::Command {
        name: "find".into(),
        args: vec!["deck.pptx".into(), "query".into()],
        json: true,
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
            flag(
                "limit",
                "n",
                &[],
                "at most n matches (default 10000; 0 is no limit)",
            ),
        ],
        help: r#"Prints {"base", "matches", "notes"}: one entry per text that contains the
query, as {"at", "text"}. text.replace at that address takes the query, spelled
as text shows it, as select. After "Q3 plan" is found at slide3/s17:
  {"ops": [{"op": "text.replace", "at": "slide3/s17", "select": "Q3 plan", "with": "Q4 plan"}]}
A match with not_replaceable is one text.replace refuses, and why: it touches a
field, an equation, a line_break, a paragraph_break or alternate_content, or is
in speaker_notes, at the slide (slide.set_speaker_notes writes those). A cut
search has truncated.after, the last match returned.

Matches are in the order of the slides, on each in paint order, then its
speaker notes. text is the whole text there: a paragraph or line break is a
line feed, a field the text it shows, an equation U+FFFC, whose content is
not searched. The empty query matches every text that is not empty. What
cannot be read is left out, with a note."#
            .into(),
        ..Default::default()
    }
}

/// findLimit reads --limit: model.DefaultLimit when absent, 0 for none; a
/// usage error unless it is a decimal integer from 0 to 1<<31-1 without sign
/// or spaces, as in the other formats.
fn find_limit(p: &cli::Parsed) -> gostd::Result<i64> {
    if !p.has("limit") {
        return Ok(pptx_model::DEFAULT_LIMIT);
    }
    const MOST: u64 = (1 << 31) - 1;
    let s = p.get("limit");
    if ascii::digits(s)
        && let Ok(n) = gostd::strconv::parse_uint(s, 10, 32)
        && n <= MOST
    {
        return Ok(n as i64);
    }
    Err(cli::err!(
        cli::CODE_USAGE,
        "--limit",
        "--limit must be a decimal integer from 0 to {MOST}"
    )
    .into())
}

/// runFind searches the deck, or the slide --slide names, and writes JSON.
pub(crate) fn run_find(p: &cli::Parsed, stdout: &mut dyn Write) -> gostd::Result<()> {
    let limit = find_limit(p)?;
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
    p.write_result(stdout, &cli::marshal(&res)?)
}
