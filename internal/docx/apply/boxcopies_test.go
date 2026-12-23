package apply

import (
	"encoding/json"
	"fmt"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// boxNS are the namespace declarations of a document with text boxes.
const boxNS = nsDecl + ` xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"` +
	` xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"` +
	` xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:v="urn:schemas-microsoft-com:vml"`

// boxPara is a paragraph with an id and a text, then the runs in more.
func boxPara(id, text, more string) string {
	return `<w:p w14:paraId="` + id + `"><w:r><w:t>` + text + `</w:t></w:r>` + more + `</w:p>`
}

// twoCopies is a run with a text box Word stores twice: the DrawingML box
// holding choice and its VML copy holding fallback.
func twoCopies(docPr int, choice, fallback string) string {
	return fmt.Sprintf(`<w:r><mc:AlternateContent><mc:Choice Requires="wps"><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0">`+
		`<wp:extent cx="1000000" cy="500000"/><wp:docPr id="%d" name="Box"/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape">`+
		`<wps:wsp><wps:cNvSpPr txBox="1"/><wps:spPr/><wps:txbx><w:txbxContent>%s</w:txbxContent></wps:txbx><wps:bodyPr/></wps:wsp></a:graphicData></a:graphic></wp:inline></w:drawing></mc:Choice>`+
		`<mc:Fallback><w:pict><v:shape style="width:80pt;height:40pt"><v:textbox><w:txbxContent>%s</w:txbxContent></v:textbox></v:shape></w:pict></mc:Fallback></mc:AlternateContent></w:r>`, docPr, choice, fallback)
}

// boxedRevisions is a text box paragraph with an insertion, a deletion
// and an inserted paragraph mark, and the paragraph after it.
const boxedRevisions = `<w:p w14:paraId="0000001A"><w:pPr><w:rPr><w:ins w:id="21" w:author="Ann" w:date="2026-01-02T03:04:05Z"/></w:rPr></w:pPr><w:r><w:t>kept</w:t></w:r>` +
	`<w:ins w:id="22" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:r><w:t>added</w:t></w:r></w:ins>` +
	`<w:del w:id="23" w:author="Bob" w:date="2026-01-02T03:04:05Z"><w:r><w:delText>gone</w:delText></w:r></w:del></w:p>` +
	`<w:p w14:paraId="0000001B"><w:r><w:t>end</w:t></w:r></w:p>`

// boxesBody is a body with a text box stored twice that holds a second
// one, a box with tracked changes, a VML box alone and a box in a cell.
func boxesBody() string {
	inner := boxPara("00000013", "Nested Acme", "")
	outer := boxPara("00000011", "First Acme", "") + boxPara("00000012", "Outer Acme", twoCopies(2, inner, inner))
	cell := boxPara("00000015", "Cell Acme", "")
	return boxPara("00000001", "Host", twoCopies(1, outer, outer)) +
		boxPara("00000002", "Changes", twoCopies(3, boxedRevisions, boxedRevisions)) +
		boxPara("00000003", "Old", `<w:r><w:pict><v:shape style="width:80pt;height:40pt"><v:textbox><w:txbxContent>`+boxPara("00000014", "Old Acme", "")+`</w:txbxContent></v:textbox></v:shape></w:pict></w:r>`) +
		`<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="2000"/></w:tblGrid><w:tr><w:tc>` + boxPara("00000004", "In a cell", twoCopies(4, cell, cell)) + `</w:tc></w:tr></w:tbl>` +
		boxPara("00000005", "Last", "")
}

// boxCopiesOf returns the stored copies of the text boxes of the main
// document of the package b.
func boxCopiesOf(t *testing.T, b []byte) []model.BoxCopy {
	t.Helper()
	d, err := model.OpenDocument(b)
	if err != nil {
		t.Fatal(err)
	}
	return model.FindTextBoxes(d.XML.Root()).Copies
}

// TestTextBoxCopiesStayEqual: whatever operation edits a paragraph of a
// text box Word stores twice, both copies read the same afterwards, the
// result has no text-box-copy hazard, and a box the plan did not reach
// keeps its bytes.
func TestTextBoxCopiesStayEqual(t *testing.T) {
	for _, c := range []struct{ name, op, modes, changed string }{
		{"revise all", `{"op":"text.revise","all":true,"edits":[{"select":"Acme","with":"Zed","all":true}]}`, "track direct", "00000011 00000012 00000013 00000014 00000015"},
		{"revise one", `{"op":"text.revise","at":"00000013","edits":[{"select":"Acme","with":"Zed"}]}`, "track direct", "00000013"},
		{"replace", `{"op":"text.replace","at":"00000011","select":"Acme","with":"Zed"}`, "track direct", "00000011"},
		{"insert", `{"op":"text.insert","at":"00000015","position":"after","select":"Acme","html":" more"}`, "track direct", "00000015"},
		{"format", `{"op":"text.format","at":"00000011","select":"Acme","bold":true}`, "track direct", "00000011"},
		{"paragraph format", `{"op":"paragraph.format","at":"00000011","alignment":"center"}`, "track direct", "00000011"},
		{"paragraph replace", `{"op":"paragraph.replace","at":"00000011","html":"<b>New</b> words"}`, "track direct", "00000011"},
		{"accept", `{"op":"revision.accept","all":true}`, "direct", "0000001A"},
		{"reject", `{"op":"revision.reject","all":true}`, "direct", "0000001B"},
		{"accept one mark", `{"op":"revision.accept","at":"revision:21"}`, "direct", "0000001A"},
		{"reject one mark", `{"op":"revision.reject","at":["0000001A"]}`, "direct", "0000001B"},
		{"convert", `{"op":"revision.convert_to_formatting","at":["0000001A"]}`, "direct", "0000001A"},
		{"comment", `{"op":"comment.add","at":"00000011","text":"c"}`, "direct", "00000011 comment:0"},
	} {
		for _, mode := range strings.Fields(c.modes) {
			path := writeDocxNS(t, boxNS, boxesBody())
			r, err := runText(path, opsText(t, path, mode, "["+c.op+"]"), Options{View: viewOpt})
			if err != nil {
				t.Fatal(err)
			}
			if r.Outcome == Rejected {
				t.Errorf("%s %s: %+v", c.name, mode, r.Diagnostic)
				continue
			}
			for _, h := range r.Hazards {
				if h.Kind == hazardBoxCopy {
					t.Errorf("%s %s: %+v", c.name, mode, h)
				}
			}
			pairs := boxCopiesOf(t, r.Snapshot)
			if len(pairs) != 4 { // those of read's boxes: none inside a stored copy
				t.Errorf("%s %s: %d stored copies, want 4", c.name, mode, len(pairs))
			}
			for _, p := range pairs {
				if !p.Same() {
					t.Errorf("%s %s: the copies differ:\n%s\n%s", c.name, mode, p.Shown[0].RawString(), p.Other[0].RawString())
				}
			}
			for _, id := range strings.Fields(c.changed) {
				if !strings.HasPrefix(id, "comment:") && r.Markup[id] == "" {
					t.Errorf("%s %s: changed %v, no markup of %s", c.name, mode, r.Changed, id)
				}
			}
			for _, id := range r.Changed {
				if !strings.Contains(c.changed, id) {
					t.Errorf("%s %s: changed lists %s, want only %s", c.name, mode, id, c.changed)
				}
			}
		}
	}
}

// TestTextBoxCopyThatDiffers: a stored copy that read differently before
// the plan keeps its bytes, and the result says so.
func TestTextBoxCopyThatDiffers(t *testing.T) {
	other := boxPara("00000011", "Other Acme", "")
	body := boxPara("00000001", "Host", twoCopies(1, boxPara("00000011", "New Acme", ""), other)) + boxPara("00000002", "Last Acme", "")
	for _, mode := range []string{"track", "direct"} {
		path := writeDocxNS(t, boxNS, body)
		r, err := runText(path, opsText(t, path, mode, `[{"op":"text.revise","all":true,"edits":[{"select":"Acme","with":"Zed","all":true}]}]`), Options{View: viewOpt})
		if err != nil || r.Outcome == Rejected {
			t.Fatalf("%s: %v %+v", mode, err, r)
		}
		pair := boxCopiesOf(t, r.Snapshot)[0]
		if got := pair.Other[0].RawString(); !strings.Contains(got, other) {
			t.Errorf("%s: the copy changed: %s", mode, got)
		}
		if !strings.Contains(pair.Shown[0].RawString(), "Zed") {
			t.Errorf("%s: the shown box did not change", mode)
		}
		var ids []string
		for _, h := range r.Hazards {
			if h.Kind == hazardBoxCopy {
				ids = append(ids, h.ID)
			}
		}
		if len(ids) != 1 || ids[0] != "00000001" {
			t.Errorf("%s: text-box-copy hazards at %v, want the host 00000001", mode, ids)
		}
	}
	path := writeDocxNS(t, boxNS, body)
	r, err := runText(path, opsText(t, path, "direct", `[{"op":"text.replace","at":"00000002","select":"Acme","with":"Zed"}]`), Options{View: viewOpt})
	if err != nil || r.Outcome == Rejected {
		t.Fatalf("%v %+v", err, r)
	}
	for _, h := range r.Hazards {
		if h.Kind == hazardBoxCopy {
			t.Errorf("an edit elsewhere reports %+v", h)
		}
	}
}

// TestTextBoxParagraphsRoundTrip: read and find show each text box
// paragraph once, with the address the operations take; sending it back
// as shown writes nothing; and the stored copy's address is not_found.
func TestTextBoxParagraphsRoundTrip(t *testing.T) {
	path := writeDocxNS(t, boxNS, boxesBody())
	b := mustRead(t, path)
	opt := read.Options{Equation: math.OMMLToLaTeX}
	found, err := read.Find(b, "Acme", false, "", opt)
	if err != nil {
		t.Fatal(err)
	}
	var ids []string
	for _, m := range found.Object()["matches"].([]any) {
		o := m.(read.Object)
		if o["story"] != "text_box" {
			t.Errorf("find: %+v, want the story text_box", o)
		}
		id, _ := o["id"].(string)
		ids = append(ids, id)
	}
	if got := strings.Join(ids, " "); got != "00000011 00000012 00000013 00000014 00000015" {
		t.Errorf("find: %s", got)
	}
	doc, err := read.Read(b, "document", "", opt)
	if err != nil {
		t.Fatal(err)
	}
	markup, _ := doc.Object()["markup"].(string)
	for _, id := range append(ids, "0000001B") {
		if strings.Count(markup, `id="`+id+`"`) != 1 {
			t.Errorf("read shows %s %d times: %s", id, strings.Count(markup, `id="`+id+`"`), markup)
			continue
		}
		p := markup[strings.Index(markup, `<p id="`+id+`"`):]
		html, err := json.Marshal(p[:strings.Index(p, "</p>")+4])
		if err != nil {
			t.Fatal(err)
		}
		for _, mode := range []string{"track", "direct"} {
			r, err := runText(path, opsText(t, path, mode, `[{"op":"paragraph.replace","at":"`+id+`","html":`+string(html)+`}]`), Options{View: viewOpt})
			if err != nil || r.Outcome == Rejected || len(r.Parts) != 0 {
				t.Errorf("%s: %s sent back as shown: %v %+v, want nothing written", mode, id, err, r)
			}
		}
	}
	r, err := runText(path, opsText(t, path, "direct", `[{"op":"text.replace","at":"00000011~2","select":"Acme","with":"Zed"}]`), Options{View: viewOpt})
	if err != nil {
		t.Fatal(err)
	}
	if r.Outcome != Rejected || r.Diagnostic.Code != "not_found" || r.Diagnostic.Path != "ops[0].at" || !strings.Contains(r.Diagnostic.Message, "copy") {
		t.Errorf("the stored copy's address: %+v, want not_found naming the copy", r.Diagnostic)
	}
}

// TestScalingTextBoxes: read, and an edit of every text box, cost in
// proportion to the number of boxes.
func TestScalingTextBoxes(t *testing.T) {
	body := func(n int) string {
		var b strings.Builder
		for i := range n {
			p := boxPara(fmt.Sprintf("%08X", 2*i+2), "at it", "")
			b.WriteString(boxPara(fmt.Sprintf("%08X", 2*i+1), "host", twoCopies(i+1, p, p)))
		}
		return b.String()
	}
	reading := func(n int) (func() error, error) {
		b := mustRead(t, writeDocxNS(t, boxNS, body(n)))
		opt := read.Options{Equation: math.OMMLToLaTeX}
		return func() error { _, err := read.Read(b, "document", "", opt); return err }, nil
	}
	laws.Scales(t, "docx read, text boxes", reading)
	laws.TimeScales(t, "docx read, text boxes", reading)
	revise := func(n int) (func() error, error) { return reviseAllNS(t, boxNS, body(n)) }
	laws.Scales(t, "docx apply text.revise, text boxes", revise)
	laws.TimeScales(t, "docx apply text.revise, text boxes", revise)
}
