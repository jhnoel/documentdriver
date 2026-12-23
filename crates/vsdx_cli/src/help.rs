/// exampleShape is the shape the field docs' example addresses name.
fn example_shape() -> String {
    vsdx_vsd::shape_id(&vsdx_vsd::page_id(0, 0), 5, 0)
}

/// docExamples replaces the placeholders of the spec doc tags with
/// example addresses in plan form, built by vsd so that no package
/// spells the address grammar itself.
fn doc_examples() -> gostd::strings::Replacer {
    let shape = example_shape();
    gostd::strings::Replacer::from_strings(vec![
        (
            "{prop-address}".to_string(),
            vsdx_vsd::prop_id(&shape, "Cost"),
        ),
        ("{field-address}".to_string(), vsdx_vsd::field_id(&shape, 1)),
    ])
}

/// opsIntro is the text above the generated operation list.
fn ops_intro() -> String {
    [
        "Operations of a vsdx plan. Required fields first, optional in brackets.
at is an address as ",
        &cli::spell("vsdx", "read"),
        " shows it: page0/s5, master2/s5, $name for
what an earlier operation's as created. Lengths are points unless the
plan sets units.",
    ]
    .concat()
}

/// opDocs returns the reference of every operation `vsdx help ops` lists, as
/// help prints it: the facts crates/sdkgen generates the Python package's
/// plan builder from.
pub fn op_docs() -> Vec<cli::OpDoc> {
    let examples = doc_examples();
    let mut out = Vec::new();
    for d in vsdx_ops::OPS.iter().filter(|d| d.implemented()) {
        let mut fields = cli::field_docs(&*(d.new)(), None);
        for f in &mut fields {
            f.doc = examples.replace(&f.doc);
        }
        let rules = vsdx_ops::help_for(d.name).map_or(Vec::new(), |info| info.rules);
        out.push(cli::OpDoc {
            name: d.name.into(),
            summary: d.summary.into(),
            fields,
            rules,
            example: cli::example(docs::VSDX_EXAMPLES, d.name),
        });
    }
    out
}

/// opsHelp is `vsdx help ops`.
pub(crate) fn ops_help() -> String {
    cli::ops_help("vsdx", &ops_intro(), &op_docs())
}

/// opHelp is `vsdx help <op>`: the summary, fields with their notes,
/// rules and refuses, as xlsx prints them. The refuses (the
/// document-dependent refusals of the op, one per line) are appended
/// after cli.OpHelp, which prints summary, fields and rules.
pub(crate) fn op_help(name: &str) -> Option<String> {
    let mut text = cli::find_op_help(&op_docs(), name)?;
    let refuses = vsdx_ops::help_for(name).map_or(Vec::new(), |info| info.refuses);
    if !refuses.is_empty() {
        text += "\nrefuses:\n";
        for r in refuses {
            text += &format!("  {r}\n");
        }
    }
    Some(text)
}
