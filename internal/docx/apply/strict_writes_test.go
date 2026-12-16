package apply

import (
	"bytes"
	"crypto/sha256"
	"encoding/hex"
	"maps"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// strictRels is the Strict relationships vocabulary: a relationship
// type is it, a slash and the type's last segment (as in the Strict
// files of the docx corpus, strict.docx among them).
const strictRels = "http://purl.oclc.org/ooxml/officeDocument/relationships"

// strictNS declares the namespaces of a Strict document part: Strict
// WordprocessingML and relationships, and the Office extensions Word
// writes beside them.
const strictNS = ` xmlns:w="` + model.NSStrictW + `" xmlns:r="` + strictRels + `"` +
	` xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml"` +
	` xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" mc:Ignorable="w14"`

// strictStyles is a Strict styles part with a default paragraph style.
const strictStyles = `<w:styles xmlns:w="` + model.NSStrictW + `">` +
	`<w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="22"/></w:rPr></w:rPrDefault></w:docDefaults>` +
	`<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>` +
	`<w:style w:type="table" w:default="1" w:styleId="TableNormal"><w:name w:val="Normal Table"/></w:style>` +
	`</w:styles>`

// strictType is relationship type rel in the Strict vocabulary.
func strictType(rel string) string { return strictRels + "/" + ctypes.Last(rel) }

// strictDocx writes a Strict (ISO/IEC 29500 Strict) document whose body
// is body, with strictStyles, as Word saves one: Strict namespaces in
// every part and Strict relationship types, the content types the
// same as Transitional's.
func strictDocx(t *testing.T, body string) string {
	t.Helper()
	const decl = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>`
	b, err := opc.BuildZip(
		opc.ZipMember{Name: "[Content_Types].xml", Body: decl + `<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">` +
			`<Default Extension="rels" ContentType="` + ctypes.CTPackageRelationships + `"/><Default Extension="xml" ContentType="application/xml"/>` +
			`<Override PartName="/word/document.xml" ContentType="` + ctypes.CTWordprocessingmlDocumentMain + `"/>` +
			`<Override PartName="/word/styles.xml" ContentType="` + ctypes.CTWordprocessingmlStyles + `"/></Types>`},
		opc.ZipMember{Name: "_rels/.rels", Body: decl + `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` +
			`<Relationship Id="rId1" Type="` + strictType(ctypes.RelOfficeDocument) + `" Target="word/document.xml"/></Relationships>`},
		opc.ZipMember{Name: "word/_rels/document.xml.rels", Body: decl + `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` +
			`<Relationship Id="rId1" Type="` + strictType(ctypes.RelStyles) + `" Target="styles.xml"/></Relationships>`},
		opc.ZipMember{Name: "word/styles.xml", Body: decl + strictStyles},
		opc.ZipMember{Name: "word/document.xml", Body: decl + `<w:document` + strictNS + ` w:conformance="strict"><w:body>` + body + `<w:sectPr/></w:body></w:document>`},
	)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "strict.docx")
	if err := os.WriteFile(path, b, 0o600); err != nil {
		t.Fatal(err)
	}
	return path
}

// Names and values of the Transitional vocabulary that the Strict one
// spells start and end. They are every pair the pinned Transitional
// wml.xsd (tools/conformance/ooxml-schemas) declares in one type, the
// Transitional name beside its Strict one: the attributes of CT_Ind,
// the children of CT_TblBorders, CT_TcBorders, CT_TblCellMar and
// CT_TcMar, and the values of ST_Jc, ST_JcTable and ST_TabJc.
var (
	transitionalInd     = regexp.MustCompile(`<w:ind [^>]*>`)
	transitionalIndAttr = regexp.MustCompile(`\sw:(left|right|leftChars|rightChars)=`)
	transitionalJc      = regexp.MustCompile(`<w:(jc|lvlJc|tab) [^>]*\bw:val="(left|right)"`)
	transitionalSides   = regexp.MustCompile(`(?s)<w:(tblBorders|tcBorders|tblCellMar|tcMar)>.*?</w:(?:tblBorders|tcBorders|tblCellMar|tcMar)>`)
	transitionalSide    = regexp.MustCompile(`<w:(left|right)\b`)
	transitionalOnOff   = regexp.MustCompile(`<w:[A-Za-z]+ [^>]*\bw:val="(on|off)"`)
	transitionalNS      = regexp.MustCompile(`xmlns:\w+="http://schemas\.openxmlformats\.org/(?:wordprocessingml/2006/main|officeDocument/2006/relationships|officeDocument/2006/math)"`)
	transitionalRelType = regexp.MustCompile(`Type="http://schemas\.openxmlformats\.org/officeDocument/2006/relationships/[^"]*"`)
)

