package apply

import (
	"strings"
	"testing"
)

// boundsBody is one paragraph in a section with margins of its own.
const boundsBody = `<w:p w14:paraId="0000000A"><w:pPr><w:sectPr><w:pgSz w:w="12240" w:h="15840"/>` +
	`<w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/>` +
	`</w:sectPr></w:pPr><w:r><w:t>Outro</w:t></w:r></w:p>`

// TestLengthBounds: paragraph spacing, font size and section margins
// out of the range Word stores are refused at the field (never written
// as int64-saturated or 2000000000 half-points), and a font size that
// is not a multiple of half a point (which would be stored rounded) is
// refused; the bounds themselves are written and read back as given.
func TestLengthBounds(t *testing.T) {
	for _, c := range []struct{ op, path string }{
		{`{"op":"paragraph.format","at":"0000000A","space_before":1e300}`, "ops[0].space_before"},
		{`{"op":"paragraph.format","at":"0000000A","space_after":1584.05}`, "ops[0].space_after"},
		{`{"op":"text.format","at":"0000000A","select":"Outro","font_size":1e9}`, "ops[0].font_size"},
		{`{"op":"text.format","at":"0000000A","select":"Outro","font_size":1638.5}`, "ops[0].font_size"},
		{`{"op":"text.format","at":"0000000A","select":"Outro","font_size":0.5}`, "ops[0].font_size"},
		{`{"op":"text.format","at":"0000000A","select":"Outro","font_size":0.1}`, "ops[0].font_size"},
		{`{"op":"text.format","at":"0000000A","select":"Outro","font_size":10.25}`, "ops[0].font_size"},
		{`{"op":"section.set_margins","at":"section:0000000A","top":1e300}`, "ops[0].top"},
		{`{"op":"section.set_margins","at":"section:0000000A","gutter":1584.05}`, "ops[0].gutter"},
		{`{"op":"section.set_margins","at":"section:0000000A","header":1e300}`, "ops[0].header"},
	} {
		path := writeDocx(t, boundsBody)
		r, _ := runText(path, opsText(t, path, "direct", `[`+c.op+`]`), Options{})
		if r == nil || r.Outcome != Rejected || r.Diagnostic.Code != "invalid_operation" || r.Diagnostic.Path != c.path {
			t.Errorf("%s: %+v", c.op, r)
		}
	}
	path := writeDocx(t, boundsBody)
	c := commit(t, path, opsText(t, path, "direct", `[{"op":"paragraph.format","at":"0000000A","space_before":1584,"space_after":0},`+
		`{"op":"text.format","at":"0000000A","select":"Outro","font_size":1638},`+
		`{"op":"section.set_margins","at":"section:0000000A","header":1584,"footer":0}]`))
	if c.Outcome != Committed {
		t.Fatalf("%+v", c.Diagnostic)
	}
	got := mainXML(t, path)
	for _, want := range []string{`w:before="31680"`, `<w:sz w:val="3276"/>`, `w:header="31680"`} {
		if !strings.Contains(got, want) {
			t.Errorf("no %s in %s", want, got)
		}
	}
	path = writeDocx(t, boundsBody)
	if c := commit(t, path, opsText(t, path, "direct", `[{"op":"text.format","at":"0000000A","select":"Outro","font_size":1}]`)); c.Outcome != Committed {
		t.Fatalf("%+v", c.Diagnostic)
	}
	if m := readMarkup(t, path); !strings.Contains(m, `font-size:1pt`) {
		t.Errorf("font_size 1 reads back as %s", m)
	}
}
