/// IsDxfAttr reports whether attribute attr (unprefixed) of a
/// SpreadsheetML element named elem is typed ST_DxfId by the pinned
/// sml.xsd: an index into the styles part's dxfs list. The list is the
/// schema's, derived from the generated table (schema.RootType and
/// schema.ContentModel over every SpreadsheetML root);
/// TestDxfAttrsFromSchema in internal/xlsx/edit derives it again and
/// fails on a difference. The dxf append guard (internal/xlsx/edit) and
/// the integrity check's worksheet scan both read it.
pub fn is_dxf_attr(elem: &str, attr: &str) -> bool {
    match elem {
        "cfRule" | "colorFilter" | "format" | "sortCondition" | "tableStyleElement" => {
            attr == "dxfId"
        }
        "table" => matches!(
            attr,
            "dataDxfId"
                | "headerRowBorderDxfId"
                | "headerRowDxfId"
                | "tableBorderDxfId"
                | "totalsRowBorderDxfId"
                | "totalsRowDxfId"
        ),
        "tableColumn" => matches!(attr, "dataDxfId" | "headerRowDxfId" | "totalsRowDxfId"),
        _ => false,
    }
}
