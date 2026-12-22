package apply

import (
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// Sequences of tracked operations on content earlier tracked operations
// changed. The rule is R9's: accepting every change leaves what the same
// operations leave in direct mode; and rejecting every change gives the
// input's text and properties back.

// seqPara is a body paragraph with id, property XML and content XML.
func seqPara(id, props, content string) string {
	if props != "" {
		props = "<w:pPr>" + props + "</w:pPr>"
	}
	return `<w:p w14:paraId="` + id + `">` + props + content + `</w:p>`
}

// seqRun is a plain run holding text.
func seqRun(text string) string { return `<w:r><w:t>` + text + `</w:t></w:r>` }

// seqEq is an inline equation holding text.
func seqEq(text string) string {
	return `<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>` + text + `</m:t></m:r></m:oMath>`
}

// seqRow is a table row of one cell whose paragraph id holds text.
func seqRow(id, text string) string {
	return `<w:tr><w:tc><w:tcPr><w:tcW w:w="100" w:type="dxa"/></w:tcPr>` + seqPara(id, "", seqRun(text)) + `</w:tc></w:tr>`
}

// seqTable is a table of rows.
func seqTable(rows ...string) string {
	return `<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="100"/></w:tblGrid>` + strings.Join(rows, "") + `</w:tbl>`
}

// applySteps commits each step (the operations of one plan) in turn on
// a fresh document holding body, and returns its path.
func applySteps(t *testing.T, body, mode string, steps ...string) string {
	t.Helper()
	path := writeDocx(t, body)
	for _, ops := range steps {
		if err := runPlan(path, path, mode, "["+ops+"]"); err != nil {
			t.Fatalf("%s [%s]: %v", mode, ops, err)
		}
	}
	return path
}

// TestTrackSequences runs each sequence as one plan and as one plan per
// operation, in both modes.
func TestTrackSequences(t *testing.T) {
	const (
		center   = `<w:jc w:val="center"/>`
		right    = `<w:jc w:val="right"/>`
		replaceA = `{"op":"paragraph.replace","at":"0000000A","html":"<p>second</p>"}`
	)
	abc := seqPara("0000000A", "", seqRun("a")) + seqPara("0000000B", "", seqRun("b")) + seqPara("0000000C", "", seqRun("c"))
	abcProps := seqPara("0000000A", "", seqRun("a")) + seqPara("0000000B", center, seqRun("b")) + seqPara("0000000C", right, seqRun("c"))
	twoEq := seqPara("0000000A", "", seqRun("a")) + seqPara("0000000B", "", seqEq("x")+seqEq("y")) + seqPara("0000000C", "", seqRun("c"))
	table := seqTable(seqRow("0000000A", "a"), seqRow("0000000B", "b")) + seqPara("0000000C", "", seqRun("c"))
	del := func(ids string) string { return `{"op":"paragraph.delete","at":["` + ids + `"]}` }
	for _, c := range []struct {
		name, body string
		ops        []string
	}{
		{"replace an empty paragraph twice", seqPara("0000000A", "", "") + seqPara("0000000B", "", seqRun("b")),
			[]string{`{"op":"paragraph.replace","at":"0000000A","html":"<p>first</p>"}`, replaceA}},
		{"insert text, then replace the paragraph", abc,
			[]string{`{"op":"text.insert","at":"0000000A","position":"after","with":"INS"}`, replaceA}},
		{"insert text, then replace keeping part of it", abc,
			[]string{`{"op":"text.insert","at":"0000000A","position":"after","with":" one two three"}`,
				`{"op":"paragraph.replace","at":"0000000A","html":"<p>a one 2 three</p>"}`}},
		{"format, then a replacement that reverts the format", abc,
			[]string{`{"op":"paragraph.format","at":"0000000A","alignment":"center"}`, replaceA}},
		{"indent, then a replacement that reverts it", abc,
			[]string{`{"op":"paragraph.format","at":"0000000A","indent_left":36}`, replaceA}},
		{"delete a row, then its table", table,
			[]string{`{"op":"row.delete","at":"table:1/row:2","count":1}`, `{"op":"table.delete","at":"table:1"}`}},
		{"delete both equations, first first", twoEq,
			[]string{`{"op":"equation.delete","at":"0000000B/equation:1"}`, `{"op":"equation.delete","at":"0000000B/equation:1"}`}},
		{"delete both equations, last first", twoEq,
			[]string{`{"op":"equation.delete","at":"0000000B/equation:2"}`, `{"op":"equation.delete","at":"0000000B/equation:1"}`}},
		{"delete the last paragraph, then the one before", abc, []string{del("0000000C"), del("0000000B")}},
		{"delete the paragraph before the last, then the last", abc, []string{del("0000000B"), del("0000000C")}},
		{"the same with other properties", abcProps, []string{del("0000000C"), del("0000000B")}},
		{"the same with other properties, forwards", abcProps, []string{del("0000000B"), del("0000000C")}},
		{"delete the last paragraph, then format the one before", abc,
			[]string{del("0000000C"), `{"op":"paragraph.format","at":"0000000B","alignment":"center"}`}},
		{"delete an empty last paragraph, then replace the one before with a format", seqPara("0000000A", "", seqRun("a")) + seqPara("0000000B", "", seqRun("b")) + seqPara("0000000C", right, ""),
			[]string{del("0000000C"), `{"op":"paragraph.replace","at":"0000000B","html":"<p style=\"text-align:center\">new</p>"}`}},
		{"delete the last paragraph, then insert after the one before", abc,
			[]string{del("0000000C"), `{"op":"paragraph.insert","at":"0000000B","position":"after","html":["<p>x</p>","<p>y</p>"]}`}},
	} {
		t.Run(c.name, func(t *testing.T) {
			input := writeDocx(t, c.body)
			want := strings.TrimSpace(unaddressed(readMarkup(t, applySteps(t, c.body, laws.Direct, c.ops...))))
			for how, steps := range map[string][]string{"one plan": {strings.Join(c.ops, ",")}, "a plan each": c.ops} {
				track := applySteps(t, c.body, laws.Track, steps...)
				for _, accept := range []bool{true, false} {
					settled := track + ".settled.docx"
					if err := settleFile(track, settled, accept); err != nil {
						t.Fatal(err)
					}
					want := want
					if !accept {
						want = unaddressed(readMarkup(t, input))
					}
					if got := unaddressed(readMarkup(t, settled)); strings.TrimSpace(got) != strings.TrimSpace(want) {
						t.Errorf("%s, accept %v:\n got %s\nwant %s\ntracked %s", how, accept, got, want, mainXML(t, track))
					}
				}
			}
		})
	}
}

// seqAddress matches the address attributes of read's markup.
var seqAddress = regexp.MustCompile(` (?:id|data-ref)="[^"]*"`)

// unaddressed is markup without its addresses, which differ between
// runs that keep different paragraphs.
func unaddressed(markup string) string { return seqAddress.ReplaceAllString(markup, "") }

// TestTrackDeleteAgain: a tracked deletion of a row, or a table, whose
// rows are already deleted changes nothing more, as paragraph.delete of
// a deleted paragraph.
func TestTrackDeleteAgain(t *testing.T) {
	body := seqTable(seqRow("0000000A", "a"), seqRow("0000000B", "b")) + seqPara("0000000C", "", seqRun("c"))
	for _, op := range []string{`{"op":"row.delete","at":"table:1/row:2","count":1}`, `{"op":"table.delete","at":"table:1"}`} {
		once, twice := mainXML(t, applySteps(t, body, laws.Track, op)), mainXML(t, applySteps(t, body, laws.Track, op, op))
		if once != twice {
			t.Errorf("%s again changed the document:\n got %s\nwant %s", op, twice, once)
		}
	}
}

// TestTrackDeleteKeepsLiveEmpty: deleting a paragraph again never takes
// the paragraph before it into an empty paragraph nobody deleted.
func TestTrackDeleteKeepsLiveEmpty(t *testing.T) {
	body := seqPara("0000000A", "", seqRun("a")) + seqPara("0000000B", "", seqRun("b")) + seqPara("0000000C", "", "")
	const op = `{"op":"paragraph.delete","at":["0000000B"]}`
	once, twice := mainXML(t, applySteps(t, body, laws.Track, op)), mainXML(t, applySteps(t, body, laws.Track, op, op))
	if once != twice {
		t.Errorf("deleting again changed the document:\n got %s\nwant %s", twice, once)
	}
}