// transitionalOnly lists, by kind, what part name's XML data holds of
// the Transitional vocabulary that a Strict document must not: the
// names and values above, the on and off forms of ST_OnOff (Strict's is
// xsd:boolean; Word's Strict files write 0 and 1), the Transitional
// WordprocessingML, relationships and math namespaces, and Transitional
// relationship types.
func transitionalOnly(name string, data []byte) []string {
	s := string(data)
	var out []string
	add := func(kind string, n int) {
		for range n {
			out = append(out, name+": "+kind)
		}
	}
	for _, ind := range transitionalInd.FindAllString(s, -1) {
		for _, m := range transitionalIndAttr.FindAllStringSubmatch(ind, -1) {
			add("w:ind w:"+m[1], 1)
		}
	}
	for _, m := range transitionalJc.FindAllStringSubmatch(s, -1) {
		add("w:"+m[1]+` w:val="`+m[2]+`"`, 1)
	}
	for _, m := range transitionalSides.FindAllStringSubmatch(s, -1) {
		for _, side := range transitionalSide.FindAllStringSubmatch(m[0], -1) {
			add("w:"+m[1]+"/w:"+side[1], 1)
		}
	}
	for _, m := range transitionalOnOff.FindAllStringSubmatch(s, -1) {
		add(`w:val="`+m[1]+`"`, 1)
	}
	add("transitional namespace", len(transitionalNS.FindAllString(s, -1)))
	add("transitional relationship type", len(transitionalRelType.FindAllString(s, -1)))
	return out
}

// packageTransitional is transitionalOnly over every XML part of the
// package at path, sorted.
func packageTransitional(t *testing.T, path string) []string {
	t.Helper()
	b, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
	if err != nil {
		t.Fatal(err)
	}
	return zipTransitional(t, b)
}

// zipTransitional is transitionalOnly over every XML part of package
// bytes b, sorted.
func zipTransitional(t *testing.T, b []byte) []string {
	t.Helper()
	var out []string
	for name, data := range zipEntries(t, b) {
		if strings.HasSuffix(name, ".xml") || strings.HasSuffix(name, ".rels") {
			out = append(out, transitionalOnly("/"+name, data)...)
		}
	}
	slices.Sort(out)
	return out
}

// strictBody holds the paragraphs the Strict tests edit: one with an
// indent and alignment in Strict form (w:start, w:end in universal
// measures, w:jc start), one plain, and one whose start margin is in
// character units (w:startChars, overriding w:start).
const strictBody = `<w:p w14:paraId="0000000A"><w:pPr><w:ind w:start="36pt" w:end="18pt"/><w:jc w:val="start"/></w:pPr><w:r><w:t>a</w:t></w:r></w:p>` +
	`<w:p w14:paraId="0000000B"><w:r><w:t>b</w:t></w:r></w:p>` +
	`<w:p w14:paraId="0000000D"><w:pPr><w:ind w:startChars="100" w:start="210"/></w:pPr><w:r><w:t>d</w:t></w:r></w:p>`

