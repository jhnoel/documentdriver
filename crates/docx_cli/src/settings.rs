/// The members of a docx plan besides those every plan has, as help and the
/// plan's schema list them.
pub fn settings() -> Vec<cli::FieldDoc> {
    let mut fields = cli::field_docs(&docx_ops::StyleDefinition::default(), None);
    for f in &mut fields {
        f.name = format!("styles[].{}", f.name);
    }
    vec![
        cli::FieldDoc {
            name: "change_mode".into(),
            type_: "string".into(),
            required: true,
            enum_: vec!["track".into(), "direct".into()],
            doc: "track records revisions; direct changes the document without them.".into(),
            ..Default::default()
        },
        cli::FieldDoc {
            name: "author".into(),
            type_: "string".into(),
            doc: "The name on tracked changes and comments; not empty. Needed when change_mode is track or the plan has a comment operation.".into(),
            ..Default::default()
        },
        cli::FieldDoc {
            name: "redline".into(),
            type_: "string".into(),
            default: "diff".into(),
            enum_: vec!["diff".into(), "exact".into()],
            doc: "How text.replace, text.revise, paragraph.replace, header.set and footer.set mark a tracked replacement: diff compares the old and the new text word by word, a punctuation mark being a word of its own, and marks only what differs (from 4.50 to 4.75 it marks 50 and 75); exact marks the whole old text deleted and the whole new text inserted. An operation's own redline overrides it. Refused in direct mode.".into(),
            ..Default::default()
        },
        cli::FieldDoc {
            name: "styles".into(),
            type_: "list of object".into(),
            doc: "New Word styles, which the operations can use; made with them or not at all. Refused in a plan that tracks changes, which uses only the styles the document has.".into(),
            fields,
            ..Default::default()
        },
    ]
}
