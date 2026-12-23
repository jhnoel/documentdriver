/// The other names that pptx plans and command lines take, besides other case
/// and - for _. A row is another spelling of something there is: a name
/// that could mean two things, or needs code of its own, is none
/// (docs/contract.md, Aliases of spelling).
pub const ALIASES: &[cli::Alias] = &[
    cli::op_alias("object_delete", "object.delete", "trials"),
    cli::op_alias("slide.copy", "slide.duplicate", "trials"),
];
