package integrity

import (
	"testing"
)

// TestEmptyContainers (ruling C19): an empty worksheet container is a
// worksheet.empty-container finding only when the pinned schema
// requires a child in it (minOccurs of at least 1). tableParts,
// rowBreaks and colBreaks allow none (CT_TableParts, CT_PageBreak, the
// same in Transitional and Strict sml.xsd); mergeCells, cols and
// hyperlinks require one.
func TestEmptyContainers(t *testing.T) {
	for _, tc := range []struct {
		name, xml string
		want      bool
	}{
		{"tableParts count 0", `<sheetData/><tableParts count="0"/>`, false},
		{"rowBreaks count 0", `<sheetData/><rowBreaks count="0"/>`, false},
		{"colBreaks", `<sheetData/><colBreaks/>`, false},
		{"mergeCells count 0", `<sheetData/><mergeCells count="0"/>`, true},
		{"cols", `<cols/><sheetData/>`, true},
		{"hyperlinks", `<sheetData/><hyperlinks/>`, true},
	} {
		t.Run(tc.name, func(t *testing.T) {
			p := baseParts().set("xl/worksheets/sheet1.xml", hdrMain+`<worksheet `+xmlnsS+`>`+tc.xml+`</worksheet>`)
			f := Check(p.zip(t))
			if got := f.HasKind(WorksheetEmpty); got != tc.want {
				t.Errorf("%s: worksheet.empty-container %v, want %v:\n%s", tc.xml, got, tc.want, f.dump())
			}
			if !tc.want && !f.Empty() {
				t.Errorf("%s: findings:\n%s", tc.xml, f.dump())
			}
		})
	}
}

// TestContainersFromSchema: the containers set is exactly the
// worksheet children whose complex type in the generated sml table has
// a required child; it is never written by hand. The members are
// listed here as a reading of sml.xsd (Transitional; the Strict
// sml.xsd declares the same minOccurs for these sixteen types), so a
// regenerated table that changes them fails here.
func TestContainersFromSchema(t *testing.T) {
	want := []string{
		"cellWatches", "cols", "conditionalFormatting", "controls", "customProperties",
		"customSheetViews", "dataValidations", "hyperlinks", "ignoredErrors", "mergeCells",
		"oleObjects", "protectedRanges", "scenarios", "sheetViews", "smartTags", "webPublishItems",
	}
	got := containers()
	if len(got) != len(want) {
		t.Errorf("containers %v, want %v", got, want)
	}
	for _, w := range want {
		if !got[w] {
			t.Errorf("%s is not a container: %v", w, got)
		}
	}
	for _, no := range []string{"tableParts", "rowBreaks", "colBreaks", "sheetData", "extLst"} {
		if got[no] {
			t.Errorf("%s is a container; the schema allows it empty", no)
		}
	}
}
