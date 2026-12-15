package apply

import (
	"bytes"
	"fmt"
	"maps"
	"os"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// measuresBody is a body whose lengths are held in every form the
// pinned wml.xsd's measure unions allow (twips or half points,
// universal measures in in, cm, mm, pt, pc and pi, a pct width's
// fiftieths and percentage): a table (width, cell spacing, default
// cell margins, grid columns, row heights, cell widths and margins) and
// paragraphs (spacing, indents, font sizes, one of them "11.3pt",
// between half points, which read shows as stored: ruling B2). Two
// widths are in no form read can show. In a Strict document (strict) the
// margins are w:start and w:end, as Word's Strict files name them.
func measuresBody(strict bool) string {
	l, r := "left", "right"
	if strict {
		l, r = "start", "end"
	}
	cell := func(w, typ, id string, extra string) string {
		return `<w:tc><w:tcPr><w:tcW w:w="` + w + `" w:type="` + typ + `"/>` + extra + `</w:tcPr><w:p w14:paraId="` + id + `"><w:r><w:t>c</w:t></w:r></w:p></w:tc>`
	}
	return `<w:p w14:paraId="0000000A"><w:pPr><w:spacing w:before="18pt" w:after="0.25in" w:line="12.95pt" w:lineRule="auto"/><w:ind w:` + l + `="1cm"/></w:pPr>` +
		`<w:r><w:rPr><w:sz w:val="20pt"/></w:rPr><w:t>ax</w:t></w:r></w:p>` +
		`<w:p w14:paraId="0000000B"><w:pPr><w:spacing w:before="1pc" w:line="14pt" w:lineRule="exact"/><w:ind w:hanging="0.25in"/></w:pPr>` +
		`<w:r><w:rPr><w:sz w:val="10.5pt"/></w:rPr><w:t>b</w:t></w:r></w:p>` +
		`<w:p w14:paraId="0000000C"><w:pPr><w:spacing w:after="2.5cm"/><w:ind w:firstLine="5mm"/></w:pPr>` +
		`<w:r><w:rPr><w:sz w:val="0.25in"/></w:rPr><w:t>c</w:t></w:r></w:p>` +
		`<w:p w14:paraId="0000000D"><w:pPr><w:spacing w:before="6pi" w:after="240"/></w:pPr><w:r><w:rPr><w:sz w:val="11.3pt"/></w:rPr><w:t>d</w:t></w:r></w:p>` +
		`<w:tbl><w:tblPr><w:tblW w:w="5in" w:type="dxa"/><w:tblCellSpacing w:w="1mm" w:type="dxa"/>` +
		`<w:tblCellMar><w:top w:w="0.1in" w:type="dxa"/><w:` + l + ` w:w="5.40pt" w:type="dxa"/><w:bottom w:w="2mm" w:type="dxa"/><w:` + r + ` w:w="0.2cm" w:type="dxa"/></w:tblCellMar></w:tblPr>` +
		`<w:tblGrid><w:gridCol w:w="1in"/><w:gridCol w:w="2.54cm"/><w:gridCol w:w="25.4mm"/><w:gridCol w:w="72pt"/><w:gridCol w:w="6pc"/><w:gridCol w:w="1440"/></w:tblGrid>` +
		`<w:tr><w:trPr><w:trHeight w:val="0.5in"/></w:trPr>` +
		cell("0.5in", "dxa", "00000011", "") + cell("1cm", "dxa", "00000012", "") + cell("10mm", "dxa", "00000013", "") +
		cell("3pc", "dxa", "00000014", "") + cell("2pi", "dxa", "00000015", "") +
		cell("1440", "dxa", "00000016", `<w:tcMar><w:top w:w="4pt" w:type="dxa"/><w:`+l+` w:w="0.05in" w:type="dxa"/></w:tcMar>`) + `</w:tr>` +
		`<w:tr><w:trPr><w:trHeight w:val="1cm"/></w:trPr>` +
		cell("50%", "pct", "00000021", "") + cell("2500", "pct", "00000022", "") + cell("12.5%", "pct", "00000023", "") +
		cell("12pt", "pct", "00000024", "") + cell("abc", "dxa", "00000025", "") + cell("5.40pt", "dxa", "00000026", "") + `</w:tr></w:tbl>`
}

// measuresDocx writes measuresBody as a Transitional or a Strict
// document.
func measuresDocx(t *testing.T, strict bool) string {
	t.Helper()
	if strict {
		return strictDocx(t, measuresBody(true))
	}
	return runPropsDocx(t, measuresBody(false), indentStyles)
}

// measureShown is what read must show for measuresBody: in the start
// tag of the element whose id (a paragraph's, a table's, row's or
// cell's) is the key, each declaration; a key with no declarations
// lists those it must not show ("-" first).
var measureShown = map[string][]string{
	"0000000A":             {"margin-top:18pt", "margin-bottom:18pt", "line-height:1.0791666666666666", "margin-left:28.35pt", "font-size:20pt"},
	"0000000B":             {"margin-top:12pt", "line-height:14pt", "text-indent:-18pt", "font-size:10.5pt"},
	"0000000C":             {"margin-bottom:70.85pt", "text-indent:14.15pt", "font-size:18pt"},
	"0000000D":             {"margin-top:72pt", "margin-bottom:12pt", "font-size:11.3pt"},
	"table:1":              {"width:360pt", "border-spacing:2.85pt", "padding-top:7.2pt", "padding-left:5.4pt", "padding-bottom:5.65pt", "padding-right:5.65pt"},
	"table:1/row:1":        {"height:36pt"},
	"table:1/row:2":        {"height:28.35pt"},
	"table:1/row:1/cell:1": {"width:36pt"},
	"table:1/row:1/cell:2": {"width:28.35pt"},
	"table:1/row:1/cell:3": {"width:28.35pt"},
	"table:1/row:1/cell:4": {"width:36pt"},
	"table:1/row:1/cell:5": {"width:24pt"},
	"table:1/row:1/cell:6": {"width:72pt", "padding-top:4pt", "padding-left:3.6pt"},
	"table:1/row:2/cell:1": {"width:50%"},
	"table:1/row:2/cell:2": {"width:50%"},
	"table:1/row:2/cell:3": {"width:12.5%"},
	"table:1/row:2/cell:4": {"-", "width:"},
	"table:1/row:2/cell:5": {"-", "width:"},
	"table:1/row:2/cell:6": {"width:5.4pt"},
}

// measureNotes are the notes read gives for measuresBody's values in no
// form read can show.
var measureNotes = []string{
	`w:tcW w:w="12pt" is not a length read can show; it is left out`,
	`w:tcW w:w="abc" is not a length read can show; it is left out`,
}

// readDocument is read's whole result for the document at path.
func readDocument(t *testing.T, path string) map[string]any {
	t.Helper()
	b, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
	if err != nil {
		t.Fatal(err)
	}
	res, err := read.Read(b, "document", "", read.Options{Equation: math.OMMLToLaTeX})
	if err != nil {
		t.Fatal(err)
	}
	return res.Object()
}

// idTag matches an element's start tag with its id.
var idTag = regexp.MustCompile(`<(?:p|table|tr|td)\b[^>]*\bid="([^"]+)"[^>]*>`)

// startTags is each start tag of markup by its element's id.
func startTags(markup string) map[string]string {
	out := map[string]string{}
	for _, m := range idTag.FindAllStringSubmatch(markup, -1) {
		if _, ok := out[m[1]]; !ok {
			out[m[1]] = m[0]
		}
	}
	return out
}

// checkMeasuresShown checks read's result for the document at path
// against measureShown and measureNotes, and the grid's columns.
func checkMeasuresShown(t *testing.T, name, path string) {
	t.Helper()
	res := readDocument(t, path)
	markup, _ := res["markup"].(string)
	tags := startTags(markup)
	for id, decls := range measureShown {
		tag, ok := tags[id]
		if !ok {
			t.Errorf("%s: read shows no %s in\n%s", name, id, markup)
			continue
		}
		if len(decls) > 0 && decls[0] == "-" {
			for _, d := range decls[1:] {
				if strings.Contains(tag, d) {
					t.Errorf("%s: read shows %s, want no %s in it", name, tag, d)
				}
			}
			continue
		}
		for _, d := range decls {
			if !strings.Contains(tag, d+";") {
				t.Errorf("%s: read shows %s, want %s in it", name, tag, d)
			}
		}
	}
	var reasons []string
	notes, _ := res["notes"].([]any)
	for _, n := range notes {
		if o, ok := n.(read.Object); ok {
			reasons = append(reasons, o["at"].(string)+": "+o["reason"].(string))
		}
	}
	for _, want := range measureNotes {
		if !slices.Contains(reasons, "word/document.xml: "+want) {
			t.Errorf("%s: notes %q, want one at word/document.xml: %s", name, reasons, want)
		}
	}
	tables, _ := res["tables"].([]any)
	if len(tables) == 0 {
		t.Fatalf("%s: read lists no table", name)
	}
	grid := tables[0].(map[string]any)["grid_twips"]
	if got, want := fmt.Sprint(grid), "[1440 1440 1440 1440 1440 1440]"; got != want {
		t.Errorf("%s: grid_twips %s, want %s", name, got, want)
	}
}

// TestMeasuresRead: read shows every length and percentage of
// measuresBody, whatever form holds it, in a Transitional and a Strict
// document: widths, cell spacing, margins, row heights, grid columns,
// paragraph spacing, indents and font sizes; a value in no form read
// can show is left out with a note, never shown as a zero.
func TestMeasuresRead(t *testing.T) {
	for _, strict := range []bool{false, true} {
		name := map[bool]string{false: "transitional", true: "strict"}[strict]
		checkMeasuresShown(t, name, measuresDocx(t, strict))
	}
}

// twipsPt is a length as the plans take it, in twips.
func twipsPt(twips int64) *ops.Points { return new(ops.Points(twips)) }

// measureIdentitySpecs are operations that set what read shows of
// measuresBody (els is read's markup of each paragraph by id): each must
// write nothing, whatever form holds the value.
func measureIdentitySpecs(els map[string]string) map[string]ops.Spec {
	one := func(id string) ops.ParagraphTargets {
		return ops.ParagraphTargets{Items: []ops.ParagraphAddress{ops.ParagraphAddress(id)}}
	}
	specs := map[string]ops.Spec{
		"format A": &ops.FormatParagraph{At: one("0000000A"), SpaceBefore: twipsPt(360), SpaceAfter: twipsPt(360),
			LineSpacing: &ops.LineSpacing{Mode: "multiple", Multiple: 1.0791666666666666}, IndentLeft: new(ops.SignedPoints(567))},
		"format B": &ops.FormatParagraph{At: one("0000000B"), SpaceBefore: twipsPt(240),
			LineSpacing: &ops.LineSpacing{Mode: "exact", Points: 280}, FirstLineIndent: new(ops.SignedPoints(-360))},
		"format C":    &ops.FormatParagraph{At: one("0000000C"), SpaceAfter: twipsPt(1417), FirstLineIndent: new(ops.SignedPoints(283))},
		"format D":    &ops.FormatParagraph{At: one("0000000D"), SpaceBefore: twipsPt(1440), SpaceAfter: twipsPt(240)},
		"text size A": &ops.FormatText{At: "0000000A", Select: "x", FontSize: twipsPt(400)},
		"text size B": &ops.FormatText{At: "0000000B", Select: "b", FontSize: twipsPt(210)},
		"text size C": &ops.FormatText{At: "0000000C", Select: "c", FontSize: twipsPt(360)},
		"table": &ops.FormatTable{At: "table:1", Format: ops.TableFormat{
			Width: &ops.TableWidth{Unit: "points", Points: 7200}, CellSpacing: twipsPt(57),
			Padding:      &ops.CellPadding{Top: twipsPt(144), Left: twipsPt(108), Bottom: twipsPt(113), Right: twipsPt(113)},
			ColumnWidths: &[]ops.Points{1440, 1440, 1440, 1440, 1440, 1440}}},
		"row 1":   &ops.FormatRow{At: "table:1/row:1", Format: ops.RowFormat{Height: twipsPt(720)}},
		"row 2":   &ops.FormatRow{At: "table:1/row:2", Format: ops.RowFormat{Height: twipsPt(567)}},
		"cell 6":  &ops.FormatCell{At: "table:1/row:1/cell:6", Format: ops.CellFormat{Width: &ops.TableWidth{Unit: "points", Points: 1440}, Padding: &ops.CellPadding{Top: twipsPt(80), Left: twipsPt(72)}}},
		"cell 7":  &ops.FormatCell{At: "table:1/row:2/cell:1", Format: ops.CellFormat{Width: &ops.TableWidth{Unit: "percent", Percent: 50}}},
		"cell 8":  &ops.FormatCell{At: "table:1/row:2/cell:2", Format: ops.CellFormat{Width: &ops.TableWidth{Unit: "percent", Percent: 50}}},
		"cell 9":  &ops.FormatCell{At: "table:1/row:2/cell:3", Format: ops.CellFormat{Width: &ops.TableWidth{Unit: "percent", Percent: 12.5}}},
		"cell 12": &ops.FormatCell{At: "table:1/row:2/cell:6", Format: ops.CellFormat{Width: &ops.TableWidth{Unit: "points", Points: 108}}},
	}
	for i, tw := range []int64{720, 567, 567, 720, 480} {
		specs["cell "+string(rune('1'+i))] = &ops.FormatCell{At: "table:1/row:1/cell:" + string(rune('1'+i)),
			Format: ops.CellFormat{Width: &ops.TableWidth{Unit: "points", Points: ops.Points(tw)}}}
	}
	for _, id := range []string{"0000000A", "0000000B", "0000000C"} {
		specs["replace "+id] = &ops.ReplaceParagraph{At: ops.ParagraphAddress(id), HTML: els[id]}
	}
	return specs
}

// TestMeasuresIdentity: in a Transitional and a Strict document, in
// either mode, read's markup of measuresBody's paragraphs sent back and
// each format operation setting a length or percentage read shows
// (measureIdentitySpecs) write nothing: the stored form ("0.25in",
// "50%", "20pt") is kept.
func TestMeasuresIdentity(t *testing.T) {
	for _, strict := range []bool{false, true} {
		class := map[bool]string{false: "transitional", true: "strict"}[strict]
		src := measuresDocx(t, strict)
		_, els := paragraphElements(readMarkup(t, src))
		before, err := os.ReadFile(src) //nolint:gosec // G304: the test's own copy
		if err != nil {
			t.Fatal(err)
		}
		specs := measureIdentitySpecs(els)
		for _, name := range slices.Sorted(maps.Keys(specs)) {
			for _, mode := range []string{laws.Direct, laws.Track} {
				path := laws.Private(t, src)
				r := commit(t, path, planOf(t, path, mode, specs[name]))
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

// measureWrite is an operation changing a length of measuresBody and
// what the main document must then hold, by conformance class: the
// form the attribute already had ("20pt" stays a measure, "1440" twips,
// "2500" fiftieths), or for a new attribute the class's (Transitional
// twips, Strict a universal measure in points).
type measureWrite struct {
	name                 string
	spec                 ops.Spec
	transitional, strict []string
	shown                map[string]string
}

// measureWrites are the measureWrite cases.
func measureWrites() []measureWrite {
	one := func(id string) ops.ParagraphTargets {
		return ops.ParagraphTargets{Items: []ops.ParagraphAddress{ops.ParagraphAddress(id)}}
	}
	return []measureWrite{
		{"spacing kept form", &ops.FormatParagraph{At: one("0000000A"), SpaceBefore: twipsPt(120)},
			[]string{`w:before="6pt" w:after="0.25in" w:line="12.95pt"`}, []string{`w:before="6pt" w:after="0.25in" w:line="12.95pt"`},
			map[string]string{"0000000A": "margin-top:6pt"}},
		{"spacing new", &ops.FormatParagraph{At: one("0000000B"), SpaceAfter: twipsPt(130)},
			[]string{`w:after="130"`}, []string{`w:after="6.50pt"`}, map[string]string{"0000000B": "margin-bottom:6.5pt"}},
		{"line kept form", &ops.FormatParagraph{At: one("0000000B"), LineSpacing: &ops.LineSpacing{Mode: "exact", Points: 300}},
			[]string{`w:line="15pt"`}, []string{`w:line="15pt"`}, map[string]string{"0000000B": "line-height:15pt"}},
		{"indent kept form", &ops.FormatParagraph{At: one("0000000A"), IndentLeft: new(ops.SignedPoints(600))},
			[]string{`<w:ind w:left="30pt"/>`}, []string{`<w:ind w:start="30pt"/>`}, map[string]string{"0000000A": "margin-left:30pt"}},
		{"indent new", &ops.FormatParagraph{At: one("0000000D"), IndentRight: new(ops.SignedPoints(200))},
			[]string{`<w:ind w:right="200"/>`}, []string{`<w:ind w:end="10pt"/>`}, map[string]string{"0000000D": "margin-right:10pt"}},
		{"replace spacing", &ops.ReplaceParagraph{At: "0000000C", HTML: `<p id="0000000C" style="margin-bottom:12pt;margin-top:3pt;">c</p>`},
			[]string{`w:after="12pt"`, `w:before="60"`}, []string{`w:after="12pt"`, `w:before="3pt"`},
			map[string]string{"0000000C": "margin-bottom:12pt"}},
		{"font size kept form", &ops.FormatText{At: "0000000A", Select: "ax", FontSize: twipsPt(240)},
			[]string{`<w:sz w:val="12pt"/>`}, []string{`<w:sz w:val="12pt"/>`}, map[string]string{"0000000A": "font-size:12pt"}},
		{"font size of an unreadable one", &ops.FormatText{At: "0000000D", Select: "d", FontSize: twipsPt(240)},
			[]string{`<w:sz w:val="12pt"/>`}, []string{`<w:sz w:val="12pt"/>`}, map[string]string{"0000000D": "font-size:12pt"}},
		{"replace font size", &ops.ReplaceParagraph{At: "0000000B", HTML: `<p id="0000000B" style="margin-top:12pt;line-height:14pt;text-indent:-18pt;"><span style="font-size:9pt;">b</span></p>`},
			[]string{`<w:sz w:val="9pt"/>`}, []string{`<w:sz w:val="9pt"/>`}, map[string]string{"0000000B": "font-size:9pt"}},
		{"table width kept form", &ops.FormatTable{At: "table:1", Format: ops.TableFormat{Width: &ops.TableWidth{Unit: "points", Points: 7000},
			ColumnWidths: &[]ops.Points{1000, 1440, 1440, 1440, 1440, 1000}}},
			[]string{`<w:tblW w:w="350pt" w:type="dxa"/>`, `<w:gridCol w:w="50pt"/>`, `<w:gridCol w:w="1000"/>`},
			[]string{`<w:tblW w:w="350pt" w:type="dxa"/>`, `<w:gridCol w:w="50pt"/>`, `<w:gridCol w:w="1000"/>`},
			map[string]string{"table:1": "width:350pt"}},
		{"table width percent new", &ops.FormatTable{At: "table:1", Format: ops.TableFormat{Width: &ops.TableWidth{Unit: "percent", Percent: 80}}},
			[]string{`<w:tblW w:w="4000" w:type="pct"/>`}, []string{`<w:tblW w:w="80%" w:type="pct"/>`}, map[string]string{"table:1": "width:80%"}},
		{"cell widths", &ops.FormatCell{At: "table:1/row:1/cell:1", Format: ops.CellFormat{Width: &ops.TableWidth{Unit: "points", Points: 800},
			Padding: &ops.CellPadding{Left: twipsPt(100)}}},
			[]string{`<w:tcW w:w="40pt" w:type="dxa"/><w:tcMar><w:left w:w="100" w:type="dxa"/></w:tcMar>`},
			[]string{`<w:tcW w:w="40pt" w:type="dxa"/><w:tcMar><w:start w:w="5pt" w:type="dxa"/></w:tcMar>`},
			map[string]string{"table:1/row:1/cell:1": "width:40pt"}},
		{"cell width twips", &ops.FormatCell{At: "table:1/row:1/cell:6", Format: ops.CellFormat{Width: &ops.TableWidth{Unit: "points", Points: 800},
			Padding: &ops.CellPadding{Top: twipsPt(100)}}},
			[]string{`<w:tcW w:w="800" w:type="dxa"/><w:tcMar><w:top w:w="5pt" w:type="dxa"/>`},
			[]string{`<w:tcW w:w="800" w:type="dxa"/><w:tcMar><w:top w:w="5pt" w:type="dxa"/>`},
			map[string]string{"table:1/row:1/cell:6": "padding-top:5pt"}},
		{"cell percents", &ops.FormatCell{At: "table:1/row:2/cell:1", Format: ops.CellFormat{Width: &ops.TableWidth{Unit: "percent", Percent: 25}}},
			[]string{`<w:tcW w:w="25%" w:type="pct"/>`}, []string{`<w:tcW w:w="25%" w:type="pct"/>`}, map[string]string{"table:1/row:2/cell:1": "width:25%"}},
		{"cell fiftieths", &ops.FormatCell{At: "table:1/row:2/cell:2", Format: ops.CellFormat{Width: &ops.TableWidth{Unit: "percent", Percent: 25}}},
			[]string{`<w:tcW w:w="1250" w:type="pct"/>`}, []string{`<w:tcW w:w="1250" w:type="pct"/>`}, map[string]string{"table:1/row:2/cell:2": "width:25%"}},
		{"row height", &ops.FormatRow{At: "table:1/row:2", Format: ops.RowFormat{Height: twipsPt(600)}},
			[]string{`<w:trHeight w:val="30pt"/>`}, []string{`<w:trHeight w:val="30pt"/>`}, map[string]string{"table:1/row:2": "height:30pt"}},
	}
}

// TestMeasuresWrite: each measureWrites operation, in either mode (the
// tracked change then accepted), writes its value in the form its case
// names for the document's conformance class, and read shows it.
func TestMeasuresWrite(t *testing.T) {
	for _, strict := range []bool{false, true} {
		class := map[bool]string{false: "transitional", true: "strict"}[strict]
		src := measuresDocx(t, strict)
		for _, c := range measureWrites() {
			want := c.transitional
			if strict {
				want = c.strict
			}
			for _, mode := range []string{laws.Direct, laws.Track} {
				path := laws.Private(t, src)
				r := commit(t, path, planOf(t, path, mode, c.spec))
				if r.Outcome != Committed {
					t.Fatalf("%s %s %s: %s %+v", class, c.name, mode, r.Outcome, r.Diagnostic)
				}
				if mode == laws.Track {
					commit(t, path, planOf(t, path, laws.Direct, settle("all", "accept")))
				}
				x := mainXML(t, path)
				for _, w := range want {
					if !strings.Contains(x, w) {
						t.Errorf("%s %s %s: no %s in\n%s", class, c.name, mode, w, x)
					}
				}
				if strict {
					if got := packageTransitional(t, path); len(got) != 0 {
						t.Errorf("%s %s %s: Strict output holds Transitional forms %v", class, c.name, mode, got)
					}
				}
				tags := startTags(readMarkup(t, path))
				for id, d := range c.shown {
					if !strings.Contains(tags[id], d+";") {
						t.Errorf("%s %s %s: read shows %s, want %s in it", class, c.name, mode, tags[id], d)
					}
				}
			}
		}
	}
}