// TestStrictFormatParagraph: paragraph.format in a Strict document
// writes the margins as w:start and w:end and the alignment as start or
// end, never Transitional's w:left, w:right or left and right, a
// margin in place of its character units (w:startChars), a new margin
// as a universal measure in points and one held in twips in twips
// (model.FormatTwips); read shows the values set; in either mode
// (tracked, the change accepted).
func TestStrictFormatParagraph(t *testing.T) {
	src := strictDocx(t, strictBody)
	for _, mode := range []string{laws.Direct, laws.Track} {
		path := laws.Private(t, src)
		f := &ops.FormatParagraph{At: ops.ParagraphTargets{Items: []ops.ParagraphAddress{"0000000D"}}, IndentLeft: new(ops.SignedPoints(1000))}
		if r := commit(t, path, planOf(t, path, mode, f)); r.Outcome != Committed {
			t.Fatalf("%s chars: %s %+v", mode, r.Outcome, r.Diagnostic)
		}
		checkIndentWritten(t, mode+" chars", path, "0000000D", []string{`w:start="1000"`}, []string{"w:startChars=", "w:left="})
		for _, align := range []string{"left", "right"} {
			path := laws.Private(t, src)
			f := &ops.FormatParagraph{At: ops.ParagraphTargets{Items: []ops.ParagraphAddress{"0000000B"}},
				IndentLeft: new(ops.SignedPoints(1000)), IndentRight: new(ops.SignedPoints(200)), Alignment: new(align)}
			r := commit(t, path, planOf(t, path, mode, f))
			if r.Outcome != Committed {
				t.Fatalf("%s %s: %s %+v", mode, align, r.Outcome, r.Diagnostic)
			}
			if got := packageTransitional(t, path); len(got) != 0 {
				t.Errorf("%s %s: Strict output holds Transitional forms %v:\n%s", mode, align, got, bodyParagraph(mainXML(t, path), "0000000B"))
			}
			want := map[string]string{"left": "start", "right": "end"}[align]
			checkIndentWritten(t, mode+" "+align, path, "0000000B", []string{`w:start="50pt"`, `w:end="10pt"`, `<w:jc w:val="` + want + `"/>`}, nil)
			if mode == laws.Track {
				commit(t, path, planOf(t, path, laws.Direct, settle("all", "accept")))
			}
			_, els := paragraphElements(readMarkup(t, path))
			for _, d := range []string{"margin-left:50pt", "margin-right:10pt", "text-align:" + align} {
				if !strings.Contains(startTag(els["0000000B"]), d) {
					t.Errorf("%s %s: read shows %s, want %s in it", mode, align, startTag(els["0000000B"]), d)
				}
			}
		}
	}
}

// TestStrictIdentity: in a Strict document, read's markup of a
// paragraph sent back through paragraph.replace, and paragraph.format
// setting the indent and alignment it already has, write nothing.
func TestStrictIdentity(t *testing.T) {
	src := strictDocx(t, strictBody)
	_, els := paragraphElements(readMarkup(t, src))
	if tag := startTag(els["0000000A"]); !strings.Contains(tag, "margin-left:36pt") || !strings.Contains(tag, "margin-right:18pt") || !strings.Contains(tag, "text-align:left") {
		t.Errorf("read shows %s, want margin-left:36pt, margin-right:18pt and text-align:left", tag)
	}
	specs := map[string]ops.Spec{
		"replace": &ops.ReplaceParagraph{At: "0000000A", HTML: els["0000000A"]},
		"format": &ops.FormatParagraph{At: ops.ParagraphTargets{Items: []ops.ParagraphAddress{"0000000A"}},
			IndentLeft: new(ops.SignedPoints(720)), IndentRight: new(ops.SignedPoints(360)), Alignment: new("left")},
	}
	for name, spec := range specs {
		for _, mode := range []string{laws.Direct, laws.Track} {
			path := laws.Private(t, src)
			before, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
			if err != nil {
				t.Fatal(err)
			}
			r := commit(t, path, planOf(t, path, mode, spec))
			if r.Outcome != Committed {
				t.Fatalf("%s %s: %s %+v", name, mode, r.Outcome, r.Diagnostic)
			}
			after, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
			if err != nil {
				t.Fatal(err)
			}
			if !bytes.Equal(before, after) || len(r.Parts) != 0 {
				t.Errorf("%s %s: identity wrote %v:\n%s", name, mode, r.Parts, bodyParagraph(mainXML(t, path), "0000000A"))
			}
		}
	}
}

