package apply

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestCommentShapeIDFree: a new note's shape id is none the drawing has,
// whether on a shape of a group or as the o:spid of a named shape.
func TestCommentShapeIDFree(t *testing.T) {
	xlsxtest.Skip(t, func() {
		for _, c := range []struct{ shapes, id string }{
			{`<v:shape id="Button_1" o:spid="_x0000_s1025"/>`, "1026"},
			{`<v:group id="_x0000_s1025"><v:shape id="_x0000_s1026"/><v:group id="g"><v:shape id="_x0000_s1027"/></v:group></v:group>`, "1028"},
			{`<v:shape id="_x0000_s1025"/><v:shape id="Button_1" o:spid="_x0000_s1030"/>`, "1026"},
		} {
			b := cmBook()
			b.Sheets[0].Rels = b.Sheets[0].Rels[1:]
			b.Parts[1].Body = cmVML("1", c.shapes)
			_, _, after, err := tbRun(t, b, &ops.CommentAdd{At: ops.AtCell("Budget!B2"), Text: "x", Author: "Ada"})
			if err != nil {
				t.Fatal(err)
			}
			d := partOf(t, after, "xl/drawings/vmlDrawing1.vml")
			if !strings.Contains(d, `<v:shape id="_x0000_s`+c.id+`" type="#_x0000_t202"`) {
				t.Errorf("no note shape %s in\n%s", c.id, d)
			}
		}
	})
}
