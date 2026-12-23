use std::any::TypeId;

/// opsHelp is `xlsx help ops` and opHelp `xlsx help <op>` (chunk G19c):
/// generated from ops.Ops with cli.OpsHelp and cli.OpHelp (Summary;
/// fields from cli.FieldDocs with an xlsx typeName: the address types as
/// "address", Grid as "rows of values", CellValue as "value", Position as
/// "before|after", NameScope as "workbook|sheet:Name"; rules' Msg; and for
/// structural ops and sheet.rename the Adjusts and Refuses lists as two
/// more paragraphs). Never a hand-written list.
pub(crate) fn ops_help() -> String {
    cli::ops_help(
        "xlsx",
        "Operations of an xlsx plan. Required fields first, optional in brackets.",
        &op_docs(),
    )
}

/// opDocs returns the reference of every operation `xlsx help ops` lists, as
/// help prints it: the facts crates/sdkgen generates the Python package's
/// plan builder from.
pub fn op_docs() -> Vec<cli::OpDoc> {
    xlsx_ops::ops().iter().map(operation_doc).collect()
}

/// operationDoc converts a table entry to the shared help representation.
pub(crate) fn operation_doc(d: &xlsx_ops::OpDef) -> cli::OpDoc {
    cli::OpDoc {
        name: d.name.clone(),
        summary: d.summary.clone(),
        fields: cli::field_docs(&*d.zero(), Some(&xlsx_type_name)),
        rules: d.rules.iter().map(|r| r.msg.clone()).collect(),
        example: cli::example(docs::XLSX_EXAMPLES, &d.name),
    }
}

/// xlsxTypeName names plan types as they appear in JSON.
pub(crate) fn xlsx_type_name(t: &cli::Type) -> String {
    let t = t.deref();
    let addresses = [
        TypeId::of::<xlsx_ops::CellAddress>(),
        TypeId::of::<xlsx_ops::RangeAddress>(),
        TypeId::of::<xlsx_ops::RowsAddress>(),
        TypeId::of::<xlsx_ops::ColsAddress>(),
        TypeId::of::<xlsx_ops::TextScope>(),
        TypeId::of::<xlsx_ops::SheetAddress>(),
        TypeId::of::<xlsx_ops::NameAddress>(),
        TypeId::of::<xlsx_ops::SqrefAddress>(),
        TypeId::of::<xlsx_ops::TableAddress>(),
    ];
    if addresses.contains(&t.id) {
        return "address".into();
    }
    if t.is::<xlsx_ops::Grid>() {
        return "rows of values".into();
    }
    if t.is::<xlsx_ops::CellValue>() {
        return "value".into();
    }
    if t.is::<xlsx_ops::Position>() {
        return "before|after".into();
    }
    if t.is::<xlsx_ops::NameScope>() {
        return "workbook|sheet:Name".into();
    }
    match t.elem() {
        Some(elem) if t.kind == cli::TypeKind::Slice => {
            format!("list of {}", xlsx_type_name(&elem))
        }
        _ => cli::type_name(&t),
    }
}

/// opHelp answers `xlsx help <op>`: false for a name that is no op.
pub(crate) fn op_help(name: &str) -> Option<String> {
    let d = xlsx_ops::lookup(name)?;
    let mut text = cli::op_help(&operation_doc(d));
    if !d.adjusts.is_empty() {
        text += &format!("\nadjusts: {}\n", d.adjusts.join(", "));
    }
    if !d.refuses.is_empty() {
        text += "\nrefuses (operation_failed at at, unless said):\n";
        for r in &d.refuses {
            text += &format!("  {}\n", r.help());
        }
    }
    Some(text)
}
