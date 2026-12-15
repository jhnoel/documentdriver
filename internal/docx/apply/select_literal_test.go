package apply

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// selectLiteralBody is a paragraph whose text holds the characters an
// HTML reader would take for markup: "A1 < 2 & B1 > 3", then "x" in
// bold.
const selectLiteralBody = `<w:p w14:paraId="0000000A"><w:r><w:t xml:space="preserve">A1 &lt; 2 &amp; B1 &gt; 3 </w:t></w:r>` +
	`<w:r><w:rPr><w:b/></w:rPr><w:t>x</w:t></w:r></w:p>`

// TestSelectIsLiteral is ruling B48 (contract §6, Text selection: every
// character of select is literal, < and & included): each operation
// that takes a select matches "<" and "&" as text, never refuses them as
// markup, and a select spelling markup is looked up as text (not_found
// when the paragraph does not hold it). with keeps "<" as plain text.
func TestSelectIsLiteral(t *testing.T) {
	for _, c := range []struct {
		name, op, mode string
		// text is the paragraph's final text read shows after the
		// write; want are fragments of document.xml.
		text    string
		want    []string
		refused string
	}{
		{"replace direct", `{"op":"text.replace","at":"0000000A","select":"A1 < 2","with":"A1 < 3"}`, "direct",
			"A1 < 3 & B1 > 3 x", []string{`<w:t xml:space="preserve">A1 &lt; </w:t></w:r><w:r><w:t>3</w:t>`}, ""},
		{"replace track", `{"op":"text.replace","at":"0000000A","select":"A1 < 2","with":"A1 < 3"}`, "track",
			"A1 < 3 & B1 > 3 x", []string{`<w:delText xml:space="preserve">2</w:delText>`, `<w:ins w:id="2" w:author="Ann" w:date="2026-01-01T00:00:00Z"><w:r><w:t>3</w:t>`}, ""},
		{"replace an ampersand", `{"op":"text.replace","at":"0000000A","select":"& B1 >","with":"and B1 >"}`, "direct",
			"A1 < 2 and B1 > 3 x", []string{`<w:t>and</w:t>`}, ""},
		{"replace all", `{"op":"text.replace","at":"0000000A","select":"<","with":"<=","all":true}`, "direct",
			"A1 <= 2 & B1 > 3 x", []string{`<w:t xml:space="preserve">&lt;</w:t></w:r><w:r><w:t>=</w:t>`}, ""},
		{"markup in select is text", `{"op":"text.replace","at":"0000000A","select":"<b>x</b>","with":"y"}`, "direct",
			"", nil, "not_found ops[0].select"},
		{"comment", `{"op":"comment.add","at":"0000000A","select":"< 2 &","text":"check"}`, "direct",
			"A1 < 2 & B1 > 3 x", []string{`<w:commentRangeStart w:id="0"/><w:r><w:t xml:space="preserve">&lt; 2 &amp;</w:t></w:r>`}, ""},
		{"revise", `{"op":"text.revise","at":"0000000A","edits":[{"select":"< 2 &","with":"<= 2 &"}]}`, "direct",
			"A1 <= 2 & B1 > 3 x", []string{`<w:t xml:space="preserve">&lt;</w:t></w:r><w:r><w:t>=</w:t>`}, ""},
		{"format", `{"op":"text.format","at":"0000000A","select":"< 2","italic":true}`, "direct",
			"A1 < 2 & B1 > 3 x", []string{`<w:rPr><w:i w:val="1"/></w:rPr><w:t xml:space="preserve">&lt; 2</w:t>`}, ""},
		{"insert", `{"op":"text.insert","at":"0000000A","select":"< 2 &","position":"after","with":"!"}`, "direct",
			"A1 < 2 &! B1 > 3 x", []string{`&lt; 2 &amp;</w:t></w:r><w:r><w:t>!</w:t>`}, ""},
		{"bookmark", `{"op":"bookmark.add","at":"0000000A","name":"lt","select":"< 2"}`, "direct",
			"A1 < 2 & B1 > 3 x", []string{`<w:bookmarkStart w:id="0" w:name="lt"/><w:r><w:t xml:space="preserve">&lt; 2</w:t></w:r><w:bookmarkEnd w:id="0"/>`}, ""},
		{"with keeps < as text", `{"op":"text.replace","at":"0000000A","select":"x","with":"<b>y</b>"}`, "direct",
			"A1 < 2 & B1 > 3 <b>y</b>", []string{`<w:t>&lt;b&gt;y&lt;/b&gt;</w:t>`}, ""},
	} {
		t.Run(c.name, func(t *testing.T) {
			path := writeDocx(t, selectLiteralBody)
			text := opsText(t, path, c.mode, "["+c.op+"]")
			if c.refused != "" {
				r, err := runText(path, text, Options{})
				if err != nil {
					t.Fatal(err)
				}
				if r.Outcome != Rejected || r.Diagnostic.Code+" "+r.Diagnostic.Path != c.refused {
					t.Fatalf("%s %+v, want %s", r.Outcome, r.Diagnostic, c.refused)
				}
				if strings.Contains(r.Diagnostic.Message, "markup") {
					t.Errorf("refused as markup: %s", r.Diagnostic.Message)
				}
				return
			}
			if r := commit(t, path, text); r.Outcome != Committed {
				t.Fatalf("%s %+v", r.Outcome, r.Diagnostic)
			}
			if ms := findIn(t, path, "", "final"); len(ms) != 1 || ms[0].text != c.text {
				t.Errorf("read shows %+v, want the text %q", ms, c.text)
			}
			got := mainXML(t, path)
			for _, w := range c.want {
				if !strings.Contains(got, w) {
					t.Errorf("no %s in\n%s", w, got)
				}
			}
		})
	}
}

