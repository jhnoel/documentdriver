/// The other names that docx plans and command lines take, besides other case
/// and - for _. A row is another spelling of something there is: a name
/// that could mean two things, or needs code of its own, is none
/// (docs/contract.md, Aliases of spelling).
pub const ALIASES: &[cli::Alias] = &[
    cli::op_alias("accept", "revision.accept", "trials"),
    cli::op_alias("accept_change", "revision.accept", "trials"),
    cli::op_alias("comment.reply.add", "comment.reply", "trials"),
    cli::op_alias("reject", "revision.reject", "trials"),
    cli::op_alias("reject_change", "revision.reject", "trials"),
    cli::op_alias("replace_text", "text.replace", "trials"),
    cli::op_alias("set_footer", "footer.set", "trials"),
    cli::op_alias("table.cell.format", "cell.format", "trials"),
    cli::op_alias("table.insert_row", "row.insert", "trials"),
    cli::op_alias("table.insert_rows", "row.insert", "trials"),
    cli::op_alias("table.row.insert", "row.insert", "trials"),
    cli::field_alias("row.format", "repeat_header", "repeating_header", "trials"),
    cli::field_alias("row.format", "repeated", "repeating_header", "trials"),
    cli::field_alias("cell.format", "background_color", "fill", "trials"),
    cli::field_alias("cell.format", "shading", "fill", "trials"),
    cli::field_alias("top", "size", "width", "trials"),
    cli::field_alias("left", "size", "width", "trials"),
    cli::field_alias("bottom", "size", "width", "trials"),
    cli::field_alias("right", "size", "width", "trials"),
    cli::field_alias("inside_horizontal", "size", "width", "trials"),
    cli::field_alias("inside_vertical", "size", "width", "trials"),
    cli::value_alias("redline", "auto", "diff", "0.5.2"),
    cli::value_alias("alignment", "both", "justify", "trials"),
    cli::value_alias_in("text.insert", "position", "end", "after", "trials"),
    cli::value_alias_in("text.insert", "position", "start", "before", "trials"),
    cli::value_alias_in("paragraph.split", "position", "end", "after", "trials"),
    cli::value_alias_in("paragraph.split", "position", "start", "before", "trials"),
    cli::flag_alias("find", "plain", "format=text", "0.4.1"),
    cli::flag_alias("read", "plain", "format=text", "0.4.1"),
    cli::address_alias(
        "a part, in xml",
        "word/document.xml",
        "/word/document.xml",
        "trials",
    ),
];

/// The operations that people look for and docx does not have.
pub const NO_OPS: &[cli::NoOp] = &[
    cli::NoOp {
        name: "text.delete",
        instead: &["text.replace", "paragraph.delete"],
        how: "text.replace with \"\" as with deletes words, paragraph.delete a paragraph",
    },
    cli::NoOp {
        name: "paragraph.merge",
        instead: &["paragraph.join"],
        how: "paragraph.join joins a paragraph with the one after it",
    },
];
