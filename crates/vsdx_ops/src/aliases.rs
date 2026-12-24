/// The other names that vsdx plans and command lines take, besides other case
/// and - for _. A row is another spelling of something there is: a name
/// that could mean two things, or needs code of its own, is none
/// (docs/contract.md, Aliases of spelling).
pub const ALIASES: &[cli::Alias] = &[
    cli::op_alias("add_connector", "object.add", "trials"),
    cli::op_alias("add_shape", "object.add", "trials"),
    cli::op_alias("connector.add", "object.add", "trials"),
    cli::op_alias("connector.set", "object.set", "trials"),
    cli::op_alias("group.create", "object.group", "agents"),
    cli::op_alias("group.ungroup", "object.ungroup", "agents"),
    cli::op_alias("object.format", "object.set", "trials"),
    cli::op_alias("object.style", "object.set", "trials"),
    cli::op_alias("page.resize", "page.set", "trials"),
    cli::op_alias("page.set_size", "page.set", "trials"),
    cli::op_alias("page.setup", "page.set", "trials"),
    cli::op_alias("shape.add", "object.add", "trials"),
    cli::field_alias("page.add", "at", "to", "agents"),
    cli::field_alias("line", "w", "width", "agents"),
];

/// The operations that people look for and vsdx does not have.
pub const NO_OPS: &[cli::NoOp] = &[cli::NoOp {
    name: "text.delete",
    instead: &["text.replace", "text.set", "object.delete"],
    how: "text.replace with \"\" as with deletes words, text.set with \"\" as html all text of a shape",
}];
