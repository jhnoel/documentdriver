package apply

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestCommentsDrawingOfHeader: deleting a sheet's last note keeps the
// drawing, emptied, when legacyDrawingHF uses it, by the same
// relationship or by its own; a note can be added again.
func TestCommentsDrawingOfHeader(t *testing.T) {
	xlsxtest.Skip(t, func() {
		for _, rid := range []string{"rIdV1", "rIdH1"} {
			b := cmBook()
			b.Parts[0].Body = strings.Replace(cmComments1, `<comment ref="C3" authorId="1"><text><t>Plain note</t></text></comment>`, "", 1)
			b.Parts[1].Body = cmVML("1", cmNote("1025", "0", "0"))
			b.Sheets[0].End += `<legacyDrawingHF r:id="` + rid + `"/>`
			if rid == "rIdH1" {
				b.Sheets[0].Rels = append(b.Sheets[0].Rels, `<Relationship Id="rIdH1" Type="`+ctypes.RelVmlDrawing+`" Target="../drawings/vmlDrawing1.vml"/>`)
			}
			del := &ops.CommentDelete{At: ops.AtCell("Budget!A1")}
			_, _, after, err := tbRun(t, b, del)
			if err != nil {
				t.Fatal(err)
			}
			x, rels := partOf(t, after, "xl/worksheets/sheet1.xml"), partOf(t, after, hlRels)
			if strings.Contains(x, "<legacyDrawing ") || !strings.Contains(x, `<legacyDrawingHF r:id="`+rid+`"/>`) {
				t.Errorf("%s: sheet\n%s", rid, x)
			}
			if !strings.Contains(rels, `"`+rid+`"`) || strings.Contains(rels, "rIdC1") || strings.Contains(rels, `"rIdV1"`) != (rid == "rIdV1") {
				t.Errorf("%s: relationships\n%s", rid, rels)
			}
			if d := partOf(t, after, "xl/drawings/vmlDrawing1.vml"); d == "" || strings.Contains(d, "<v:shape ") {
				t.Errorf("%s: drawing %q", rid, d)
			}
			_, _, after, err = tbRun(t, b, del, &ops.CommentAdd{At: ops.AtCell("Budget!B2"), Text: "y", Author: "Ada"})
			if err != nil {
				t.Fatal(err)
			}
			if got := commentsOf(t, after, "Budget"); got != `[{"at":"Budget!B2","author":"Ada","text":"y"}]` {
				t.Errorf("%s: after delete and add: %s", rid, got)
			}
		}
	})
}