// TestStrictReplaceParagraph: paragraph.replace whose html changes the
// indents and alignment of a paragraph in a Strict document writes them
// in Strict form (names, and lengths as universal measures in points),
// and read shows the html's values.
func TestStrictReplaceParagraph(t *testing.T) {
	src := strictDocx(t, strictBody)
	for _, id := range []string{"0000000A", "0000000B"} {
		html := `<p id="` + id + `" style="margin-left:50pt;margin-right:10pt;text-indent:-5pt;text-align:right;">x</p>`
		for _, mode := range []string{laws.Direct, laws.Track} {
			path := laws.Private(t, src)
			r := commit(t, path, planOf(t, path, mode, &ops.ReplaceParagraph{At: ops.ParagraphAddress(id), HTML: html}))
			if r.Outcome != Committed {
				t.Fatalf("%s %s: %s %+v", id, mode, r.Outcome, r.Diagnostic)
			}
			if got := packageTransitional(t, path); len(got) != 0 {
				t.Errorf("%s %s: Strict output holds Transitional forms %v:\n%s", id, mode, got, bodyParagraph(mainXML(t, path), id))
			}
			checkIndentWritten(t, id+" "+mode, path, id, []string{`w:start="50pt"`, `w:end="10pt"`, `w:hanging="5pt"`, `<w:jc w:val="end"/>`}, nil)
			if mode == laws.Track {
				commit(t, path, planOf(t, path, laws.Direct, settle("all", "accept")))
			}
			_, els := paragraphElements(readMarkup(t, path))
			for _, d := range []string{"margin-left:50pt", "margin-right:10pt", "text-indent:-5pt", "text-align:right"} {
				if !strings.Contains(startTag(els[id]), d) {
					t.Errorf("%s %s: read shows %s, want %s in it", id, mode, startTag(els[id]), d)
				}
			}
		}
	}
}

// strictTableBody is strictBody followed by a one-cell table.
const strictTableBody = strictBody + `<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/></w:tblPr><w:tblGrid><w:gridCol w:w="2000"/></w:tblGrid>` +
	`<w:tr><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr><w:p w14:paraId="0000000C"><w:r><w:t>c</w:t></w:r></w:p></w:tc></w:tr></w:tbl>`

// strictCase is an operation on a Strict document and what its output
// must hold: in each of the parts named, each string.
type strictCase struct {
	name string
	spec ops.Spec
	has  map[string][]string
}

