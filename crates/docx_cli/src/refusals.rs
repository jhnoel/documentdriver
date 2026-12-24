//! What operations refuse besides the values their rules name, as help lists
//! it: from the fields an operation has, and the few that are its own.
use cli::FieldDoc;
use docx_ops::OpDef;

/// Whether one of fields, or a field inside one, is a length.
fn has_length(fields: &[FieldDoc]) -> bool {
    let mut each = fields.iter();
    // A font size has steps of its own.
    each.any(|f| f.type_.contains("points") && f.name != "font_size" || has_length(&f.fields))
}

/// The refusals of d, whose fields are `fields`, one line each.
pub(crate) fn refusals(d: &OpDef, fields: &[FieldDoc]) -> Vec<String> {
    let has = |name: &str| fields.iter().any(|f| f.name == name);
    let mut out: Vec<String> = Vec::new();
    if has("select") || has("edits") {
        let neither = if has("all") {
            "neither occurrence nor all"
        } else {
            "no occurrence"
        };
        out.push(format!("select is matched exactly, upper and lower case told apart; several matches with {neither} is ambiguous, no match or an occurrence past the last not_found"));
        out.push("operation_failed for text of a ruby, which read shows as one placeholder".into());
    }
    if has("style") {
        out.push("a style the document does not have is not_found".into());
    }
    if has_length(fields) {
        out.push("a length is a number of points, a multiple of 0.05, or text with its unit (\"2cm\", \"0.5in\"), rounded to one".into());
    }
    if d.rules.iter().any(|r| r.stored) {
        out.push(
            "a value out of range that the document already has there is kept when it is sent back"
                .into(),
        );
    }
    let own = own(&d.name).iter().map(|s| s.to_string());
    out.extend(own);
    let guards = [("track", &d.track_guards), ("direct", &d.direct_guards)];
    for (mode, guards) in guards {
        for g in guards {
            out.push(match g.strip_prefix("refused_in_mode: ") {
                Some(why) => format!("refused_in_mode when change_mode is {mode}: {why}"),
                None => format!("refused when change_mode is {mode}: {g}"),
            });
        }
    }
    out
}

/// The body paragraphs alone.
const BODY: &str =
    "operation_failed for a paragraph of a header, footer, footnote, endnote or comment";
/// Where a paragraph can be made, replaced and deleted.
const NOT_NOTES: &str = "takes paragraphs of the body, headers and footers; operation_failed for one of a footnote, endnote or comment";
/// Content no note can go into.
const NO_NOTE: &str = "a new <footnote> or <endnote> in it is invalid_operation";
/// A table no table operation reaches.
const BOXED: &str = "operation_failed for a table in a text box";

/// The refusals of one operation alone.
fn own(op: &str) -> &'static [&'static str] {
    match op {
        "comment.add" | "list.set" | "section.set_boundary" => &[BODY],
        "equation.replace" | "equation.delete" => &[BODY],
        "table.insert" => &[BODY, NO_NOTE],
        "header.set" | "footer.set" => &[NO_NOTE],
        "row.insert" => &[
            BOXED,
            "more cells than the row at has is operation_failed",
            NO_NOTE,
        ],
        "column.insert" => &[
            BOXED,
            "more cells than the column at has is operation_failed",
            NO_NOTE,
        ],
        "table.delete" | "table.format" | "row.delete" | "row.format" | "column.delete"
        | "cell.format" | "cell.merge" | "cell.split" => &[BOXED],
        "paragraph.insert" | "paragraph.delete" => &[NOT_NOTES],
        "paragraph.split" => &[
            NOT_NOTES,
            "operation_failed for a paragraph in a text box or a content control",
            "operation_failed for a point inside a field, a ruby or another object, and in a paragraph that is part of a tracked move",
        ],
        "paragraph.join" => &[
            NOT_NOTES,
            "operation_failed for a paragraph in a text box or a content control",
            "operation_failed when no paragraph comes right after it, or when it ends a section",
        ],
        "paragraph.replace" => &[
            NOT_NOTES,
            "an equation or placeholder of the paragraph that is neither in html nor in delete is operation_failed",
            "a data-ref in html that names nothing in the paragraph is not_found",
        ],
        "paragraph.format" => &[
            "takes paragraphs of the body, headers, footers, footnotes and endnotes; operation_failed for one of a comment",
        ],
        "text.insert" => &[
            "a <footnote> or <endnote> goes only into a paragraph of the body outside text boxes; elsewhere invalid_operation",
        ],
        "section.set_margins" => &[
            "margins that leave no room for text, left and right together or top and bottom, are invalid_operation",
        ],
        "document.set_properties" => &[
            "unreadable_target when the document's properties part, or the property given, cannot be read",
        ],
        _ => &[],
    }
}
