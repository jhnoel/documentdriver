package apply

import (
	"slices"
	"testing"
)

// TestDeletedContentOfInsertedParagraph: deleted does not list the
// equation of a paragraph the plan inserted (docs/contract.md §4); an
// equation of the input it lists.
func TestDeletedContentOfInsertedParagraph(t *testing.T) {
	const math = `<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>x</m:t></m:r></m:oMath>`
	path := writeDocx(t, `<w:p w14:paraId="0000000A"><w:r><w:t>a</w:t></w:r>`+math+`</w:p>`)
	r := commit(t, path, opsText(t, path, "direct", `[{"op":"paragraph.insert","at":"0000000A","position":"after","html":"a <equation display=\"inline\">x^2</equation> b","as":"n"},{"op":"equation.delete","at":"$n"},{"op":"equation.delete","at":"0000000A"}]`))
	if r.Outcome != Committed {
		t.Fatalf("%s %+v", r.Outcome, r.Diagnostic)
	}
	if want := []string{"0000000A/equation:1"}; !slices.Equal(r.Deleted, want) {
		t.Errorf("deleted %v, want %v", r.Deleted, want)
	}
}