// strictCases are the operations whose writes differ between the
// conformance classes: the sides and alignments of tables and cells, a
// row's off, list levels' indents, and new parts (numbering, header,
// comments, footnotes, settings) and relationships (hyperlink), which
// take the Strict namespaces and relationship types.
func strictCases() []strictCase {
	one := ops.ParagraphTargets{Items: []ops.ParagraphAddress{"0000000B"}}
	border := &ops.TableBorder{Style: "single", Width: new(ops.Points(20))}
	pad := &ops.CellPadding{Left: new(ops.Points(100)), Right: new(ops.Points(60))}
	rels := "word/_rels/document.xml.rels"
	return []strictCase{
		{"table.format", &ops.FormatTable{At: "table:1", Format: ops.TableFormat{Alignment: new("right"), Padding: pad,
			Borders: &ops.TableBorders{Left: border, Right: border}}},
			map[string][]string{"word/document.xml": {`<w:jc w:val="end"/>`, `<w:start w:w="5pt" w:type="dxa"/>`, `<w:end w:w="3pt" w:type="dxa"/>`,
				`<w:start w:val="single" w:sz="8"/>`, `<w:end w:val="single" w:sz="8"/>`}}},
		{"cell.format", &ops.FormatCell{At: "table:1/row:1/cell:1", Format: ops.CellFormat{Padding: pad, Borders: &ops.TableBorders{Left: border}}},
			map[string][]string{"word/document.xml": {`<w:tcMar><w:start w:w="5pt" w:type="dxa"/><w:end w:w="3pt" w:type="dxa"/></w:tcMar>`, `<w:tcBorders><w:start w:val="single" w:sz="8"/></w:tcBorders>`}}},
		{"row.format", &ops.FormatRow{At: "table:1/row:1", Format: ops.RowFormat{RepeatingHeader: new(false)}},
			map[string][]string{"word/document.xml": {`<w:tblHeader w:val="0"/>`}}},
		{"list.set format", &ops.SetList{At: one.Items, Format: new("decimal")},
			map[string][]string{"word/numbering.xml": {`<w:numbering xmlns:w="` + model.NSStrictW + `"`},
				rels: {`Type="` + strictType(ctypes.RelNumbering) + `"`}}},
		{"list.set levels", &ops.SetList{At: one.Items, Levels: &[]ops.ListLevel{{Format: "decimal", Label: "%1.", IndentLeft: new(ops.SignedPoints(400)), IndentRight: new(ops.SignedPoints(200))}}},
			map[string][]string{"word/numbering.xml": {`<w:ind w:start="20pt" w:end="10pt"/>`}}},
		{"header.set", &ops.SetHeader{At: "section:1", HTML: "<p>Head</p>"},
			map[string][]string{"word/header1.xml": {`xmlns:w="` + model.NSStrictW + `"`, `xmlns:r="` + strictRels + `"`}, rels: {`Type="` + strictType(ctypes.RelHeader) + `"`}}},
		{"comment.add", &ops.CommentAdd{At: "0000000B", Text: "note"},
			map[string][]string{"word/comments.xml": {`xmlns:w="` + model.NSStrictW + `"`}, rels: {`Type="` + strictType(ctypes.RelComments) + `"`}}},
		{"paragraph.replace note and link", &ops.ReplaceParagraph{At: "0000000B", HTML: `b<footnote>Note</footnote> <a href="https://e.example/">link</a>`},
			map[string][]string{"word/footnotes.xml": {`xmlns:w="` + model.NSStrictW + `"`, `xmlns:r="` + strictRels + `"`},
				rels: {`Type="` + strictType(ctypes.RelFootnotes) + `"`, `Type="` + strictType(ctypes.RelHyperlink) + `"`}}},
		{"document.set_even_odd_headers", &ops.SetEvenAndOddHeaders{EvenAndOdd: true},
			map[string][]string{"word/settings.xml": {`xmlns:w="` + model.NSStrictW + `"`}, rels: {`Type="` + strictType(ctypes.RelSettings) + `"`}}},
	}
}

// TestStrictWrites: each operation of strictCases, applied to a Strict
// document in either mode its contract allows, writes nothing of the
// Transitional vocabulary (transitionalOnly) and what its case names.
func TestStrictWrites(t *testing.T) {
	src := strictDocx(t, strictTableBody)
	for _, c := range strictCases() {
		modes := []string{laws.Direct, laws.Track}
		if _, ok := c.spec.(*ops.SetEvenAndOddHeaders); ok {
			modes = modes[:1]
		}
		for _, mode := range modes {
			path := laws.Private(t, src)
			r := commit(t, path, planOf(t, path, mode, c.spec))
			if r.Outcome != Committed {
				t.Fatalf("%s %s: %s %+v", c.name, mode, r.Outcome, r.Diagnostic)
			}
			if got := packageTransitional(t, path); len(got) != 0 {
				t.Errorf("%s %s: Strict output holds Transitional forms %v", c.name, mode, got)
			}
			for part, want := range c.has {
				x := partXML(t, path, part)
				for _, w := range want {
					if !strings.Contains(x, w) {
						t.Errorf("%s %s: no %s in %s:\n%s", c.name, mode, w, part, x)
					}
				}
			}
		}
	}
}

