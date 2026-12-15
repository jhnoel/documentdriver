package apply

import (
	"bytes"
	"os"
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// Rows of rulings B2, B3, B5 and B7 (stored values, R4): a font size
// that is not a whole number of half points, widths in no form read can
// show, an auto width with no w:w, and character-unit indents.

// rulingsBody is the fixture of the rows: in a Strict document
// (strict) the character units and margins take Strict's names.
//
//   - 0000000A: a run of w:sz "11.3pt" (B2);
//   - 0000000B: a run of w:sz "abc", in no form (B2);
//   - 0000000C: a plain paragraph (B2's new size, B7's new indent);
//   - 0000000D: w:leftChars 200 beside w:left 420 (B7);
//   - 0000000E: w:left 455 with w:hangingChars 150 beside w:hanging (B7);
//   - 00000010: style Chars, whose w:leftChars 200 it inherits (B7; the
//     Strict styles have no such style);
//   - table 1: w:tblW "1e3" dxa, fixed layout, a cell paragraph 00000011
//     (B3);
//   - table 2: w:tblW auto with no w:w (B5).
func rulingsBody(strict bool) string {
	l, lc := "left", "leftChars"
	if strict {
		l, lc = "start", "startChars"
	}
	return `<w:p w14:paraId="0000000A"><w:r><w:rPr><w:sz w:val="11.3pt"/></w:rPr><w:t>ax</w:t></w:r></w:p>` +
		`<w:p w14:paraId="0000000B"><w:r><w:rPr><w:sz w:val="abc"/></w:rPr><w:t>b</w:t></w:r></w:p>` +
		`<w:p w14:paraId="0000000C"><w:r><w:t>c</w:t></w:r></w:p>` +
		`<w:p w14:paraId="0000000D"><w:pPr><w:ind w:` + lc + `="200" w:` + l + `="420"/></w:pPr><w:r><w:t>d</w:t></w:r></w:p>` +
		`<w:p w14:paraId="0000000E"><w:pPr><w:ind w:` + l + `="455" w:hangingChars="150" w:hanging="455"/></w:pPr><w:r><w:t>e</w:t></w:r></w:p>` +
		`<w:p w14:paraId="00000010"><w:pPr><w:pStyle w:val="Chars"/></w:pPr><w:r><w:t>g</w:t></w:r></w:p>` +
		`<w:tbl><w:tblPr><w:tblW w:w="1e3" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid><w:gridCol w:w="1440"/></w:tblGrid>` +
		`<w:tr><w:tc><w:tcPr><w:tcW w:w="1440" w:type="dxa"/></w:tcPr><w:p w14:paraId="00000011"><w:r><w:t>t</w:t></w:r></w:p></w:tc></w:tr></w:tbl>` +
		`<w:p w14:paraId="0000000F"/>` +
		`<w:tbl><w:tblPr><w:tblW w:type="auto"/></w:tblPr><w:tblGrid><w:gridCol w:w="1440"/></w:tblGrid>` +
		`<w:tr><w:tc><w:p w14:paraId="00000021"><w:r><w:t>u</w:t></w:r></w:p></w:tc></w:tr></w:tbl>`
}

// rulingsDocx writes rulingsBody as a Transitional or a Strict document.
func rulingsDocx(t *testing.T, strict bool) string {
	t.Helper()
	if strict {
		return strictDocx(t, rulingsBody(true))
	}
	return runPropsDocx(t, rulingsBody(false), indentStyles)
}

// classes are the two conformance classes, by name.
var classes = map[string]bool{"transitional": false, "strict": true}

// TestRulingsRead: read shows a stored font size of "11.3pt" as
// font-size:11.3pt with no note (B2), leaves w:sz "abc" and w:tblW
// "1e3" out with a note (B2, B3), shows an auto width with no w:w as
// width:auto (B5), and character-unit indents in data-indent-chars in
// hundredths of a character, as stored, with no length for them (B7).
func TestRulingsRead(t *testing.T) {
	for class, strict := range classes {
		res := readDocument(t, rulingsDocx(t, strict))
		markup, _ := res["markup"].(string)
		tags := startTags(markup)
		_, els := paragraphElements(markup)
		if !strings.Contains(els["0000000A"], "font-size:11.3pt") {
			t.Errorf("%s: read shows %s, want font-size:11.3pt in it", class, els["0000000A"])
		}
		if strings.Contains(els["0000000B"], "font-size") {
			t.Errorf("%s: read shows %s, want no font-size in it", class, els["0000000B"])
		}
		if !strings.Contains(tags["table:2"], "width:auto;") {
			t.Errorf("%s: read shows %s, want width:auto in it", class, tags["table:2"])
		}
		if strings.Contains(tags["table:1"], "width:") {
			t.Errorf("%s: read shows %s, want no width in it", class, tags["table:1"])
		}
		for id, want := range map[string]string{"0000000D": `data-indent-chars="left:2"`, "0000000E": `data-indent-chars="first-line:-1.5"`} {
			tag := startTag(els[id])
			if !strings.Contains(tag, want) {
				t.Errorf("%s: read shows %s, want %s in it", class, tag, want)
			}
		}
		if tag := startTag(els["0000000D"]); strings.Contains(tag, "margin-left") {
			t.Errorf("%s: read shows %s, want no margin-left", class, tag)
		}
		if tag := startTag(els["0000000E"]); strings.Contains(tag, "text-indent") || !strings.Contains(tag, "margin-left:22.75pt") {
			t.Errorf("%s: read shows %s, want margin-left:22.75pt and no text-indent", class, tag)
		}
		if tag := startTag(els["00000010"]); !strict && !strings.Contains(tag, `data-indent-chars="left:2"`) {
			t.Errorf("%s: read shows %s, want the inherited data-indent-chars=\"left:2\" in it", class, tag)
		}
		if tag := startTag(els["0000000C"]); strings.Contains(tag, "data-indent-chars") {
			t.Errorf("%s: read shows %s, want no data-indent-chars", class, tag)
		}
		var reasons []string
		notes, _ := res["notes"].([]any)
		for _, n := range notes {
			reasons = append(reasons, n.(map[string]any)["reason"].(string))
		}
		got := strings.Join(reasons, "\n")
		for _, want := range []string{`w:sz w:val="abc"`, `w:tblW w:w="1e3"`} {
			if !strings.Contains(got, want) {
				t.Errorf("%s: notes %q, want one on %s", class, reasons, want)
			}
		}
		if strings.Contains(got, "11.3pt") {
			t.Errorf("%s: notes %q, want none on 11.3pt", class, reasons)
		}
	}
}

// identityRows are the operations that set what read shows of
// rulingsBody (els is read's markup of each paragraph by id): each
// writes nothing.
func identityRows(els map[string]string) map[string]ops.Spec {
	out := map[string]ops.Spec{
		"table layout of a 1e3 width": &ops.FormatTable{At: "table:1", Format: ops.TableFormat{Layout: new("fixed")}},
		"auto width with no w":        &ops.FormatTable{At: "table:2", Format: ops.TableFormat{Width: &ops.TableWidth{Unit: "auto"}}},
	}
	for _, id := range []string{"0000000A", "0000000B", "0000000D", "0000000E", "00000010", "00000011", "00000021"} {
		out["replace "+id] = &ops.ReplaceParagraph{At: ops.ParagraphAddress(id), HTML: els[id]}
	}
	return out
}

// TestRulingsIdentity: in both classes and both modes, read's markup of
// each paragraph sent back by paragraph.replace, and a table.format of
// what read shows, write nothing (parts [], the file's bytes
// unchanged): an 11.3pt size and a "abc" one are kept (B2), as are a
// table width of "1e3" (B3) and character-unit indents (B7).
func TestRulingsIdentity(t *testing.T) {
	for class, strict := range classes {
		src := rulingsDocx(t, strict)
		_, els := paragraphElements(readMarkup(t, src))
		before, err := os.ReadFile(src) //nolint:gosec // G304: the test's own copy
		if err != nil {
			t.Fatal(err)
		}
		for name, spec := range identityRows(els) {
			for _, mode := range []string{laws.Direct, laws.Track} {
				path := laws.Private(t, src)
				r := commit(t, path, planOf(t, path, mode, spec))
				if r.Outcome != Committed {
					t.Fatalf("%s %s %s: %s %+v", class, name, mode, r.Outcome, r.Diagnostic)
				}
				after, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
				if err != nil {
					t.Fatal(err)
				}
				if !bytes.Equal(before, after) || len(r.Parts) != 0 {
					t.Errorf("%s %s %s: identity wrote %v:\n%s", class, name, mode, r.Parts, mainXML(t, path))
				}
			}
		}
	}
}

// rulingsWrite is an operation on rulingsBody, what the paragraph it
// writes must then hold by class (has) and not hold (hasNot), and what
// read must then show in its start tag (shown), "" for its whole
// element.
type rulingsWrite struct {
	name                 string
	id                   string
	spec                 ops.Spec
	transitional, strict []string
	hasNot               []string
	shown                string
}

// rulingsWrites are the rulingsWrite cases.
func rulingsWrites(els map[string]string) []rulingsWrite {
	return []rulingsWrite{
		{"new text in an 11.3pt run keeps its size", "0000000A",
			&ops.ReplaceParagraph{At: "0000000A", HTML: strings.Replace(els["0000000A"], "ax", "axyz", 1)},
			[]string{`<w:sz w:val="11.3pt"/>`}, []string{`<w:sz w:val="11.3pt"/>`}, nil, "font-size:11.3pt"},
		{"a margin in place of a character indent", "0000000D",
			&ops.ReplaceParagraph{At: "0000000D", HTML: `<p id="0000000D" style="margin-left:36pt;">d</p>`},
			[]string{`w:left="720"`}, []string{`w:start="720"`}, []string{"leftChars", "startChars"}, "margin-left:36pt"},
		{"a new character indent", "0000000C",
			&ops.ReplaceParagraph{At: "0000000C", HTML: `<p id="0000000C" data-indent-chars="left:1.5">c</p>`},
			[]string{`w:leftChars="150"`}, []string{`w:startChars="150"`}, nil, `data-indent-chars="left:1.5"`},
		{"a changed character indent", "0000000E",
			&ops.ReplaceParagraph{At: "0000000E", HTML: `<p id="0000000E" style="margin-left:22.75pt;" data-indent-chars="first-line:2.25">e</p>`},
			[]string{`w:firstLineChars="225"`}, []string{`w:firstLineChars="225"`}, []string{"hangingChars"}, `data-indent-chars="first-line:2.25"`},
	}
}

// TestRulingsWrite: each rulingsWrites operation, in both classes and
// both modes (tracked, then accepted), writes what its case names, and
// read shows it.
func TestRulingsWrite(t *testing.T) {
	for class, strict := range classes {
		src := rulingsDocx(t, strict)
		_, els := paragraphElements(readMarkup(t, src))
		for _, c := range rulingsWrites(els) {
			want := c.transitional
			if strict {
				want = c.strict
			}
			for _, mode := range []string{laws.Direct, laws.Track} {
				what := class + " " + c.name + " " + mode
				path := laws.Private(t, src)
				r := commit(t, path, planOf(t, path, mode, c.spec))
				if r.Outcome != Committed {
					t.Fatalf("%s: %s %+v", what, r.Outcome, r.Diagnostic)
				}
				if mode == laws.Track {
					commit(t, path, planOf(t, path, laws.Direct, settle("all", "accept")))
				}
				p := bodyParagraph(mainXML(t, path), c.id)
				for _, w := range want {
					if !strings.Contains(p, w) {
						t.Errorf("%s: no %s in\n%s", what, w, p)
					}
				}
				for _, w := range c.hasNot {
					if strings.Contains(p, w) {
						t.Errorf("%s: %s in\n%s", what, w, p)
					}
				}
				_, after := paragraphElements(readMarkup(t, path))
				if !strings.Contains(after[c.id], c.shown) {
					t.Errorf("%s: read shows %s, want %s in it", what, after[c.id], c.shown)
				}
			}
		}
	}
}

// TestRulingsInsertIndentChars: paragraph.insert of a paragraph with
// data-indent-chars writes the character units in the class's names,
// and read shows them back.
func TestRulingsInsertIndentChars(t *testing.T) {
	for class, strict := range classes {
		src := rulingsDocx(t, strict)
		for _, mode := range []string{laws.Direct, laws.Track} {
			what := class + " " + mode
			path := laws.Private(t, src)
			spec := &ops.InsertParagraph{At: "0000000C", Position: "after", Alias: new("n"),
				HTML: ops.ParagraphContent{Items: []string{`<p data-indent-chars="right:3;first-line:-0.5">new</p>`}}}
			r := commit(t, path, planOf(t, path, mode, spec))
			if r.Outcome != Committed {
				t.Fatalf("%s: %s %+v", what, r.Outcome, r.Diagnostic)
			}
			want := []string{`w:rightChars="300"`, `w:hangingChars="50"`}
			if strict {
				want[0] = `w:endChars="300"`
			}
			x := mainXML(t, path)
			for _, w := range want {
				if !strings.Contains(x, w) {
					t.Errorf("%s: no %s in\n%s", what, w, x)
				}
			}
			if mode == laws.Track {
				commit(t, path, planOf(t, path, laws.Direct, settle("all", "accept")))
			}
			if m := readMarkup(t, path); !strings.Contains(m, `data-indent-chars="right:3;first-line:-0.5"`) {
				t.Errorf("%s: read shows no data-indent-chars of the new paragraph:\n%s", what, m)
			}
		}
	}
}

// refusedRows are paragraph.replace htmls the rulings refuse, with the
// refusal's code and path.
var refusedRows = []struct{ name, at, html, refused string }{
	{"a new 11.3pt size", "0000000C", `<p id="0000000C"><span style="font-size:11.3pt;">c</span></p>`, "invalid_operation ops[0].html"},
	{"an 11.3pt size where another is stored", "0000000A", `<p id="0000000A"><span style="font-size:11.4pt;">ax</span></p>`, "invalid_operation ops[0].html"},
	{"an indent both ways", "0000000D", `<p id="0000000D" style="margin-left:36pt;" data-indent-chars="left:2">d</p>`, "invalid_operation ops[0].html@data-indent-chars"},
	{"a key outside the three", "0000000C", `<p id="0000000C" data-indent-chars="top:1">c</p>`, "invalid_operation ops[0].html@data-indent-chars"},
	{"a number not in hundredths", "0000000C", `<p id="0000000C" data-indent-chars="left:1.234">c</p>`, "invalid_operation ops[0].html@data-indent-chars"},
	{"a number that is not one", "0000000C", `<p id="0000000C" data-indent-chars="left:1e2">c</p>`, "invalid_operation ops[0].html@data-indent-chars"},
	{"a key twice", "0000000C", `<p id="0000000C" data-indent-chars="left:1;left:2">c</p>`, "invalid_operation ops[0].html@data-indent-chars"},
	{"on a span", "0000000C", `<p id="0000000C"><span data-indent-chars="left:1">c</span></p>`, "invalid_operation ops[0].html@data-indent-chars"},
}

// TestRulingsRefused: each refusedRows html is refused with its code at
// its path, in both classes and both modes, and the file is unchanged.
func TestRulingsRefused(t *testing.T) {
	for class, strict := range classes {
		src := rulingsDocx(t, strict)
		for _, c := range refusedRows {
			for _, mode := range []string{laws.Direct, laws.Track} {
				path := laws.Private(t, src)
				got := commitOrRefusal(t, path, planOf(t, path, mode, &ops.ReplaceParagraph{At: ops.ParagraphAddress(c.at), HTML: c.html}))
				if !strings.HasPrefix(got, c.refused+" ") {
					t.Errorf("%s %s %s: got %q, want %s", class, c.name, mode, got, c.refused)
				}
			}
		}
	}
}

// indentCharsAttr matches a data-indent-chars attribute and its value.
var indentCharsAttr = regexp.MustCompile(` data-indent-chars="([^"]*)"`)

// charsKeyOf names the data-indent-chars key of each indent property.
var charsKeyOf = map[string]string{"margin-left": "left", "margin-right": "right", "text-indent": "first-line"}

// withoutCharsKey is paragraph element el with the data-indent-chars key
// stating CSS property prop's indent taken out of its start tag (the
// attribute with it, when it was the only key).
func withoutCharsKey(el, prop string) string {
	tag := startTag(el)
	m := indentCharsAttr.FindStringSubmatch(tag)
	if m == nil {
		return el
	}
	var keep []string
	for kv := range strings.SplitSeq(m[1], ";") {
		if k, _, _ := strings.Cut(kv, ":"); k != charsKeyOf[prop] {
			keep = append(keep, kv)
		}
	}
	attr := ""
	if len(keep) > 0 {
		attr = ` data-indent-chars="` + strings.Join(keep, ";") + `"`
	}
	return strings.Replace(el, tag, strings.Replace(tag, m[0], attr, 1), 1)
}
