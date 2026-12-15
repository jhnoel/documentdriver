package apply

import (
	"encoding/json"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/read"
)

// pointsBody is a section ending at paragraph A whose page size and
// margins are stored in twips, one margin as a universal measure (1cm,
// 567 twips as Word reads it), with two columns of their own widths.
const pointsBody = `<w:p w14:paraId="0000000A"><w:pPr><w:sectPr><w:pgSz w:w="12240" w:h="15840"/>` +
	`<w:pgMar w:top="1440" w:right="1cm" w:bottom="1440" w:left="1800" w:header="720" w:footer="708" w:gutter="0"/>` +
	`<w:cols w:num="2" w:space="709" w:equalWidth="0"><w:col w:w="4000" w:space="709"/><w:col w:w="4000"/></w:cols>` +
	`</w:sectPr></w:pPr><w:r><w:t>a</w:t></w:r></w:p>`

// firstSection returns the first section the document read of path
// shows, as JSON.
func firstSection(t *testing.T, path string) map[string]json.RawMessage {
	t.Helper()
	res, err := read.Read(mustRead(t, path), "document", "", read.Options{Equation: math.OMMLToLaTeX})
	if err != nil {
		t.Fatal(err)
	}
	s, err := read.Encode(res.Object(), false)
	if err != nil {
		t.Fatal(err)
	}
	var doc struct {
		Sections []map[string]json.RawMessage `json:"sections"`
	}
	if err := json.Unmarshal([]byte(s), &doc); err != nil {
		t.Fatal(err)
	}
	return doc.Sections[0]
}

// TestSectionLengthsInPoints: read shows a section's page size, margins
// and column lengths in points, the unit the section operations take
// (a universal measure rounded to the twip, as Word reads it); read's
// margins and page size sent back write nothing; margins that leave no
// text area are refused at the field.
func TestSectionLengthsInPoints(t *testing.T) {
	path := writeDocx(t, pointsBody)
	s := firstSection(t, path)
	for key, want := range map[string]string{
		"page_size": `{"h":792,"w":612}`,
		"margins":   `{"bottom":72,"footer":35.4,"gutter":0,"header":36,"left":90,"right":28.35,"top":72}`,
		"columns":   `{"definitions":[{"spacing":35.45,"width":200},{"width":200}],"equalWidth":"0","num":"2","space":35.45}`,
	} {
		if got := string(s[key]); got != want {
			t.Errorf("%s = %s, want %s", key, got, want)
		}
	}
	var m map[string]float64
	if err := json.Unmarshal(s["margins"], &m); err != nil {
		t.Fatal(err)
	}
	var size map[string]float64
	if err := json.Unmarshal(s["page_size"], &size); err != nil {
		t.Fatal(err)
	}
	back, err := json.Marshal(map[string]any{"op": "section.set_margins", "at": "section:0000000A",
		"top": m["top"], "right": m["right"], "bottom": m["bottom"], "left": m["left"],
		"header": m["header"], "footer": m["footer"], "gutter": m["gutter"]})
	if err != nil {
		t.Fatal(err)
	}
	layout := `{"op":"section.set_layout","at":"section:0000000A","width":` + jsonNum(size["w"]) + `,"height":` + jsonNum(size["h"]) + `}`
	for _, mode := range []string{"direct", "track"} {
		path := writeDocx(t, pointsBody)
		c := commit(t, path, opsText(t, path, mode, `[`+string(back)+`,`+layout+`]`))
		if c.Outcome != Committed || len(c.Parts) != 0 {
			t.Errorf("%s: read's values sent back: %s %v %+v\n%s", mode, c.Outcome, c.Parts, c.Diagnostic, mainXML(t, path))
		}
	}
	for _, c := range []struct{ ops, path string }{
		{`[{"op":"section.set_margins","at":"section:0000000A","left":300,"right":312}]`, "ops[0].left"},
		{`[{"op":"section.set_margins","at":"section:0000000A","right":600}]`, "ops[0].right"},
		{`[{"op":"section.set_margins","at":"section:0000000A","top":400,"bottom":392}]`, "ops[0].top"},
		{`[{"op":"section.set_margins","at":"section:0000000A","bottom":800}]`, "ops[0].bottom"},
	} {
		path := writeDocx(t, pointsBody)
		r, _ := runText(path, opsText(t, path, "direct", c.ops), Options{})
		if r.Outcome != Rejected || r.Diagnostic.Code != "invalid_operation" || r.Diagnostic.Path != c.path {
			t.Errorf("%s: %s %+v", c.ops, r.Outcome, r.Diagnostic)
		}
	}
	path = writeDocx(t, pointsBody)
	if c := commit(t, path, opsText(t, path, "direct", `[{"op":"section.set_margins","at":"section:0000000A","left":300,"right":311.95}]`)); c.Outcome != Committed {
		t.Errorf("a text area of one twip: %+v", c.Diagnostic)
	}
}

// jsonNum formats a number as JSON.
func jsonNum(f float64) string {
	b, err := json.Marshal(f)
	if err != nil {
		panic(err)
	}
	return strings.TrimSpace(string(b))
}