// TestStrictTableRead: read shows a table's and a cell's sides and
// alignment in their Strict names (w:start, w:end, start and end) as
// their left and right, and the table.format and cell.format of
// strictCases read back as written.
func TestStrictTableRead(t *testing.T) {
	src := strictDocx(t, strictTableBody)
	path := laws.Private(t, src)
	cases := strictCases()
	commit(t, path, planOf(t, path, laws.Direct, cases[0].spec, cases[1].spec))
	m := readMarkup(t, path)
	table := regexp.MustCompile(`<table[^>]*>`).FindString(m)
	for _, d := range []string{"margin-left:auto;margin-right:0;", "padding-left:5pt;", "padding-right:3pt;", "border-left:1pt solid", "border-right:1pt solid"} {
		if !strings.Contains(table, d) {
			t.Errorf("read shows %s, want %s in it", table, d)
		}
	}
	cell := regexp.MustCompile(`<td[^>]*>`).FindString(m)
	for _, d := range []string{"padding-left:5pt;", "padding-right:3pt;", "border-left:1pt solid"} {
		if !strings.Contains(cell, d) {
			t.Errorf("read shows %s, want %s in it", cell, d)
		}
	}
}

// TestStartAlignmentTransitional: in a Transitional document an
// alignment held as start or end (the names Transitional shares with
// Strict) reads as left or right, and sending it back (paragraph.replace
// with read's markup, paragraph.format or table.format setting the
// alignment read shows) writes nothing.
func TestStartAlignmentTransitional(t *testing.T) {
	body := `<w:p w14:paraId="0000000A"><w:pPr><w:jc w:val="start"/></w:pPr><w:r><w:t>a</w:t></w:r></w:p>` +
		`<w:p w14:paraId="0000000B"><w:pPr><w:jc w:val="end"/></w:pPr><w:r><w:t>b</w:t></w:r></w:p>` +
		`<w:tbl><w:tblPr><w:jc w:val="end"/></w:tblPr><w:tblGrid><w:gridCol w:w="2000"/></w:tblGrid>` +
		`<w:tr><w:tc><w:p w14:paraId="0000000C"><w:r><w:t>c</w:t></w:r></w:p></w:tc></w:tr></w:tbl>`
	src := runPropsDocx(t, body, indentStyles)
	m := readMarkup(t, src)
	_, els := paragraphElements(m)
	for id, want := range map[string]string{"0000000A": "text-align:left", "0000000B": "text-align:right"} {
		if !strings.Contains(startTag(els[id]), want) {
			t.Errorf("read shows %s, want %s in it", startTag(els[id]), want)
		}
	}
	if table := regexp.MustCompile(`<table[^>]*>`).FindString(m); !strings.Contains(table, "margin-left:auto;margin-right:0;") {
		t.Errorf("read shows %s, want the table aligned right", table)
	}
	specs := map[string]ops.Spec{
		"replace": &ops.ReplaceParagraph{At: "0000000A", HTML: els["0000000A"]},
		"format":  &ops.FormatParagraph{At: ops.ParagraphTargets{Items: []ops.ParagraphAddress{"0000000B"}}, Alignment: new("right")},
		"table":   &ops.FormatTable{At: "table:1", Format: ops.TableFormat{Alignment: new("right")}},
	}
	for name, spec := range specs {
		for _, mode := range []string{laws.Direct, laws.Track} {
			path := laws.Private(t, src)
			before, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
			if err != nil {
				t.Fatal(err)
			}
			r := commit(t, path, planOf(t, path, mode, spec))
			if r.Outcome != Committed {
				t.Fatalf("%s %s: %s %+v", name, mode, r.Outcome, r.Diagnostic)
			}
			after, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
			if err != nil {
				t.Fatal(err)
			}
			if !bytes.Equal(before, after) || len(r.Parts) != 0 {
				t.Errorf("%s %s: identity wrote %v:\n%s", name, mode, r.Parts, mainXML(t, path))
			}
		}
	}
}

// strictOutcome counts what the Strict corpus sweep did in one file:
// plans committed and refused by operation, and the Transitional forms
// (transitionalOnly kinds) the input held and the outputs added.
type strictOutcome struct {
	Strict              bool
	Applied, Refused    map[string]int
	InputKinds, NewKind map[string]int
}

