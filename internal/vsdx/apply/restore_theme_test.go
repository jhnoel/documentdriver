package apply

import (
	"encoding/json"
	"os"
	"regexp"
	"testing"

	"github.com/jhnoel/documentdriver/internal/vsdx/read"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// themeInherited patches fixture V19 so that page0/s1 stores none of
// its fill and line cells: it inherits them, V="Themed"
// F="THEMEVAL()", from the Theme style (ID 6) its style chain ends in,
// while keeping its own theme index cells (65534, the page's) and
// QuickStyle cells (100), which the theme value is evaluated with. Read
// shows its fill #5B9BD5 and its line 0.25 pt #C8C8C8 dash "1", origin
// theme, as for V19's s1 (TestPageV19Theme).
var themeInherited = map[string][2]string{
	"visio/pages/page1.xml": {
		"<Cell N='LineWeight' V='Themed' F='THEMEVAL()'/><Cell N='LineColor' V='Themed' F='THEMEVAL()'/><Cell N='LinePattern' V='Themed' F='THEMEVAL()'/><Cell N='FillForegnd' V='Themed' F='THEMEVAL()'/><Cell N='FillPattern' V='Themed' F='THEMEVAL()'/>",
		"",
	},
	"visio/document.xml": {
		"<Cell N='LineColor' V='24'/><Cell N='FillForegnd' V='25'/>",
		"<Cell N='LineWeight' V='Themed' F='THEMEVAL()'/><Cell N='LineColor' V='Themed' F='THEMEVAL()'/><Cell N='LinePattern' V='Themed' F='THEMEVAL()'/><Cell N='FillForegnd' V='Themed' F='THEMEVAL()'/><Cell N='FillPattern' V='Themed' F='THEMEVAL()'/>",
	},
}

// TestRestoreThemeInherited holds R2 (a net no-op writes nothing) for a
// fill or line read shows from the theme through an inherited Themed
// cell: sending back the value read showed, after another, removes the
// local cells the plan made (SettleCells compares a made cell with the
// theme value the shape shows without it), so nothing is written. A
// real change still writes its cells, and so does one made after a
// restore.
func TestRestoreThemeInherited(t *testing.T) {
	in := vsdxtest.Patched(t, "v19-theme", themeInherited)
	input, err := os.ReadFile(in)
	if err != nil {
		t.Fatal(err)
	}
	s1 := readThemeS1(t, input)
	if string(s1["fill"]) != `{"hex":"#5B9BD5"}` || string(s1["line"]) != `{"w":0.25,"color":{"hex":"#C8C8C8"},"dash":"1"}` {
		t.Fatalf("input page0/s1 fill %s line %s, want #5B9BD5 and 0.25 #C8C8C8 dash 1", s1["fill"], s1["line"])
	}
	const fillBack = `{"op":"object.set","at":"page0/s1","fill":{"hex":"#5B9BD5"}}`
	const lineBack = `{"op":"object.set","at":"page0/s1","line":{"w":0.25,"color":{"hex":"#C8C8C8"},"dash":"1"}}`
	for _, c := range []struct{ name, plan string }{
		{"fill none then back", `{"ops":[{"op":"object.set","at":"page0/s1","fill":"none"},` + fillBack + `]}`},
		{"fill other then back", `{"ops":[{"op":"object.set","at":"page0/s1","fill":{"hex":"#123456"}},` + fillBack + `]}`},
		{"fill identity", `{"ops":[` + fillBack + `]}`},
		{"line none then back", `{"ops":[{"op":"object.set","at":"page0/s1","line":"none"},` + lineBack + `]}`},
		{"line other then back", `{"ops":[{"op":"object.set","at":"page0/s1","line":{"w":2,"color":"#123456","dash":"3"}},` + lineBack + `]}`},
	} {
		t.Run(c.name, func(t *testing.T) {
			res, _, err := runPlan(t, in, c.plan)
			if err != nil {
				t.Fatalf("apply: %v", err)
			}
			if len(res.Parts) != 0 {
				t.Errorf("parts %v, want none", res.Parts)
			}
		})
	}
	for _, c := range []struct{ name, plan, want string }{
		{"fill other", `{"ops":[{"op":"object.set","at":"page0/s1","fill":{"hex":"#123456"}}]}`,
			`<Cell N="FillForegnd" V="#123456"/><Cell N="FillPattern" V="1"/>`},
		{"fill back then other", `{"ops":[{"op":"object.set","at":"page0/s1","fill":"none"},` + fillBack +
			`,{"op":"object.set","at":"page0/s1","fill":{"hex":"#123456"}}]}`,
			`<Cell N="FillForegnd" V="#123456"/><Cell N="FillPattern" V="1"/>`},
		{"line other color", `{"ops":[{"op":"object.set","at":"page0/s1","line":{"color":"#123456"}}]}`,
			`<Cell N="LineColor" V="#123456"/>`},
	} {
		t.Run(c.name, func(t *testing.T) {
			res, out, err := runPlan(t, in, c.plan)
			if err != nil {
				t.Fatalf("apply: %v", err)
			}
			if len(res.Parts) != 1 || res.Parts[0] != "/visio/pages/page1.xml" {
				t.Fatalf("parts %v, want page1.xml", res.Parts)
			}
			if got := themeS1Cells(t, out); got != c.want {
				t.Errorf("page0/s1 style cells %s, want %s", got, c.want)
			}
		})
	}
}

// readThemeS1 returns object page0/s1 of the drawing data as read
// shows it, decoded one level.
func readThemeS1(t *testing.T, data []byte) map[string]json.RawMessage {
	t.Helper()
	page, err := read.Page(data, "BASE", "page0", read.Options{})
	if err != nil {
		t.Fatal(err)
	}
	var pg struct {
		Objects []map[string]json.RawMessage `json:"objects"`
	}
	if err := json.Unmarshal(page, &pg); err != nil {
		t.Fatal(err)
	}
	for _, o := range pg.Objects {
		if string(o["id"]) == `"page0/s1"` {
			return o
		}
	}
	t.Fatal("no page0/s1")
	return nil
}

// themeStyleCell matches a fill or line cell of a shape sheet.
var themeStyleCell = regexp.MustCompile(`<Cell N=["'](Fill|Line)[A-Za-z]*["'][^>]*/>`)

// themeS1Cells returns the fill and line cells page0/s1 of the drawing
// at path stores, as stored, in document order.
func themeS1Cells(t *testing.T, path string) string {
	t.Helper()
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	xml, err := read.XML(data, "page0/s1")
	if err != nil {
		t.Fatal(err)
	}
	out := ""
	for _, m := range themeStyleCell.FindAllString(string(xml), -1) {
		out += m
	}
	return out
}
