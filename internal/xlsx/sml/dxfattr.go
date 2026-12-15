package sml

// IsDxfAttr reports whether attribute attr (unprefixed) of a
// SpreadsheetML element named elem is typed ST_DxfId by the pinned
// sml.xsd: an index into the styles part's dxfs list. The list is the
// schema's, derived from the generated table (schema.RootType and
// schema.ContentModel over every SpreadsheetML root);
// TestDxfAttrsFromSchema in internal/xlsx/edit derives it again and
// fails on a difference. The dxf append guard (internal/xlsx/edit) and
// the integrity check's worksheet scan both read it.
func IsDxfAttr(elem, attr string) bool {
	switch elem {
	case "cfRule", "colorFilter", "format", "sortCondition", "tableStyleElement":
		return attr == "dxfId"
	case "table":
		switch attr {
		case "dataDxfId", "headerRowBorderDxfId", "headerRowDxfId", "tableBorderDxfId", "totalsRowBorderDxfId", "totalsRowDxfId":
			return true
		}
	case "tableColumn":
		switch attr {
		case "dataDxfId", "headerRowDxfId", "totalsRowDxfId":
			return true
		}
	}
	return false
}