// strictSweepSpecs are the plans TestStrictCorpus applies to paragraph
// id, whose read markup is el: paragraph.format setting both margins
// and each alignment, and paragraph.replace with read's markup changed
// to new margins and alignment (and sent back unchanged, which must
// write nothing).
func strictSweepSpecs(id, el string) map[string]ops.Spec {
	at := ops.ParagraphTargets{Items: []ops.ParagraphAddress{ops.ParagraphAddress(id)}}
	changed := withIndent(withIndent(withIndent(el, "margin-left", "30pt"), "margin-right", "12pt"), "text-align", "right")
	out := map[string]ops.Spec{
		"identity": &ops.ReplaceParagraph{At: ops.ParagraphAddress(id), HTML: el},
		"replace":  &ops.ReplaceParagraph{At: ops.ParagraphAddress(id), HTML: changed},
	}
	for _, a := range []string{"left", "center", "right", "justify"} {
		out["format "+a] = &ops.FormatParagraph{At: at, IndentLeft: new(ops.SignedPoints(600)), IndentRight: new(ops.SignedPoints(240)), Alignment: new(a)}
	}
	return out
}

// TestStrictCorpus applies strictSweepSpecs to every body paragraph of
// every Strict document of DOCX_CORPUS (main part in the Strict
// namespace), in direct mode: no output holds a Transitional form
// (transitionalOnly) of a kind its input lacked, and read's markup sent
// back writes nothing. It logs the counts. The Strict schema itself is
// checked by the conformance gate (tools/conformance, with the cache
// make ooxml-strict-schema fills), not here.
func TestStrictCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	paths := scanCorpus(t, "strict", dir, func(b []byte) bool {
		d, err := model.OpenDocument(b)
		return err == nil && d.IsStrict()
	})
	results := corpustest.Run(t, inputFiles(t, paths), func(t *testing.T, f corpustest.File, o *strictOutcome) {
		o.Applied, o.Refused, o.InputKinds, o.NewKind = map[string]int{}, map[string]int{}, map[string]int{}, map[string]int{}
		b, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		o.Strict = true
		in := map[string]bool{}
		for _, k := range zipTransitional(t, b) {
			in[k] = true
			o.InputKinds[k]++
		}
		sum := sha256.Sum256(b)
		base := ops.SourceHash("sha256:" + hex.EncodeToString(sum[:]))
		ids, els := paragraphElements(readMarkup(t, f.Path))
		for _, id := range ids {
			specs := strictSweepSpecs(id, els[id])
			for _, name := range slices.Sorted(maps.Keys(specs)) {
				p, d := ops.NewPlan(base, "Ann", ops.ChangeMode("direct"), specs[name])
				if d != nil {
					o.Refused[name+" plan "+d.Code]++
					continue
				}
				r, err := Run(f.Path, p, Options{View: viewOpt})
				if err != nil {
					t.Fatalf("%s %s: %v", id, name, err)
				}
				if r.Outcome == Rejected {
					o.Refused[name+" "+r.Diagnostic.Code+" "+r.Diagnostic.Path]++
					continue
				}
				o.Applied[name]++
				if name == "identity" && len(r.Parts) != 0 {
					t.Errorf("%s: read's markup sent back wrote %v", id, r.Parts)
				}
				if r.Snapshot == nil {
					continue
				}
				for _, k := range zipTransitional(t, r.Snapshot) {
					if !in[k] {
						o.NewKind[k]++
						t.Errorf("%s %s: output holds %s, which the input does not", id, name, k)
					}
				}
			}
		}
	})
	files := 0
	applied, refused, inKinds := map[string]int{}, map[string]int{}, map[string]int{}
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
		for k, n := range r.Value.InputKinds {
			inKinds[k] += n
		}
	}
	t.Logf("%d Strict files", files)
	for _, k := range slices.Sorted(maps.Keys(applied)) {
		t.Logf("  applied %5d %s", applied[k], k)
	}
	for _, k := range slices.Sorted(maps.Keys(refused)) {
		t.Logf("  refused %5d %s", refused[k], k)
	}
	for _, k := range slices.Sorted(maps.Keys(inKinds)) {
		t.Logf("  input holds %5d %s", inKinds[k], k)
	}
	if files == 0 && !corpustest.Sharded() {
		t.Error("no Strict document in DOCX_CORPUS")
	}
}
