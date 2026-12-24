/// The other names that pptx plans and command lines take, besides other case
/// and - for _. A row is another spelling of something there is: a name
/// that could mean two things, or needs code of its own, is none
/// (docs/contract.md, Aliases of spelling).
pub const ALIASES: &[cli::Alias] = &[
    cli::op_alias("object_delete", "object.delete", "trials"),
    cli::op_alias("slide.copy", "slide.duplicate", "trials"),
];

/// The operations that people look for and pptx does not have.
pub const NO_OPS: &[cli::NoOp] = &[cli::NoOp {
    name: "text.delete",
    instead: &["text.replace", "text.set", "object.delete"],
    how: "text.replace with \"\" as with deletes words, text.set with \"\" as html all text of an object",
}];
