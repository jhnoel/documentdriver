package vsdxcli

import (
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// TestXMLCharsEveryField sweeps every string field of every vsdx
// operation with each character a document cannot store, written as a
// JSON escape: U+0000, U+FFFE, U+FFFF and a lone surrogate. Each plan
// is refused, never internal or io (hunt5 finding 2a: hyperlinks
// members and layer names came back as internal from the writer). A
// lone surrogate is invalid_json. The others are refused at the field
// the string is in (or inside it): text fields as invalid_operation
// before the drawing is opened; references (addresses, master and
// image names, enums) with their own refusal at the field. A layer's
// id is taken and not used (§3, Layers), so it is not swept.
func TestXMLCharsEveryField(t *testing.T) {
	dir := t.TempDir()
	drawing := filepath.Join(dir, "d.vsdx")
	seed := planFile(t, `{"ops":[`+
		`{"op":"page.set","at":"page0","layers":[{"name":"L"}]},`+
		`{"op":"object.add","at":"page0","geom":"rect","box":[72,72,100,50],"as":"x","html":"<p>abc</p>","layers":["page0/layer:L"]},`+
		`{"op":"object.add","at":"page0","geom":"ellipse","box":[300,72,80,80],"as":"y"},`+
		`{"op":"prop.add","at":"$x","name":"P","type":"string","value":"v"}]}`)
	if code, _, errs := runCLI(t, "create", seed, "-o", drawing); code != cli.ExitOK {
		t.Fatalf("create: %+v", errs)
	}
	// Each row is one op with @ where the bad string goes, the path of
	// the field holding it, and whether the field is text the drawing
	// stores (refused as invalid_operation without the drawing).
	rows := []struct {
		op, path string
		text     bool
	}{
		{`{"op":"object.add","at":"@","geom":"rect","box":[1,1,10,10]}`, "ops[0].at", false},
		{`{"op":"object.add","at":"page0","as":"@","geom":"rect","box":[1,1,10,10]}`, "ops[0].as", false},
		{`{"op":"object.add","at":"page0","kind":"@","box":[1,1,10,10]}`, "ops[0].kind", false},
		{`{"op":"object.add","at":"page0","master":"@","box":[1,1,10,10]}`, "ops[0].master", false},
		{`{"op":"object.add","at":"page0","geom":"@","box":[1,1,10,10]}`, "ops[0].geom", false},
		{`{"op":"object.add","at":"page0","geom":"rect","box":[1,1,10,10],"name":"@"}`, "ops[0].name", true},
		{`{"op":"object.add","at":"page0","geom":"rect","box":[1,1,10,10],"html":"<p>@</p>"}`, "ops[0].html", false},
		{`{"op":"object.add","at":"page0","geom":"rect","box":[1,1,10,10],"fill":"@"}`, "ops[0].fill", false},
		{`{"op":"object.add","at":"page0","geom":"rect","box":[1,1,10,10],"line":{"dash":"@"}}`, "ops[0].line.dash", false},
		{`{"op":"object.add","at":"page0","geom":"rect","box":[1,1,10,10],"line":{"begin":"@"}}`, "ops[0].line.begin", false},
		{`{"op":"object.add","at":"page0","geom":"rect","box":[1,1,10,10],"image":"@"}`, "ops[0].image", false},
		{`{"op":"object.add","at":"page0","geom":"rect","box":[1,1,10,10],"text_block":{"valign":"@"}}`, "ops[0].text_block.valign", false},
		{`{"op":"object.add","at":"page0","geom":"rect","box":[1,1,10,10],"hyperlinks":[{"address":"http://x/@"}]}`, "ops[0].hyperlinks[0].address", true},
		{`{"op":"object.add","at":"page0","geom":"rect","box":[1,1,10,10],"hyperlinks":[{"name":"@"}]}`, "ops[0].hyperlinks[0].name", false},
		{`{"op":"object.add","at":"page0","geom":"rect","box":[1,1,10,10],"layers":["@"]}`, "ops[0].layers[0]", false},
		{`{"op":"object.add","at":"page0","kind":"connector","from":[0,0],"to":[10,10],"from_glue":"@"}`, "ops[0].from_glue", false},
		{`{"op":"object.set","at":"@","name":"n"}`, "ops[0].at", false},
		{`{"op":"object.set","at":"page0/s1","name":"@"}`, "ops[0].name", true},
		{`{"op":"object.set","at":"page0/s1","to_glue":"@"}`, "ops[0].to_glue", false},
		{`{"op":"object.set","at":"page0/s1","image":"@"}`, "ops[0].image", false},
		{`{"op":"object.set","at":"page0/s1","line":{"end":{"arrow":"@"}}}`, "ops[0].line.end", false},
		{`{"op":"object.set","at":"page0/s1","text_block":{"background":"@"}}`, "ops[0].text_block.background", false},
		{`{"op":"object.set","at":"page0/s1","hyperlinks":[{"address":"@"}]}`, "ops[0].hyperlinks[0].address", true},
		{`{"op":"object.set","at":"page0/s1","hyperlinks":[{"sub_address":"@"}]}`, "ops[0].hyperlinks[0].sub_address", true},
		{`{"op":"object.set","at":"page0/s1","hyperlinks":[{"description":"@"}]}`, "ops[0].hyperlinks[0].description", true},
		{`{"op":"object.set","at":"page0/s1","hyperlinks":[{"extra_info":"@"}]}`, "ops[0].hyperlinks[0].extra_info", true},
		{`{"op":"object.set","at":"page0/s1","hyperlinks":[{"frame":"@"}]}`, "ops[0].hyperlinks[0].frame", true},
		{`{"op":"object.set","at":"page0/s1","hyperlinks":[{"sort_key":"@"}]}`, "ops[0].hyperlinks[0].sort_key", true},
		{`{"op":"object.set","at":"page0/s1","layers":["page0/layer:@"]}`, "ops[0].layers[0]", false},
		{`{"op":"text.set","at":"page0/s1","html":"<p>@</p>"}`, "ops[0].html", false},
		{`{"op":"text.set","at":"page0/s1","html":"<p>a</p>","delete":["@"]}`, "ops[0].delete", false},
		{`{"op":"prop.add","at":"page0/s1","name":"@","type":"string"}`, "ops[0].name", false},
		{`{"op":"prop.add","at":"page0/s1","name":"Q","type":"@"}`, "ops[0].type", false},
		{`{"op":"prop.add","at":"page0/s1","name":"Q","type":"string","label":"@"}`, "ops[0].label", true},
		{`{"op":"prop.add","at":"page0/s1","name":"Q","type":"string","value":"@"}`, "ops[0].value", true},
		{`{"op":"prop.add","at":"page0/s1","name":"Q","type":"string","format":"@"}`, "ops[0].format", true},
		{`{"op":"prop.set","at":"page0/s1/prop:@","value":"v"}`, "ops[0].at", false},
		{`{"op":"prop.set","at":"page0/s1/prop:P","value":"@"}`, "ops[0].value", true},
		{`{"op":"page.add","name":"@"}`, "ops[0].name", true},
		{`{"op":"page.add","name":"n","as":"@"}`, "ops[0].as", false},
		{`{"op":"page.add","name":"n","at":"@"}`, "ops[0].at", false},
		{`{"op":"page.add","name":"n","position":"@"}`, "ops[0].position", false},
		{`{"op":"page.add","name":"n","orientation":"@"}`, "ops[0].orientation", false},
		{`{"op":"page.add","name":"n","background_page":"@"}`, "ops[0].background_page", false},
		{`{"op":"page.rename","at":"@","name":"n"}`, "ops[0].at", false},
		{`{"op":"page.rename","at":"page0","name":"@"}`, "ops[0].name", true},
		{`{"op":"page.set","at":"page0","orientation":"@"}`, "ops[0].orientation", false},
		{`{"op":"page.set","at":"page0","background_page":"@"}`, "ops[0].background_page", false},
		{`{"op":"page.set","at":"page0","layers":[{"name":"@"}]}`, "ops[0].layers[0].name", true},
		{`{"op":"page.set","at":"page0","layers":[{"index":0,"name":"@"}]}`, "ops[0].layers[0].name", true},
		{`{"op":"object.move","at":"@","dx":1}`, "ops[0].at", false},
		{`{"op":"object.delete","at":"@"}`, "ops[0].at", false},
		{`{"op":"object.duplicate","at":"page0/s1","as":"@"}`, "ops[0].as", false},
		{`{"op":"object.reorder","at":"page0/s1","to":"@"}`, "ops[0].to", false},
		{`{"op":"object.reorder","at":"page0/s1","to":"front","position":"@"}`, "ops[0].position", false},
		{`{"op":"text.replace","at":"page0/s1","select":"@","with":"x"}`, "ops[0].select", false},
		{`{"op":"text.replace","at":"page0/s1","select":"abc","with":"@"}`, "ops[0].with", true},
		{`{"op":"prop.delete","at":"@"}`, "ops[0].at", false},
		{`{"op":"page.delete","at":"@"}`, "ops[0].at", false},
		{`{"op":"page.reorder","at":"page0","to":"@","position":"after"}`, "ops[0].to", false},
		{`{"op":"group.create","at":["page0/s1","@"]}`, "ops[0].at", false},
		{`{"op":"group.create","at":["page0/s1","page0/s2"],"as":"@"}`, "ops[0].as", false},
		{`{"op":"group.create","at":["page0/s1","page0/s2"],"name":"@"}`, "ops[0].name", true},
		{`{"op":"group.ungroup","at":"@"}`, "ops[0].at", false},
	}
	for _, f := range []string{"title", "subject", "creator", "keywords", "description", "category", "content_status"} {
		rows = append(rows, struct {
			op, path string
			text     bool
		}{`{"op":"document.set_properties","` + f + `":"@"}`, "ops[0]." + f, true})
	}
	for _, row := range rows {
		for _, ch := range []string{`\u0000`, `￾`, `￿`, `\ud800`} {
			plan := planFile(t, `{"ops":[`+strings.ReplaceAll(row.op, "@", "a"+ch)+`]}`)
			code, _, errs := runCLI(t, "apply", drawing, plan, "--dry-run")
			name := row.op + " " + ch
			if code == cli.ExitOK {
				t.Errorf("%s: applied", name)
				continue
			}
			for _, e := range errs {
				// image is a file path: a file that cannot be read is io (§3, Pictures).
				if e.Code == cli.CodeInternal || e.Code == cli.CodeIO && e.Path != "ops[0].image" {
					t.Errorf("%s: %s at %q: %s", name, e.Code, e.Path, e.Message)
				}
			}
			if ch == `\ud800` {
				if errs[0].Code != cli.CodeInvalidJSON {
					t.Errorf("%s: %+v, want invalid_json", name, errs)
				}
				continue
			}
			if !strings.HasPrefix(errs[0].Path, row.path) {
				t.Errorf("%s: %+v, want the refusal at %s", name, errs, row.path)
			}
			if !row.text {
				continue
			}
			code, _, errs = runCLI(t, "apply", filepath.Join(dir, "missing.vsdx"), plan)
			if code != cli.ExitFailed || errs[0].Code != cli.CodeInvalidOperation || errs[0].Path != row.path {
				t.Errorf("%s without the drawing: exit %d %+v, want invalid_operation at %s", name, code, errs, row.path)
			}
		}
	}
}
