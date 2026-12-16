package apply

import (
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/create"
	"github.com/jhnoel/documentdriver/internal/docx/integrity"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// engineForms are spellings of the engine that never reach a message or
// a detail an agent sees: Go package prefixes and Go formatting faults
// (rulings R6 and B14).
var engineForms = []string{"edit:", "ops:", "span:", "revise:", "opc:", "build:", "model:", "html:", "%!", "<nil>"}

// engineForm returns the first engine spelling in text, or "".
func engineForm(text string) string {
	for _, f := range engineForms {
		if strings.Contains(text, f) {
			return f
		}
	}
	return ""
}

// termsDoc builds the document the refusal rows run on: a header, a
// footnote, a list, a table, a comment on the first paragraph, and a
// last paragraph "Secondabcd" whose run "abcd" keeps its properties
// after its text, so no point inside it can be isolated. It returns the
// path and the ids of the first and the last paragraph.
func termsDoc(t *testing.T) (path, first, last string) {
	t.Helper()
	b, err := create.Build(`<header><p>Head</p></header><p>Alpha<footnote>first</footnote> beta.</p><ol><li>item</li></ol>` +
		`<table><tr><td><p>cell</p></td></tr></table><p>Second</p>`)
	if err != nil {
		t.Fatal(err)
	}
	dir := t.TempDir()
	built := filepath.Join(dir, "built.docx")
	if err := os.WriteFile(built, b, 0o600); err != nil {
		t.Fatal(err)
	}
	doc := string(zipEntries(t, b)["word/document.xml"])
	ids := regexp.MustCompile(`w14:paraId="([0-9A-F]{8})"`).FindAllStringSubmatch(doc, -1)
	first, last = ids[0][1], ids[len(ids)-1][1]
	doc = strings.Replace(doc, `<w:t>Second</w:t></w:r>`, `<w:t>Second</w:t></w:r><w:r><w:t>ab</w:t><w:rPr><w:b/></w:rPr><w:t>cd</w:t></w:r>`, 1)
	odd := withPart(t, built, dir, "word/document.xml", doc)
	path = filepath.Join(dir, "terms.docx")
	if err := runPlan(odd, path, laws.Direct, `[{"op":"comment.add","at":"`+first+`","text":"c"}]`); err != nil {
		t.Fatalf("comment.add: %v", err)
	}
	return path, first, last
}

// TestRefusalsInPlanTerms: every refusal's message is in plan terms and
// its detail in the document's names, with no engine prefix in either;
// the path is the field at fault, and ops[n] only when no field names
// what is wrong (an unreadable part the operation needs as a container:
// rulings A7, B14 and R6). A part that cannot be read is named in the
// detail, never in the message. Package relationships that cannot be
// read are no longer a refusal at an operation but an open failure
// (ruling C-batch3-3, laws.MainPartCases in internal/docx/cli's TestOpenFailures);
// the row in their place cuts the core properties part, which the
// document is given first (bases).
func TestRefusalsInPlanTerms(t *testing.T) {
	src, first, last := termsDoc(t)
	props := filepath.Join(t.TempDir(), "props.docx")
	if err := runPlan(src, props, laws.Direct, `[{"op":"document.set_properties","title":"T"}]`); err != nil {
		t.Fatalf("document.set_properties: %v", err)
	}
	bases := map[string]string{"docProps/core.xml": props} // the document a part is cut into; src for the others
	base := func(name string) string {
		if b, ok := bases[name]; ok {
			return b
		}
		return src
	}
	cut := func(name string) string { // the part's first half
		body := partOf(t, base(name), name)
		return body[:len(body)/2]
	}
	for _, c := range []struct {
		name, part, body string // part "": the document as built
		op               string
		code, path       string
		msg, detail      string // substrings; detail "" asserts none
	}{
		// rulings A7: the field that names the unreadable thing, else ops[n].
		{"header part not well formed", "word/header1.xml", cut("word/header1.xml"),
			`{"op":"header.set","at":"section:1","html":"<p>x</p>"}`, "unreadable_target", "ops[0].at", "section 1's default header cannot be read", "word/header1.xml"},
		{"settings part not well formed", "word/settings.xml", cut("word/settings.xml"),
			`{"op":"document.set_even_odd_headers","even_and_odd":true}`, "unreadable_target", "ops[0]", "the document's settings cannot be read", "word/settings.xml"},
		{"settings part with another root", "word/settings.xml", `<x/>`,
			`{"op":"document.set_even_odd_headers","even_and_odd":true}`, "unreadable_target", "ops[0]", "the document's settings cannot be read", "word/settings.xml has no w:settings root"},
		{"comments part not well formed", "word/comments.xml", cut("word/comments.xml"),
			`{"op":"comment.add","at":"` + last + `","text":"c"}`, "unreadable_target", "ops[0]", "the document's comments cannot be read", "word/comments.xml"},
		{"numbering part not well formed", "word/numbering.xml", cut("word/numbering.xml"),
			`{"op":"list.set","at":["` + last + `"],"level":0}`, "unreadable_target", "ops[0]", "list definitions (numbering) cannot be read", "word/numbering.xml"},
		{"footnotes part cut in half", "word/footnotes.xml", cut("word/footnotes.xml"),
			`{"op":"text.insert","at":"` + last + `","position":"after","html":"<footnote>n</footnote>"}`, "unreadable_target", "ops[0]", "text.insert needs a part that cannot be read", "word/footnotes.xml is not well-formed XML (line"},
		{"core properties cut in half", "docProps/core.xml", cut("docProps/core.xml"),
			`{"op":"document.set_properties","title":"T"}`, "unreadable_target", "ops[0]", "the document's properties cannot be read, so document.set_properties cannot set them", "docProps/core.xml is not well-formed XML (line "},
		// A point or selection that cannot be isolated: at the field that placed it.
		{"insertion point inside a run whose properties follow its text", "", "",
			`{"op":"text.insert","at":"` + last + `","select":"Secondab","position":"after","with":"X"}`, "operation_failed", "ops[0].select", "the insertion point cannot be isolated", "(w:rPr) follow its content"},
		{"insertion at the end of that paragraph", "", "",
			`{"op":"text.insert","at":"` + last + `","position":"after","html":"<footnote>n</footnote>"}`, "", "", "", ""},
		// Addresses, selections and html faults keep their fields.
		{"no such table", "", "", `{"op":"table.delete","at":"table:9"}`, "not_found", "ops[0].at", "table:9", ""},
		{"no such comment", "", "", `{"op":"comment.delete","at":"comment:9"}`, "not_found", "ops[0].at", "9", ""},
		{"select matches nothing", "", "", `{"op":"text.replace","at":"` + first + `","select":"zzz","with":"x"}`, "not_found", "ops[0].select", "select matched nothing", ""},
		{"unknown html element", "", "", `{"op":"paragraph.insert","at":"` + first + `","position":"after","html":"<p><blink>x</blink></p>"}`, "invalid_operation", "ops[0].html", "<blink>", ""},
		{"paragraph.delete of a table-cell paragraph", "", "", `{"op":"paragraph.delete","at":["` + tableCellParagraph(t, src) + `"]}`, "operation_failed", "ops[0].at[0]", "not a top-level paragraph", ""},
	} {
		in := src
		if c.part != "" {
			in = withPart(t, base(c.part), t.TempDir(), c.part, c.body)
		}
		r, err := runText(in, opsText(t, in, "direct", "["+c.op+"]"), Options{View: viewOpt})
		if err != nil {
			t.Errorf("%s: %v", c.name, err)
			continue
		}
		if c.code == "" {
			if r.Outcome == Rejected {
				t.Errorf("%s: refused %+v", c.name, r.Diagnostic)
			}
			continue
		}
		d := r.Diagnostic
		if r.Outcome != Rejected || d == nil {
			t.Errorf("%s: %s, want %s at %s", c.name, r.Outcome, c.code, c.path)
			continue
		}
		bad := engineForm(d.Message + " " + d.Detail)
		if d.Code != c.code || d.Path != c.path || !strings.Contains(d.Message, c.msg) || bad != "" {
			t.Errorf("%s:\n got %s at %s %q / %q\nwant %s at %s with %q (engine form %q)", c.name, d.Code, d.Path, d.Message, d.Detail, c.code, c.path, c.msg, bad)
		}
		if c.detail == "" && d.Detail != "" || !strings.Contains(d.Detail, c.detail) {
			t.Errorf("%s: detail %q, want %q", c.name, d.Detail, c.detail)
		}
		if c.code == "unreadable_target" && strings.Contains(d.Message, ".xml") {
			t.Errorf("%s: message %q names a part; the detail does", c.name, d.Message)
		}
	}
}

// tableCellParagraph returns the id of the table cell's paragraph of the
// document at path.
func tableCellParagraph(t *testing.T, path string) string {
	t.Helper()
	m := regexp.MustCompile(`<w:tc>.*?w14:paraId="([0-9A-F]{8})"`).FindStringSubmatch(partOf(t, path, "word/document.xml"))
	if m == nil {
		t.Fatal("no cell paragraph")
	}
	return m[1]
}

// TestHazardDetailWithoutKind: a hazard's detail says what is wrong
// without repeating its kind as a prefix (rulings B14): the document's
// pre-existing out-of-order w:rPr is a schema hazard of the part an edit
// changes.
func TestHazardDetailWithoutKind(t *testing.T) {
	src, _, last := termsDoc(t)
	r, err := runText(src, opsText(t, src, "direct", `[{"op":"text.replace","at":"`+last+`","select":"Second","with":"Third"}]`), Options{View: viewOpt})
	if err != nil || r.Outcome == Rejected {
		t.Fatalf("text.replace: %v %+v", err, r.Diagnostic)
	}
	found := false
	for _, h := range r.Hazards {
		found = found || h.Kind == "schema" && strings.Contains(h.Detail, "w:rPr is out of order in w:r")
		if strings.HasPrefix(h.Detail, h.Kind+":") || engineForm(h.Detail) != "" {
			t.Errorf("hazard %+v: detail repeats its kind or holds an engine form", h)
		}
	}
	if !found {
		t.Errorf("hazards %+v: want the schema finding w:rPr is out of order in w:r", r.Hazards)
	}
}

// TestInvalidOutputDetail: a plan the gate refuses is invalid_output
// whose message says nothing was written and whose detail lists what
// would have been introduced, each with the part as parts lists it and
// its kind in parentheses after it, never as a prefix (rulings B14).
func TestInvalidOutputDetail(t *testing.T) {
	src, _, last := termsDoc(t)
	opt := Options{View: viewOpt, gate: func(_, _ []byte, _ integrity.Workspace, _ *integrity.OpLog, _ integrity.GateOptions) (*integrity.Findings, error) {
		return nil, &integrity.GateFailure{Introduced: []integrity.Finding{{Part: "/word/document.xml", Message: "schema: w:p has unexpected attribute w:x"}}}
	}}
	p, perr := ops.ParsePlan(opsText(t, src, "direct", `[{"op":"text.replace","at":"`+last+`","select":"Second","with":"Third"}]`))
	if perr != nil {
		t.Fatal(perr)
	}
	r, err := Run(src, p, opt)
	if err != nil {
		t.Fatal(err)
	}
	d := r.Diagnostic
	if r.Outcome != Rejected || d.Code != "invalid_output" || d.Path != "ops[0]" {
		t.Fatalf("%s %+v, want invalid_output at ops[0]", r.Outcome, d)
	}
	if d.Message != integrity.GateMessage || d.Detail != "word/document.xml: w:p has unexpected attribute w:x (schema)" {
		t.Errorf("message %q detail %q", d.Message, d.Detail)
	}
}
