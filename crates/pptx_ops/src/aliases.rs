/// The other names that pptx plans and command lines take, besides other case
/// and - for _. A row is another spelling of something there is: a name
/// that could mean two things, or needs code of its own, is none
/// (docs/contract.md, Aliases of spelling).
pub const ALIASES: &[cli::Alias] = &[
    cli::op_alias("group.create", "object.group", "0.4.1"),
    cli::op_alias("group.fit", "object.fit", "0.4.1"),
    cli::op_alias("group.ungroup", "object.ungroup", "0.4.1"),
    cli::op_alias("object_delete", "object.delete", "trials"),
    cli::op_alias("slide.copy", "slide.duplicate", "trials"),
    cli::field_alias("", "alt_text", "descr", "trials"),
    cli::field_alias("color", "rgb", "hex", "0.4.1"),
    cli::field_alias("fill", "rgb", "hex", "0.4.1"),
    cli::field_alias("insets", "b_ins", "bottom", "0.4.1"),
    cli::field_alias("insets", "l_ins", "left", "0.4.1"),
    cli::field_alias("insets", "r_ins", "right", "0.4.1"),
    cli::field_alias("insets", "t_ins", "top", "0.4.1"),
    cli::field_alias("line", "w", "width", "0.4.1"),
    cli::field_alias("text_block", "anchor", "valign", "0.4.1"),
    cli::value_alias("cap", "round", "rnd", "trials"),
    cli::value_alias("cap", "square", "sq", "trials"),
    cli::value_alias("length", "lg", "large", "0.4.1"),
    cli::value_alias("length", "med", "medium", "0.4.1"),
    cli::value_alias("length", "sm", "small", "0.4.1"),
    cli::value_alias("size", "lg", "large", "0.4.1"),
    cli::value_alias("size", "med", "medium", "0.4.1"),
    cli::value_alias("size", "sm", "small", "0.4.1"),
    cli::value_alias("valign", "b", "bottom", "0.4.1"),
    cli::value_alias("valign", "center", "middle", "trials"),
    cli::value_alias("valign", "ctr", "middle", "0.4.1"),
    cli::value_alias("valign", "dist", "distributed", "0.4.1"),
    cli::value_alias("valign", "just", "justify", "0.4.1"),
    cli::value_alias("valign", "t", "top", "0.4.1"),
    cli::value_alias("width", "lg", "large", "0.4.1"),
    cli::value_alias("width", "med", "medium", "0.4.1"),
    cli::value_alias("width", "sm", "small", "0.4.1"),
];

/// The operations that people look for and pptx does not have.
pub const NO_OPS: &[cli::NoOp] = &[cli::NoOp {
    name: "text.delete",
    instead: &["text.replace", "text.set", "object.delete"],
    how: "text.replace with \"\" as with deletes words, text.set with \"\" as html all text of an object",
}];
