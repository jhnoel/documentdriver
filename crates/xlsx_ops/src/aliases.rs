/// The other names that xlsx plans and command lines take, besides other case
/// and - for _. A row is another spelling of something there is: a name
/// that could mean two things, or needs code of its own, is none
/// (docs/contract.md, Aliases of spelling).
pub const ALIASES: &[cli::Alias] = &[
    cli::op_alias("cell.format", "range.format", "trials"),
    cli::op_alias("format.set", "range.format", "trials"),
    cli::op_alias("insert_row", "row.insert", "trials"),
    cli::op_alias("insert_rows", "row.insert", "trials"),
    cli::op_alias("row.add", "row.insert", "trials"),
    cli::op_alias("rows.delete", "row.delete", "trials"),
    cli::op_alias("rows.insert", "row.insert", "trials"),
    cli::op_alias("set_validation", "range.set_validation", "trials"),
];

/// The operations that people look for and xlsx does not have.
pub const NO_OPS: &[cli::NoOp] = &[cli::NoOp {
    name: "text.delete",
    instead: &["text.replace", "range.clear"],
    how: "text.replace with \"\" as with deletes words, range.clear what cells hold",
}];
