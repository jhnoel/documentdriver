use crate::*;

/// Explained returns the Explain text of the first cli.Explainer in
/// err's chain, and whether there is one.
pub fn explained(err: &gostd::Error) -> Option<String> {
    err.value()
        .explain()
        .or_else(|| err.value().unwrap_errors().iter().find_map(explained))
}

/// FaultText returns what err says is wrong with a part, for a refusal's
/// detail (cli.Explain).
pub fn fault_text(err: &gostd::Error) -> String {
    cli::explain(err)
}

/// Unreadable returns an unreadable_target refusal (docs/contract.md
/// section 10) at field, the field whose value names the unreadable
/// thing, or "" when the operation needs a part none of its fields names
/// (path ops[n]). msg says in plan terms what the operation cannot do;
/// detail says what is wrong with the part, in the document's names.
pub fn unreadable(field: &str, msg: impl Into<String>, detail: impl Into<String>) -> gostd::Error {
    refuse_at("unreadable_target", field, msg, detail)
}

/// rootFault is the detail for part when reading it failed with err, or
/// parsed (err nil) without the root element root (a qualified name).
pub(crate) fn root_fault(part: &str, err: Option<&gostd::Error>, root: &str) -> String {
    if let Some(err) = err {
        return fault_text(err);
    }
    format!("{} has no {root} root", docx_model::rooted(part))
}

/// misplaced is the refusal of new content beside the block at, in container
/// c, where the format has no such content (a paragraph beside the body or
/// between a table's rows): the document's fault. Another err stays.
pub(crate) fn misplaced(err: gostd::Error, at: &str, c: ooxml_tree::Node) -> gostd::Error {
    if !err.is(&ooxml_edit::err_not_a_child()) {
        return err;
    }
    unreadable(
        "at",
        format!("nothing can be inserted beside {at}"),
        format!(
            "it stands in {}, where the format has no such content",
            c.name()
        ),
    )
}

/// outside_body refuses a replacement in paragraph p (address id) that stands
/// beside the body, where the format has no paragraph and its changes could
/// not be settled.
pub(crate) fn outside_body(p: ooxml_tree::Node, id: &str) -> std::result::Result<(), gostd::Error> {
    let Some(c) = p.parent().filter(|c| docx_model::is_w(*c, "document")) else {
        return Ok(());
    };
    Err(unreadable(
        "at",
        format!("paragraph {id} cannot be edited where it stands"),
        format!(
            "it stands in {}, where the format has no such content",
            c.name()
        ),
    ))
}

/// anchorField is the field a refusal about where a selection or
/// insertion point falls is at: select when the operation has one (it
/// places the point), else at (the whole paragraph, or its start or end).
pub(crate) fn anchor_field(sel: Option<&String>) -> String {
    if sel.is_some() {
        "select".into()
    } else {
        "at".into()
    }
}

/// refuseAt returns a refusal of code at field whose detail is detail.
pub(crate) fn refuse_at(
    code: &str,
    field: &str,
    msg: impl Into<String>,
    detail: impl Into<String>,
) -> gostd::Error {
    Rejection {
        code: code.into(),
        field: field.into(),
        msg: msg.into(),
        detail: detail.into(),
        ..Default::default()
    }
    .into()
}

/// deletionFault says in document terms why a paragraph's content
/// cannot be deleted as a tracked change (revise.ContentBlocker and
/// Reviser.DeleteContent), for a refusal's detail.
pub(crate) fn deletion_fault(err: &gostd::Error) -> String {
    if err.is(&docx_revise::err_structured_tag()) {
        return "the paragraph holds a content control (w:sdt), whose content the tool cannot mark deleted unambiguously; remove the control first".into();
    }
    fault_text(err)
}

/// isolationFault says in document terms why a span end cannot become an
/// element boundary (span's isolation errors), for a refusal's detail.
pub(crate) fn isolation_fault(err: &gostd::Error) -> String {
    if err.is(&docx_span::err_alternate_content()) {
        return "an end falls inside alternative content (mc:AlternateContent)".into();
    }
    if err.is(&docx_span::err_nested_leaf()) {
        return "an end falls inside text nested below its run (w:r)".into();
    }
    if err.is(&docx_span::err_unknown()) {
        return "an end falls inside content the tool does not know, which it preserves as it is"
            .into();
    }
    if err.is(&docx_span::err_run_order()) {
        return "an end splits a run (w:r) whose properties (w:rPr) follow its content".into();
    }
    err.to_string()
}
