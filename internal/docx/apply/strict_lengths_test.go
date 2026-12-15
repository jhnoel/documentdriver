package apply

import (
	"bytes"
	"crypto/sha256"
	"encoding/hex"
	"fmt"
	"maps"
	"os"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// lengthsBody holds what the length-writing operations of
// lengthWrites edit: two plain paragraphs, and two section boundaries,
// one (section:0000000C) whose page, margins and columns are held as
// universal measures, as Word's Strict files hold them, and one
// (section:0000000D) holding twips counts. The body's own final section
// has no properties, so every length an operation gives it is new.
const lengthsBody = `<w:p w14:paraId="0000000A"><w:r><w:t>a</w:t></w:r></w:p>` +
	`<w:p w14:paraId="0000000B"><w:r><w:t>b</w:t></w:r></w:p>` +
	`<w:p w14:paraId="0000000C"><w:pPr><w:sectPr><w:pgSz w:w="612pt" w:h="792pt"/>` +
	`<w:pgMar w:top="72pt" w:right="72pt" w:bottom="72pt" w:left="72pt" w:header="36pt" w:footer="36pt" w:gutter="0pt"/>` +
	`<w:cols w:space="36pt"/></w:sectPr></w:pPr><w:r><w:t>c</w:t></w:r></w:p>` +
	`<w:p w14:paraId="0000000D"><w:pPr><w:sectPr><w:pgSz w:w="12240" w:h="15840"/>` +
	`<w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/>` +
	`<w:cols w:space="720"/></w:sectPr></w:pPr><w:r><w:t>d</w:t></w:r></w:p>`

// lengthsDocx writes lengthsBody as a Transitional or a Strict document.
func lengthsDocx(t *testing.T, strict bool) string {
	t.Helper()
	if strict {
		return strictDocx(t, lengthsBody)
	}
	return runPropsDocx(t, lengthsBody, indentStyles)
}

// lengthWrite is an operation writing lengths and what its output must
// hold, by conformance class: in part, each string (a new length in the
// class's form: Transitional a count, Strict a universal measure in
// points; a changed one in the form the attribute held); and what read
// then shows (shown, given the result of read; nil where read shows
// none of them: read lists no list level's indents, and no header's
// paragraphs).
type lengthWrite struct {
	name                 string
	spec                 ops.Spec
	part                 string
	transitional, strict []string
	shown                func(t *testing.T, res map[string]any) []string
}

// sectionShown returns a check that read lists section id with each of
// its key (page_size, margins or columns) attributes at the points
// given.
func sectionShown(id, key string, want map[string]float64) func(t *testing.T, res map[string]any) []string {
	return func(t *testing.T, res map[string]any) []string {
		t.Helper()
		secs, _ := res["sections"].([]any)
		for _, s := range secs {
			o, ok := s.(read.Object)
			if !ok || o["id"] != id {
				continue
			}
			got, _ := o[key].(read.Object)
			var bad []string
			for k, v := range want {
				if fmt.Sprint(got[k]) != fmt.Sprint(v) {
					bad = append(bad, fmt.Sprintf("%s %s.%s is %v, want %v", id, key, k, got[k], v))
				}
			}
			return bad
		}
		return []string{"read lists no " + id}
	}
}

// markupShown returns a check that read's markup holds each string.
func markupShown(want ...string) func(t *testing.T, res map[string]any) []string {
	return func(t *testing.T, res map[string]any) []string {
		t.Helper()
		m, _ := res["markup"].(string)
		var bad []string
		for _, w := range want {
			if !strings.Contains(m, w) {
				bad = append(bad, "read's markup has no "+w)
			}
		}
		return bad
	}
}

// gridShown returns a check that read lists the first table's grid as
// want (twips).
func gridShown(want string) func(t *testing.T, res map[string]any) []string {
	return func(t *testing.T, res map[string]any) []string {
		t.Helper()
		tables, _ := res["tables"].([]any)
		if len(tables) == 0 {
			return []string{"read lists no table"}
		}
		if got := fmt.Sprint(tables[0].(read.Object)["grid_twips"]); got != want {
			return []string{"grid_twips " + got + ", want " + want}
		}
		return nil
	}
}

// lengthWrites are the lengthWrite cases: sections (margins, the header
// and footer distances, page size, columns), list levels (list.set's
// levels, and the template levels of a list in header.set's html),
// a new table's grid (table.insert), and paragraph spacing and indents
// from html (paragraph.insert, table.insert's cells, header.set), and a
// new notes part's separators (paragraph.replace with a footnote).
func lengthWrites() []lengthWrite {
	final, sc, sd := ops.SectionAddress("section:final"), ops.SectionAddress("section:0000000C"), ops.SectionAddress("section:0000000D")
	doc := "word/document.xml"
	one := []ops.ParagraphAddress{"0000000B"}
	styled := `<p style="margin-top:6pt;margin-left:10pt;text-indent:-3pt;line-height:14pt;">x</p>`
	return []lengthWrite{
		{"margins new", &ops.SetPageMargins{At: &final, Top: new(ops.Points(720))}, doc,
			[]string{`<w:sectPr><w:pgMar w:top="720" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr></w:body>`},
			[]string{`<w:sectPr><w:pgMar w:top="36pt" w:right="72pt" w:bottom="72pt" w:left="72pt" w:header="36pt" w:footer="36pt" w:gutter="0pt"/></w:sectPr></w:body>`},
			sectionShown("section:final", "margins", map[string]float64{"top": 36, "left": 72, "header": 36, "gutter": 0})},
		{"margins kept measure", &ops.SetPageMargins{At: &sc, Header: new(ops.Points(600)), Left: new(ops.Points(1000))}, doc,
			[]string{`w:left="50pt" w:header="30pt" w:footer="36pt"`}, []string{`w:left="50pt" w:header="30pt" w:footer="36pt"`},
			sectionShown("section:0000000C", "margins", map[string]float64{"header": 30, "left": 50})},
		{"margins kept count", &ops.SetPageMargins{At: &sd, Footer: new(ops.Points(600))}, doc,
			[]string{`w:header="720" w:footer="600"`}, []string{`w:header="720" w:footer="600"`},
			sectionShown("section:0000000D", "margins", map[string]float64{"footer": 30})},
		{"page size new", &ops.SetSectionLayout{At: &final, Orientation: new("landscape")}, doc,
			[]string{`<w:pgSz w:w="15840" w:h="12240" w:orient="landscape"/>`}, []string{`<w:pgSz w:w="792pt" w:h="612pt" w:orient="landscape"/>`},
			sectionShown("section:final", "page_size", map[string]float64{"w": 792, "h": 612})},
		{"page size kept measure", &ops.SetSectionLayout{At: &sc, PageSize: new("a4")}, doc,
			[]string{`<w:pgSz w:w="595.30pt" w:h="841.90pt" w:orient="portrait"/>`}, []string{`<w:pgSz w:w="595.30pt" w:h="841.90pt" w:orient="portrait"/>`},
			sectionShown("section:0000000C", "page_size", map[string]float64{"w": 595.3, "h": 841.9})},
		{"page size kept count", &ops.SetSectionLayout{At: &sd, PageSize: new("a4")}, doc,
			[]string{`<w:pgSz w:w="11906" w:h="16838" w:orient="portrait"/>`}, []string{`<w:pgSz w:w="11906" w:h="16838" w:orient="portrait"/>`},
			sectionShown("section:0000000D", "page_size", map[string]float64{"w": 595.3, "h": 841.9})},
		{"columns new", &ops.SetSectionLayout{At: &final, Columns: new(uint32(2)), ColumnSpacing: new(ops.Points(360))}, doc,
			[]string{`<w:cols w:num="2" w:space="360" w:equalWidth="1"/>`}, []string{`<w:cols w:num="2" w:space="18pt" w:equalWidth="1"/>`},
			sectionShown("section:final", "columns", map[string]float64{"space": 18})},
		{"column widths new", &ops.SetSectionLayout{At: &final, ColumnWidths: &[]ops.Points{4000, 4000}, ColumnSpacing: new(ops.Points(720))}, doc,
			[]string{`<w:col w:w="4000" w:space="720"/><w:col w:w="4000" w:space="0"/>`}, []string{`<w:col w:w="200pt" w:space="36pt"/><w:col w:w="200pt" w:space="0pt"/>`},
			sectionShown("section:final", "columns", map[string]float64{"space": 36})},
		{"column spacing kept measure", &ops.SetSectionLayout{At: &sc, ColumnSpacing: new(ops.Points(360))}, doc,
			[]string{`<w:cols w:space="18pt"/>`}, []string{`<w:cols w:space="18pt"/>`},
			sectionShown("section:0000000C", "columns", map[string]float64{"space": 18})},
		{"list levels", &ops.SetList{At: one, Levels: &[]ops.ListLevel{{Format: "decimal", Label: "%1.", IndentLeft: new(ops.SignedPoints(400)),
			IndentRight: new(ops.SignedPoints(200)), FirstLineIndent: new(ops.SignedPoints(-100))}}}, "word/numbering.xml",
			[]string{`<w:ind w:left="400" w:right="200" w:hanging="100"/>`}, []string{`<w:ind w:start="20pt" w:end="10pt" w:hanging="5pt"/>`}, nil},
		{"list template", &ops.SetHeader{HTML: `<ul><li>x</li></ul>`}, "word/numbering.xml",
			[]string{`<w:ind w:left="720" w:hanging="360"/>`, `<w:ind w:left="6480" w:hanging="360"/>`},
			[]string{`<w:ind w:start="36pt" w:hanging="18pt"/>`, `<w:ind w:start="324pt" w:hanging="18pt"/>`}, nil},
		{"table.insert", &ops.InsertTable{At: "0000000A", Position: "after", Rows: 1, Columns: 2, Cells: &[][]string{{styled, "y"}}}, doc,
			[]string{`<w:gridCol w:w="2400"/><w:gridCol w:w="2400"/>`, `<w:spacing w:before="120" w:line="280" w:lineRule="exact"/><w:ind w:hanging="60" w:left="200"/>`},
			[]string{`<w:gridCol w:w="120pt"/><w:gridCol w:w="120pt"/>`, `<w:spacing w:before="6pt" w:line="14pt" w:lineRule="exact"/><w:ind w:hanging="3pt" w:start="10pt"/>`},
			func(t *testing.T, res map[string]any) []string {
				return append(gridShown("[2400 2400]")(t, res), markupShown("margin-left:10pt;", "text-indent:-3pt;", "line-height:14pt;")(t, res)...)
			}},
		{"paragraph.insert", &ops.InsertParagraph{At: "0000000A", Position: "after", HTML: ops.ParagraphContent{Items: []string{styled}}}, doc,
			[]string{`<w:spacing w:before="120" w:line="280" w:lineRule="exact"/><w:ind w:hanging="60" w:left="200"/>`},
			[]string{`<w:spacing w:before="6pt" w:line="14pt" w:lineRule="exact"/><w:ind w:hanging="3pt" w:start="10pt"/>`},
			markupShown("margin-top:6pt;", "margin-left:10pt;", "text-indent:-3pt;", "line-height:14pt;")},
		{"header.set", &ops.SetHeader{HTML: styled}, "word/header1.xml",
			[]string{`<w:spacing w:before="120" w:line="280" w:lineRule="exact"/><w:ind w:hanging="60" w:left="200"/>`},
			[]string{`<w:spacing w:before="6pt" w:line="14pt" w:lineRule="exact"/><w:ind w:hanging="3pt" w:start="10pt"/>`}, nil},
		{"new notes part", &ops.ReplaceParagraph{At: "0000000B", HTML: `b<footnote>Note</footnote>`}, "word/footnotes.xml",
			[]string{`<w:spacing w:after="0" w:line="240" w:lineRule="auto"/>`}, []string{`<w:spacing w:after="0pt" w:line="12pt" w:lineRule="auto"/>`}, nil},
	}
}

// TestLengthWrites: each lengthWrites operation, in a Transitional and a
// Strict document and in either mode its contract allows (the tracked
// change then accepted), writes its lengths in the form its case names
// for the class, no Transitional form into a Strict document
// (transitionalOnly) and no more lengths held as counts
// (countedLengths) than its input, and read shows the values written.
func TestLengthWrites(t *testing.T) {
	checkLengthWrites(t, lengthsDocx, lengthWrites(), laws.Direct, laws.Track)
}

// checkLengthWrites applies each of cases to a copy of the document
// docx writes for each conformance class, in each of modes (a tracked
// change then accepted), and checks what TestLengthWrites says.
func checkLengthWrites(t *testing.T, docx func(t *testing.T, strict bool) string, cases []lengthWrite, modes ...string) {
	t.Helper()
	for _, strict := range []bool{false, true} {
		class := map[bool]string{false: "transitional", true: "strict"}[strict]
		src := docx(t, strict)
		in, err := os.ReadFile(src) //nolint:gosec // G304: the test's own copy
		if err != nil {
			t.Fatal(err)
		}
		counts := countedLengths(t, in)
		for _, c := range cases {
			want := c.transitional
			if strict {
				want = c.strict
			}
			for _, mode := range modes {
				path := laws.Private(t, src)
				r := commit(t, path, planOf(t, path, mode, c.spec))
				if r.Outcome != Committed {
					t.Fatalf("%s %s %s: %s %+v", class, c.name, mode, r.Outcome, r.Diagnostic)
				}
				if mode == laws.Track {
					commit(t, path, planOf(t, path, laws.Direct, settle("all", "accept")))
				}
				x := partXML(t, path, c.part)
				for _, w := range want {
					if !strings.Contains(x, w) {
						t.Errorf("%s %s %s: no %s in %s:\n%s", class, c.name, mode, w, c.part, x)
					}
				}
				if strict {
					if got := packageTransitional(t, path); len(got) != 0 {
						t.Errorf("%s %s %s: Strict output holds Transitional forms %v", class, c.name, mode, got)
					}
					out, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
					if err != nil {
						t.Fatal(err)
					}
					for k, n := range countedLengths(t, out) {
						if n > counts[k] {
							t.Errorf("%s %s %s: output holds %d of %s as counts, the input %d", class, c.name, mode, n, k, counts[k])
						}
					}
				}
				if c.shown != nil {
					for _, bad := range c.shown(t, readDocument(t, path)) {
						t.Errorf("%s %s %s: %s", class, c.name, mode, bad)
					}
				}
			}
		}
	}
}

// autoWidthsDocx writes a document of a paragraph (0000000A) and a
// table of one row of two cells whose table and cell widths are dxa
// lengths, as a Transitional or a Strict document (Strict: universal
// measures, as Word's Strict files hold them).
func autoWidthsDocx(t *testing.T, strict bool) string {
	t.Helper()
	tw, cw := "2880", "1440"
	if strict {
		tw, cw = "144pt", "72pt"
	}
	body := `<w:p w14:paraId="0000000A"><w:r><w:t>a</w:t></w:r></w:p>` +
		`<w:tbl><w:tblPr><w:tblW w:w="` + tw + `" w:type="dxa"/></w:tblPr><w:tblGrid><w:gridCol w:w="` + cw + `"/><w:gridCol w:w="` + cw + `"/></w:tblGrid>` +
		`<w:tr><w:tc><w:tcPr><w:tcW w:w="` + cw + `" w:type="dxa"/></w:tcPr><w:p w14:paraId="0000000E"><w:r><w:t>x</w:t></w:r></w:p></w:tc>` +
		`<w:tc><w:tcPr><w:tcW w:w="` + cw + `" w:type="dxa"/></w:tcPr><w:p w14:paraId="0000000F"><w:r><w:t>y</w:t></w:r></w:p></w:tc></w:tr></w:tbl>` +
		`<w:p w14:paraId="0000000B"><w:r><w:t>b</w:t></w:r></w:p>`
	if strict {
		return strictDocx(t, body)
	}
	return runPropsDocx(t, body, indentStyles)
}

// autoWidthWrites are the operations that write an automatic table or
// cell width (CT_TblWidth type auto): its w:w is a length of zero in
// the form of the part's class, "0" in a Transitional part and "0pt" in
// a Strict one, whose ST_MeasurementOrPercent takes no count. The
// direct cases are cell.merge (direct only) and table.format; table.insert
// runs in either mode. A table from html (create) is
// TestPlaceTableAutoWidths in internal/docx/build.
func autoWidthWrites() (direct, both []lengthWrite) {
	doc := "word/document.xml"
	auto := func(tag string) [2]string {
		return [2]string{`<w:` + tag + ` w:w="0" w:type="auto"/>`, `<w:` + tag + ` w:w="0pt" w:type="auto"/>`}
	}
	tbl, tc := auto("tblW"), auto("tcW")
	direct = []lengthWrite{
		{"table.format width auto", &ops.FormatTable{At: "table:1", Format: ops.TableFormat{Width: &ops.TableWidth{Unit: "auto"}}}, doc,
			[]string{tbl[0]}, []string{tbl[1]}, markupShown("<table")},
		{"cell.merge", &ops.MergeCells{At: "table:1/row:1/cell:1", RowSpan: 1, ColumnSpan: 2}, doc,
			[]string{tc[0]}, []string{tc[1]}, markupShown("<table")},
	}
	both = []lengthWrite{
		{"table.insert", &ops.InsertTable{At: "0000000A", Position: "after", Rows: 1, Columns: 1}, doc,
			[]string{tbl[0]}, []string{tbl[1]}, markupShown("<table")},
	}
	return direct, both
}

// TestAutoWidthWrites: each autoWidthWrites operation writes an
// automatic width's zero in the form of the part's class, with what
// TestLengthWrites checks besides (checkLengthWrites).
func TestAutoWidthWrites(t *testing.T) {
	direct, both := autoWidthWrites()
	checkLengthWrites(t, autoWidthsDocx, direct, laws.Direct)
	checkLengthWrites(t, autoWidthsDocx, both, laws.Direct, laws.Track)
}

// TestLengthIdentity: in a Transitional and a Strict document, in either
// mode, a section operation setting the lengths read shows for a section
// whose lengths are universal measures (section:0000000C) or counts
// (section:0000000D) writes nothing: the stored form is kept.
func TestLengthIdentity(t *testing.T) {
	specs := map[string]ops.Spec{}
	for _, id := range []string{"0000000C", "0000000D"} {
		at := ops.SectionAddress("section:" + id)
		specs["margins "+id] = &ops.SetPageMargins{At: &at, Top: new(ops.Points(1440)), Left: new(ops.Points(1440)),
			Header: new(ops.Points(720)), Footer: new(ops.Points(720)), Gutter: new(ops.Points(0))}
		specs["page "+id] = &ops.SetSectionLayout{At: &at, PageSize: new("letter"), Orientation: new("portrait")}
		specs["page lengths "+id] = &ops.SetSectionLayout{At: &at, Width: new(ops.Points(12240)), Height: new(ops.Points(15840))}
		specs["column spacing "+id] = &ops.SetSectionLayout{At: &at, ColumnSpacing: new(ops.Points(720))}
	}
	for _, strict := range []bool{false, true} {
		class := map[bool]string{false: "transitional", true: "strict"}[strict]
		src := lengthsDocx(t, strict)
		before, err := os.ReadFile(src) //nolint:gosec // G304: the test's own copy
		if err != nil {
			t.Fatal(err)
		}
		for name, spec := range specs {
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

// countedLength matches a WordprocessingML length attribute written as a
// count (an optionally signed integer) on an element whose lengths the
// operations of lengthSweepSpecs write: sections, columns, indents,
// spacing, a grid column, a row height, and a table width (CT_TblWidth:
// a table's, a cell's, a table indent, cell spacing, a row's widths
// before and after), whose w:w Strict's ST_MeasurementOrPercent takes
// as a percentage or a universal measure only, never a count ("0"
// included; Word's Strict files write "0pt").
var countedLength = regexp.MustCompile(`<w:(pgSz|pgMar|cols|col|ind|spacing|gridCol|trHeight|tblW|tcW|tblInd|tblCellSpacing|wBefore|wAfter)\b[^>]*>`)

// countedMargins matches the cell margins of a table or a cell (also
// CT_TblWidth), whose children countedMargin matches.
var countedMargins = regexp.MustCompile(`(?s)<w:(tblCellMar|tcMar)>.*?</w:(?:tblCellMar|tcMar)>`)

// countedMargin matches one cell margin of a countedMargins element
// whose w:w is a count, with its local name.
var countedMargin = regexp.MustCompile(`<w:(top|bottom|start|end|left|right) [^>]*\bw:w="-?[0-9]+"`)

// countAttr matches one attribute of a countedLength element whose value
// is a count, with its local name.
var countAttr = regexp.MustCompile(`\sw:(w|h|top|right|bottom|left|header|footer|gutter|space|start|end|firstLine|hanging|before|after|line|val)="-?[0-9]+"`)

// countedLengths counts, by element and attribute, the lengths of
// countedLength elements and cell margins (countedMargins) in the XML
// parts of package b held as counts.
func countedLengths(t *testing.T, b []byte) map[string]int {
	t.Helper()
	out := map[string]int{}
	for name, data := range zipEntries(t, b) {
		if !strings.HasSuffix(name, ".xml") {
			continue
		}
		for _, m := range countedLength.FindAllStringSubmatch(string(data), -1) {
			for _, a := range countAttr.FindAllStringSubmatch(m[0], -1) {
				if m[1] == "spacing" && a[1] == "val" || m[1] == "cols" && a[1] == "val" {
					continue
				}
				out["/"+name+" w:"+m[1]+" w:"+a[1]]++
			}
		}
		for _, m := range countedMargins.FindAllStringSubmatch(string(data), -1) {
			for _, a := range countedMargin.FindAllStringSubmatch(m[0], -1) {
				out["/"+name+" w:"+m[1]+"/w:"+a[1]+" w:w"]++
			}
		}
	}
	return out
}

// lengthSweepSpecs are the plans TestStrictLengthsCorpus applies to a
// document whose first body paragraph is id: one per operation family
// that writes new lengths (section margins, page size and columns,
// list levels, a table, a paragraph from html, a header with a list, a
// footnote).
func lengthSweepSpecs(id string) map[string]ops.Spec {
	final := ops.SectionAddress("section:final")
	styled := `<p style="margin-top:6pt;margin-left:10pt;text-indent:-3pt;line-height:14pt;">x</p>`
	return map[string]ops.Spec{
		"section.set_margins": &ops.SetPageMargins{At: &final, Top: new(ops.Points(700)), Header: new(ops.Points(500)), Footer: new(ops.Points(500))},
		"section.set_layout":  &ops.SetSectionLayout{At: &final, PageSize: new("a4"), Orientation: new("landscape"), ColumnWidths: &[]ops.Points{3000, 3000}, ColumnSpacing: new(ops.Points(500))},
		"list.set": &ops.SetList{At: []ops.ParagraphAddress{ops.ParagraphAddress(id)}, Levels: &[]ops.ListLevel{{Format: "decimal", Label: "%1.",
			IndentLeft: new(ops.SignedPoints(400)), IndentRight: new(ops.SignedPoints(200)), FirstLineIndent: new(ops.SignedPoints(-100))}}},
		"table.insert":     &ops.InsertTable{At: ops.ParagraphAddress(id), Position: "after", Rows: 1, Columns: 2, Cells: &[][]string{{styled, "y"}}},
		"paragraph.insert": &ops.InsertParagraph{At: ops.InsertAnchor(id), Position: "after", HTML: ops.ParagraphContent{Items: []string{styled}}},
		"header.set":       &ops.SetHeader{HTML: styled + `<ul><li>x</li></ul>`},
		"footnote":         &ops.ReplaceParagraph{At: ops.ParagraphAddress(id), HTML: `x<footnote>Note</footnote>`},
	}
}

// TestStrictLengthsCorpus applies lengthSweepSpecs to the first body
// paragraph of every Strict document of DOCX_CORPUS, in either mode: no
// output holds a Transitional form (transitionalOnly) of a kind its
// input lacked, or more lengths held as counts (countedLengths) than
// its input: every new length is a universal measure. It logs the
// counts.
func TestStrictLengthsCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	paths := scanCorpus(t, "strict", dir, func(b []byte) bool {
		d, err := model.OpenDocument(b)
		return err == nil && d.IsStrict()
	})
	results := corpustest.Run(t, inputFiles(t, paths), func(t *testing.T, f corpustest.File, o *strictOutcome) {
		o.Applied, o.Refused = map[string]int{}, map[string]int{}
		b, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		o.Strict = true
		in := map[string]bool{}
		for _, k := range zipTransitional(t, b) {
			in[k] = true
		}
		counts := countedLengths(t, b)
		sum := sha256.Sum256(b)
		base := ops.SourceHash("sha256:" + hex.EncodeToString(sum[:]))
		ids, _ := paragraphElements(readMarkup(t, f.Path))
		if len(ids) == 0 {
			return
		}
		specs := lengthSweepSpecs(ids[0])
		for _, name := range slices.Sorted(maps.Keys(specs)) {
			for _, mode := range []string{laws.Direct, laws.Track} {
				p, d := ops.NewPlan(base, "Ann", ops.ChangeMode(mode), specs[name])
				if d != nil {
					o.Refused[name+" "+mode+" plan "+d.Code]++
					continue
				}
				r, err := Run(f.Path, p, Options{View: viewOpt})
				if err != nil {
					t.Fatalf("%s %s: %v", name, mode, err)
				}
				if r.Outcome == Rejected {
					o.Refused[name+" "+mode+" "+r.Diagnostic.Code+" "+r.Diagnostic.Path]++
					continue
				}
				o.Applied[name+" "+mode]++
				for _, k := range zipTransitional(t, r.Snapshot) {
					if !in[k] {
						t.Errorf("%s %s: output holds %s, which the input does not", name, mode, k)
					}
				}
				for k, n := range countedLengths(t, r.Snapshot) {
					if n > counts[k] {
						t.Errorf("%s %s: output holds %d of %s as counts, the input %d", name, mode, n, k, counts[k])
					}
				}
			}
		}
	})
	files := 0
	applied, refused := map[string]int{}, map[string]int{}
	for _, r := range results {
		if r.Value.Strict {
			files++
		}
		for k, n := range r.Value.Applied {
			applied[k] += n
		}
		for k, n := range r.Value.Refused {
			refused[k] += n
		}
	}
	t.Logf("%d Strict files", files)
	for _, k := range slices.Sorted(maps.Keys(applied)) {
		t.Logf("  applied %5d %s", applied[k], k)
	}
	for _, k := range slices.Sorted(maps.Keys(refused)) {
		t.Logf("  refused %5d %s", refused[k], k)
	}
	if files == 0 && !corpustest.Sharded() {
		t.Error("no Strict document in DOCX_CORPUS")
	}
}