// TestSelectLiteralIdentity checks that a select holding "<" or "&"
// replaced with itself is accepted and writes nothing, in both modes.
func TestSelectLiteralIdentity(t *testing.T) {
	for _, sel := range []string{"A1 < 2", "& B1 > 3", "A1 < 2 & B1 > 3 x"} {
		for _, mode := range []string{"direct", "track"} {
			path := writeDocx(t, selectLiteralBody)
			op := `[{"op":"text.replace","at":"0000000A","select":` + quoteJSON(sel) + `,"with":` + quoteJSON(sel) + `}]`
			r, err := runText(path, opsText(t, path, mode, op), Options{})
			if err != nil {
				t.Fatal(err)
			}
			if r.Outcome != Previewed || len(r.Parts) != 0 {
				t.Errorf("%q %s: %s %+v, parts %v; want accepted, nothing written", sel, mode, r.Outcome, r.Diagnostic, r.Parts)
			}
		}
	}
}

// TestSelectLiteralCorpus runs B48's corpus rows: the find hits holding
// "<" that docxdriver's markup refusal made uneditable. tdf123386's
// "A1 < 2" is replaced and read shows it escaped; tdf67207's merge-field
// result "<c1>" is matched as the text read shows.
func TestSelectLiteralCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS not set")
	}
	for _, c := range []struct {
		file, at, sel, with, want string
	}{
		{"ooxmlexport/tdf123386.docx", "1A9FC60C", "A1 < 2", "A1 < 3", "A1 &lt; 3"},
		{"ooxmlexport/tdf67207.docx", "2026A66A", "<c1>", "<c9>", "&lt;c9&gt;"},
	} {
		t.Run(c.file, func(t *testing.T) {
			src, err := os.ReadFile(filepath.Join(dir, c.file)) //nolint:gosec // G304: the corpus the caller named
			if err != nil {
				t.Fatal(err) // with the corpus present, a missing file fails
			}
			path := filepath.Join(t.TempDir(), "in.docx")
			if err := os.WriteFile(path, src, 0o600); err != nil {
				t.Fatal(err)
			}
			id := `[{"op":"text.replace","at":"` + c.at + `","select":` + quoteJSON(c.sel) + `,"with":` + quoteJSON(c.sel) + `}]`
			r, err := runText(path, opsText(t, path, "direct", id), Options{})
			if err != nil {
				t.Fatal(err)
			}
			if r.Outcome != Previewed || len(r.Parts) != 0 {
				t.Fatalf("identity: %s %+v, parts %v", r.Outcome, r.Diagnostic, r.Parts)
			}
			op := `[{"op":"text.replace","at":"` + c.at + `","select":` + quoteJSON(c.sel) + `,"with":` + quoteJSON(c.with) + `}]`
			if r := commit(t, path, opsText(t, path, "direct", op)); r.Outcome != Committed {
				t.Fatalf("%s %+v", r.Outcome, r.Diagnostic)
			}
			if got := paragraphMarkup(t, path, []string{c.at})[c.at]; !strings.Contains(got, c.want) {
				t.Errorf("read shows %s, want it to hold %s", got, c.want)
			}
		})
	}
}
