package read

import (
	"os"
	"regexp"
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/docx/math"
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
			t.Fatalf("read %s shows %v, want %v (fixture)\n%s", c.view, shown, c.want, r.Value["markup"])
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

// shownIDs are the paragraph addresses read's markup gives (on p and
// h1..h6 elements, in any story).
var shownIDs = regexp.MustCompile(`<(?:p|h[1-6]) id="([0-9A-F]{8}(?:~[0-9]+)?)"`)

// TestFindIDsShownCorpus: on the docx fixtures and, with DOCX_CORPUS set,
// every corpus document, every id find "" lists in a view is an id
// read's markup of that view shows (R3, contract §8), in all three views.
func TestFindIDsShownCorpus(t *testing.T) {
	corpustest.Each(t, fixtureFiles(t), func(t *testing.T, f corpustest.File) {
		b, err := os.ReadFile(f.Path) //nolint:gosec // G304: a fixture or corpus file
		if err != nil {
			t.Fatal(err)
		}
		opt := Options{Equation: math.OMMLToLaTeX}
		for _, v := range []string{"markup", "final", "original"} {
			r, err := Read(b, "document", v, opt)
			if err != nil {
				return // a document read refuses has no ids to compare
			}
			shown := map[string]bool{}
			for _, m := range shownIDs.FindAllStringSubmatch(r.Value["markup"].(string), -1) {
				shown[m[1]] = true
			}
			fr, err := Find(b, "", false, v, opt)
			if err != nil {
				t.Fatalf("find --view %s: %v", v, err)
			}
			var missing []string
			for _, m := range fr.Value["matches"].([]any) {
				if id, ok := m.(Object)["id"].(string); ok && !shown[id] {
					missing = append(missing, id)
				}
			}
			if len(missing) > 0 {
				t.Errorf("--view %s: find lists %d ids read does not show: %v", v, len(missing), missing)
			}
		}
	})
}

// joinedParagraphs is a body whose paragraph 02 has a deleted mark and
// deleted text (the final view joins it into 03), whose paragraph 04 is
// wholly inserted with its mark (the original view drops it), whose
// paragraph 05 has an inserted mark and live text (the original view
// joins it into 06), and whose paragraph 07 has a deleted mark and ends
// a section (accepting the deletion joins it, section break and all,
// into 08).
const joinedParagraphs = `<w:p w14:paraId="00000001"><w:r><w:t>before</w:t></w:r></w:p>` +
	`<w:p w14:paraId="00000002"><w:pPr><w:rPr><w:del w:id="1" w:author="A" w:date="2020-01-01T00:00:00Z"/></w:rPr></w:pPr>` +
	`<w:del w:id="2" w:author="A" w:date="2020-01-01T00:00:00Z"><w:r><w:delText>gone</w:delText></w:r></w:del></w:p>` +
	`<w:p w14:paraId="00000003"><w:r><w:t>after del</w:t></w:r></w:p>` +
	`<w:p w14:paraId="00000004"><w:pPr><w:rPr><w:ins w:id="3" w:author="A" w:date="2020-01-01T00:00:00Z"/></w:rPr></w:pPr>` +
	`<w:ins w:id="4" w:author="A" w:date="2020-01-01T00:00:00Z"><w:r><w:t>new</w:t></w:r></w:ins></w:p>` +
	`<w:p w14:paraId="00000005"><w:pPr><w:rPr><w:ins w:id="5" w:author="A" w:date="2020-01-01T00:00:00Z"/></w:rPr></w:pPr><w:r><w:t>half</w:t></w:r></w:p>` +
	`<w:p w14:paraId="00000006"><w:r><w:t>end</w:t></w:r></w:p>` +
	`<w:p w14:paraId="00000007"><w:pPr><w:rPr><w:del w:id="6" w:author="A" w:date="2020-01-01T00:00:00Z"/></w:rPr><w:sectPr/></w:pPr><w:r><w:t>last of section</w:t></w:r></w:p>` +
	`<w:p w14:paraId="00000008"><w:r><w:t>next section</w:t></w:r></w:p>`

// TestFindLeavesOutJoinedParagraphs: a paragraph the view joins into the
// next (its mark deleted in the final view, inserted in the original
// view) or drops (wholly inserted, in the original view) is not shown by
// read with its own address, so find does not list it in that view; in
// the markup view both list every paragraph (R3, contract §8).
func TestFindLeavesOutJoinedParagraphs(t *testing.T) {
	in := docOnly(t, joinedParagraphs)
	for _, c := range []struct {
		view string
		want []string
	}{
		{"markup", []string{"00000001", "00000002", "00000003", "00000004", "00000005", "00000006", "00000007", "00000008"}},
		{"final", []string{"00000001", "00000003", "00000004", "00000005", "00000006", "00000008"}},
		{"original", []string{"00000001", "00000002", "00000003", "00000006", "00000007", "00000008"}},
	} {
		r, err := Read(in, "document", c.view, Options{})
		if err != nil {
			t.Fatalf("read %s: %v", c.view, err)
		}
		var shown []string
		for _, m := range shownIDs.FindAllStringSubmatch(r.Value["markup"].(string), -1) {
			shown = append(shown, m[1])
		}
		if !slices.Equal(shown, c.want) {
			t.Fatalf("read %s shows %v, want %v (fixture)\n%s", c.view, shown, c.want, r.Value["markup"])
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
