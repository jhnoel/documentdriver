package read

import (
	"regexp"
	"slices"
	"testing"
)

// mergedTable is a body with a table whose second column is vertically
// merged over rows 1 and 2 (paragraph 22 is in the continuation cell),
// a third row deleted by a tracked change whose second cell continues
// the merge, and, in a second table, a continuation cell with no restart
// above it (paragraph 41, which read shows as an ordinary cell).
const mergedTable = `<w:p w14:paraId="00000001"><w:r><w:t>before</w:t></w:r></w:p>` +
	`<w:tbl><w:tblGrid><w:gridCol/><w:gridCol/></w:tblGrid>` +
	`<w:tr><w:tc><w:p w14:paraId="00000011"><w:r><w:t>a1</w:t></w:r></w:p></w:tc>` +
	`<w:tc><w:tcPr><w:vMerge w:val="restart"/></w:tcPr><w:p w14:paraId="00000012"><w:r><w:t>b1</w:t></w:r></w:p></w:tc></w:tr>` +
	`<w:tr><w:tc><w:p w14:paraId="00000021"><w:r><w:t>a2</w:t></w:r></w:p></w:tc>` +
	`<w:tc><w:tcPr><w:vMerge/></w:tcPr><w:p w14:paraId="00000022"><w:r><w:t>b2 hidden</w:t></w:r></w:p></w:tc></w:tr>` +
	`<w:tr><w:trPr><w:del w:id="9" w:author="A" w:date="2020-01-01T00:00:00Z"/></w:trPr>` +
	`<w:tc><w:p w14:paraId="00000031"><w:r><w:t>a3</w:t></w:r></w:p></w:tc>` +
	`<w:tc><w:tcPr><w:vMerge/></w:tcPr><w:p w14:paraId="00000032"><w:r><w:t>b3 hidden</w:t></w:r></w:p></w:tc></w:tr>` +
	`</w:tbl>` +
	`<w:tbl><w:tblGrid><w:gridCol/></w:tblGrid>` +
	`<w:tr><w:tc><w:tcPr><w:vMerge/></w:tcPr><w:p w14:paraId="00000041"><w:r><w:t>orphan</w:t></w:r></w:p></w:tc></w:tr>` +
	`</w:tbl>` +
	`<w:p w14:paraId="00000051"><w:r><w:t>after</w:t></w:r></w:p>`

// markupParagraphIDs are the paragraph ids read's markup shows (table,
// row and cell addresses left out).
var markupParagraphIDs = regexp.MustCompile(`<p id="([0-9A-F]{8}(?:~[0-9]+)?)"`)

// TestFindShowsWhatReadShows: in every view, find "" lists exactly the
// paragraphs read's markup shows, so a paragraph of a vertically merged
// continuation cell (folded into the rowspan above) or of a row the view
// removes is not listed, and an orphan continuation cell, which read
// shows, is (R3, contract §8).
func TestFindShowsWhatReadShows(t *testing.T) {
	in := docOnly(t, mergedTable)
	for _, c := range []struct {
		view string
		want []string
	}{
		{"markup", []string{"00000001", "00000011", "00000012", "00000021", "00000031", "00000041", "00000051"}},
		{"final", []string{"00000001", "00000011", "00000012", "00000021", "00000041", "00000051"}},
		{"original", []string{"00000001", "00000011", "00000012", "00000021", "00000031", "00000041", "00000051"}},
	} {
		r, err := Read(in, "document", c.view, Options{})
		if err != nil {
			t.Fatalf("read %s: %v", c.view, err)
		}
		var shown []string
		for _, m := range markupParagraphIDs.FindAllStringSubmatch(r.Value["markup"].(string), -1) {
			shown = append(shown, m[1])
		}
		if !slices.Equal(shown, c.want) {
			t.Fatalf("read %s shows %v, want %v (fixture)", c.view, shown, c.want)
		}
		f, err := Find(in, "", false, c.view, Options{})
		if err != nil {
			t.Fatalf("find %s: %v", c.view, err)
		}
		var found []string
		for _, m := range f.Value["matches"].([]any) {
			found = append(found, m.(Object)["id"].(string))
		}
		if !slices.Equal(found, c.want) {
			t.Errorf("find %q --view %s lists %v, want what read shows: %v", "", c.view, found, c.want)
		}
	}
}
