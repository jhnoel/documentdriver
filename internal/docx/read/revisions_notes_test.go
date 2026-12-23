package read

import (
	"fmt"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// noteEntry is one listed revision of a footnote or endnote, by the
// keys T37's rows give.
type noteEntry struct {
	id, kind, author, part string
	index                  int
	locator, text, para    string
}

// listedRevisions reads b's revisions and returns the listed entries.
func listedRevisions(t *testing.T, b []byte) []Object {
	t.Helper()
	r, err := Read(b, "revisions", "", Options{Equation: math.OMMLToLaTeX})
	if err != nil {
		t.Fatal(err)
	}
	var out []Object
	for _, e := range r.Value["revisions"].([]any) {
		out = append(out, e.(Object))
	}
	return out
}

// asNoteEntry returns e by noteEntry's keys; para is "-" when e has no
// paragraph key.
func asNoteEntry(e Object) noteEntry {
	s := func(k string) string { v, _ := e[k].(string); return v }
	para := "-"
	if v, ok := e["paragraph"].(string); ok {
		para = v
	}
	idx, _ := e["paragraph_index"].(int)
	return noteEntry{s("id"), s("kind"), s("author"), s("part"), idx, s("locator"), s("text"), para}
}

// storedDate returns the w:date of the first revision element with id
// in part of b.
func storedDate(t *testing.T, b []byte, part, id string) string {
	t.Helper()
	d, err := model.OpenDocument(b)
	if err != nil {
		t.Fatal(err)
	}
	x, ok := d.Pkg.Part(part)
	if !ok || x.Root() == nil {
		t.Fatalf("no part %s", part)
	}
	date := ""
	x.Root().Walk(func(n *tree.Node) bool {
		if date == "" && model.IsElement(n) && model.AttrOr(n, "id") == id {
			if _, ok := revisionKind(n); ok {
				date = model.AttrOr(n, "date")
			}
		}
		return date == ""
	})
	return date
}

// TestNoteRevisionsListedCorpus (T37 rows L-a, L-b, L-c, DOCX_CORPUS):
// the three corpus documents whose notes hold revisions list them after
// the body's, with the notes part, the part-local paragraph_index and
// locator, the stored date, and paragraph: the note paragraph's own
// address, else that of the body paragraph holding the note's reference.
// The body entries are unchanged (their count; listcheck.sh compares the
// bytes).
func TestNoteRevisionsListedCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	const fn, en = "word/footnotes.xml", "word/endnotes.xml"
	for _, row := range []struct {
		file string
		body int
		want []noteEntry
	}{
		{"ooxmlexport/tdf141660.docx", 3, []noteEntry{
			{"revision:5", "del", "AP", fn, 5, "p5:0-6", "￼ Aug.", "64DE79F8"},
			{"revision:4", "del", "AP", fn, 5, "p5:6-6", "", "64DE79F8"},
		}},
		{"ooxmlexport/tdf121784.docx", 2, []noteEntry{
			{"revision:2", "ins", "User2 ", fn, 3, "p3:0-1", "￼", "692ABC33"},
			{"revision:3", "ins", "User2 ", fn, 3, "p3:1-10", "\tfootnote", "692ABC33"},
			{"revision:4", "ins", "User2 ", en, 3, "p3:0-1", "￼", "687FCC21"},
			{"revision:5", "ins", "User2 ", en, 3, "p3:1-9", "\tendnote", "687FCC21"},
		}},
		{"ooxmlexport/tdf107969.docx", 0, []noteEntry{
			{"revision:2", "del", "Ooker", fn, 3, "p3:2-12", " Tham khảo", "6600DD8B"},
			{"revision:3", "del", "Ooker", fn, 3, "p3:14-20", "momen ", "6600DD8B"},
			{"revision:4", "ins", "Ooker", fn, 3, "p3:20-26", "Momen ", "6600DD8B"},
			{"revision:1", "del", "Ooker", fn, 3, "p3:62-62", "", "6600DD8B"},
			{"revision:5", "del", "Ooker", fn, 4, "p4:0-0", "", "4A3FFF94"},
			{"revision:6", "del", "Ooker", fn, 5, "p5:0-1", "￼", "143CA1B1"},
		}},
	} {
		t.Run(row.file, func(t *testing.T) {
			b, err := os.ReadFile(filepath.Join(dir, row.file)) //nolint:gosec // G304: a corpus file the test names
			if err != nil {
				t.Fatal(err)
			}
			list := listedRevisions(t, b)
			if len(list) != row.body+len(row.want) {
				t.Fatalf("%d entries, want %d body + %d note:\n%v", len(list), row.body, len(row.want), list)
			}
			for i, e := range list[:row.body] {
				if _, ok := e["part"]; ok {
					t.Errorf("body entry %d has a part: %v", i, e)
				}
				if _, ok := e["paragraph"]; ok {
					t.Errorf("body entry %d has a paragraph: %v", i, e)
				}
			}
			for i, e := range list[row.body:] {
				got := asNoteEntry(e)
				if got != row.want[i] {
					t.Errorf("note entry %d = %+v, want %+v", i, got, row.want[i])
				}
				id := strings.TrimPrefix(got.id, "revision:")
				if date, want := e["date"], storedDate(t, b, got.part, id); date != want || want == "" {
					t.Errorf("note entry %d date %v, want the stored %q", i, date, want)
				}
			}
		})
	}
}

// collidingNotesDocx is a document whose note revisions repeat ids other
// stories hold (ruling B46): the body holds w:ins 1, the header
// w:del 9; footnote 1 holds w:ins 1 and w:ins 20; footnote 2 a deleted
// paragraph mark 9 and a w:rPrChange 20; footnote 3, which nothing
// references, w:ins 30; footnote 4 (its paragraph addressed 0000F004)
// w:ins 30 and w:ins 41; endnote 1 w:del 41 and w:del 50.
func collidingNotesDocx(t *testing.T) []byte {
	t.Helper()
	const date = ` w:author="A" w:date="2020-01-01T00:00:00Z"`
	run := func(text string) string { return `<w:r><w:t xml:space="preserve">` + text + `</w:t></w:r>` }
	delRun := func(text string) string { return `<w:r><w:delText xml:space="preserve">` + text + `</w:delText></w:r>` }
	rev := func(tag, id, r string) string {
		return `<w:` + tag + ` w:id="` + id + `"` + date + `>` + r + `</w:` + tag + `>`
	}
	note := func(tag, id, body string) string {
		return `<w:` + tag + ` w:id="` + id + `">` + body + `</w:` + tag + `>`
	}
	ref := func(tag, id string) string { return `<w:r><w:` + tag + `Reference w:id="` + id + `"/></w:r>` }
	rel := func(id, kind, target string) string {
		return `<Relationship Id="` + id + `" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/` + kind + `" Target="` + target + `"/>`
	}
	ns := ` xmlns:w="` + nsW + `" xmlns:w14="` + nsW14 + `"`
	sep := func(tag string) string {
		return `<w:` + tag + ` w:type="separator" w:id="-1"><w:p><w:r><w:separator/></w:r></w:p></w:` + tag + `>`
	}
	return buildDocx(t,
		part{"word/document.xml", docHead + `<w:p w14:paraId="0000B001">` + rev("ins", "1", run("Body")) +
			ref("footnote", "1") + ref("footnote", "2") + ref("footnote", "4") + ref("endnote", "1") + `</w:p>` +
			`<w:sectPr><w:headerReference w:type="default" r:id="r3"/></w:sectPr>` + docTail},
		part{"word/_rels/document.xml.rels", `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` +
			rel("r1", "footnotes", "footnotes.xml") + rel("r2", "endnotes", "endnotes.xml") + rel("r3", "header", "header1.xml") + `</Relationships>`},
		part{"word/header1.xml", `<w:hdr` + ns + `><w:p>` + rev("del", "9", delRun("Head")) + `</w:p></w:hdr>`},
		part{"word/footnotes.xml", `<w:footnotes` + ns + `>` + sep("footnote") +
			note("footnote", "1", `<w:p><w:r><w:footnoteRef/></w:r>`+rev("ins", "1", run(" One"))+rev("ins", "20", run(" Twenty"))+`</w:p>`) +
			note("footnote", "2", `<w:p><w:pPr><w:rPr><w:del w:id="9"`+date+`/></w:rPr></w:pPr><w:r><w:footnoteRef/></w:r>`+
				`<w:r><w:rPr><w:b/><w:rPrChange w:id="20"`+date+`><w:rPr/></w:rPrChange></w:rPr><w:t xml:space="preserve"> Bold</w:t></w:r></w:p>`+
				`<w:p>`+run("Next")+`</w:p>`) +
			note("footnote", "3", `<w:p><w:r><w:footnoteRef/></w:r>`+rev("ins", "30", run(" Unshown"))+`</w:p>`) +
			note("footnote", "4", `<w:p w14:paraId="0000F004"><w:r><w:footnoteRef/></w:r>`+rev("ins", "30", run(" Thirty"))+
				rev("ins", "41", run(" FortyOne"))+`</w:p>`) +
			`</w:footnotes>`},
		part{"word/endnotes.xml", `<w:endnotes` + ns + `>` + sep("endnote") +
			note("endnote", "1", `<w:p><w:r><w:endnoteRef/></w:r>`+rev("del", "41", delRun(" Gone"))+rev("del", "50", delRun(" Fifty"))+`</w:p>`) +
			`</w:endnotes>`},
	)
}

// TestNoteRevisionsListedFixture (T37 C2, ruling B46): the list shows
// the body's and the header's revisions, then the revisions of the notes
// read shows, footnotes then endnotes; a note nothing references is not
// listed and does not count; a revision whose id an earlier entry holds
// is listed as revision:N~k, k counting the entries with that id.
func TestNoteRevisionsListedFixture(t *testing.T) {
	list := listedRevisions(t, collidingNotesDocx(t))
	var got []string
	for _, e := range list {
		n := asNoteEntry(e)
		got = append(got, fmt.Sprintf("%s %s %s %d %s %q %s", n.id, n.kind, n.part, n.index, n.locator, n.text, n.para))
	}
	want := []string{
		`revision:1 ins  1 p1:0-4 "Body" -`,
		`revision:9 del word/header1.xml 1 p1:0-4 "Head" -`,
		`revision:1~2 ins word/footnotes.xml 2 p2:1-5 " One" 0000B001`,
		`revision:20 ins word/footnotes.xml 2 p2:5-12 " Twenty" 0000B001`,
		`revision:9~2 del word/footnotes.xml 3 p3:6-6 "" 0000B001`,
		`revision:20~2 rPrChange word/footnotes.xml 3 p3:0-0 "" 0000B001`,
		`revision:30 ins word/footnotes.xml 6 p6:1-8 " Thirty" 0000F004`,
		`revision:41 ins word/footnotes.xml 6 p6:8-17 " FortyOne" 0000F004`,
		`revision:41~2 del word/endnotes.xml 2 p2:1-6 " Gone" 0000B001`,
		`revision:50 del word/endnotes.xml 2 p2:6-12 " Fifty" 0000B001`,
	}
	if !slices.Equal(got, want) {
		t.Errorf("revisions\n%s\nwant\n%s", strings.Join(got, "\n"), strings.Join(want, "\n"))
	}
}

// TestNoteRevisionsNoRender (T37 C2): a document whose notes hold no
// revision lists its revisions without rendering, so reading them needs
// no equation converter even when the document has equations.
func TestNoteRevisionsNoRender(t *testing.T) {
	b := buildDocx(t,
		part{"word/document.xml", docHead + `<w:p w14:paraId="0000B001"><w:ins w:id="1" w:author="A"><w:r><w:t>x</w:t></w:r></w:ins>` +
			`<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>y</m:t></m:r></m:oMath>` +
			`<w:r><w:footnoteReference w:id="1"/></w:r></w:p>` + docTail},
		part{"word/_rels/document.xml.rels", `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` +
			`<Relationship Id="r1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes" Target="footnotes.xml"/></Relationships>`},
		part{"word/footnotes.xml", `<w:footnotes xmlns:w="` + nsW + `"><w:footnote w:id="1"><w:p><w:r><w:t>plain</w:t></w:r></w:p></w:footnote></w:footnotes>`},
	)
	r, err := Read(b, "revisions", "", Options{})
	if err != nil {
		t.Fatalf("read --kind revisions without a converter: %v", err)
	}
	if got := encodeResult(t, r); !strings.Contains(got, `"id":"revision:1"`) || strings.Contains(got, `"part"`) {
		t.Errorf("revisions: %s", got)
	}
}

// TestRepeatedRevisionIDsListed (ruling B46): with no note revisions (no
// render), a body id held by three revisions and a header revision with
// the same id are listed as revision:5, revision:5~2, revision:5~3, then
// the header's revision:5~4; ids that do not repeat are listed as stored.
func TestRepeatedRevisionIDsListed(t *testing.T) {
	ins := func(id, text string) string {
		return `<w:ins w:id="` + id + `" w:author="A"><w:r><w:t>` + text + `</w:t></w:r></w:ins>`
	}
	b := buildDocx(t,
		part{"word/document.xml", docHead + `<w:p w14:paraId="0000B001">` + ins("5", "a") + ins("5", "b") + ins("6", "c") + `</w:p>` +
			`<w:p w14:paraId="0000B002">` + ins("5", "d") + `</w:p>` +
			`<w:sectPr><w:headerReference w:type="default" r:id="r3"/></w:sectPr>` + docTail},
		part{"word/_rels/document.xml.rels", `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` +
			`<Relationship Id="r3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/header" Target="header1.xml"/></Relationships>`},
		part{"word/header1.xml", `<w:hdr xmlns:w="` + nsW + `"><w:p>` + ins("5", "h") + `</w:p></w:hdr>`},
	)
	var got []string
	for _, e := range listedRevisions(t, b) {
		n := asNoteEntry(e)
		got = append(got, n.id+" "+n.text+" "+n.part)
	}
	want := []string{"revision:5 a ", "revision:5~2 b ", "revision:6 c ", "revision:5~3 d ", "revision:5~4 h word/header1.xml"}
	if !slices.Equal(got, want) {
		t.Errorf("revisions %q, want %q", got, want)
	}
}

// TestStructureRevisionsListed: the listing holds every change of a
// table, row, cell and section, both of a row inserted and deleted, each
// with its author and the address of what it changed; a row in a
// content control has none.
func TestStructureRevisionsListed(t *testing.T) {
	b := buildDocx(t, part{"word/document.xml", docHead +
		`<w:p w14:paraId="0A000001"><w:r><w:t>one</w:t></w:r></w:p><w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/><w:jc w:val="center"/><w:tblPrChange w:id="1" w:author="Ann"><w:tblPr><w:tblW w:w="0" w:type="auto"/></w:tblPr></w:tblPrChange></w:tblPr>` +
		`<w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/><w:tblGridChange w:id="2"><w:tblGrid><w:gridCol w:w="1500"/><w:gridCol w:w="1500"/></w:tblGrid></w:tblGridChange></w:tblGrid>` +
		`<w:tr><w:trPr><w:tblHeader/><w:trPrChange w:id="3" w:author="Ann"><w:trPr/></w:trPrChange></w:trPr><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/><w:shd w:val="clear" w:color="auto" w:fill="FF0000"/><w:tcPrChange w:id="4" w:author="Ann"><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr></w:tcPrChange></w:tcPr><w:p><w:r><w:t>a1</w:t></w:r></w:p></w:tc><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/><w:cellIns w:id="5" w:author="Bob"/></w:tcPr><w:p><w:r><w:t>b1</w:t></w:r></w:p></w:tc></w:tr>` +
		`<w:tr><w:trPr><w:ins w:id="6" w:author="Ann"/><w:del w:id="7" w:author="Bob"/></w:trPr><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>a2</w:t></w:r></w:p></w:tc><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>b2</w:t></w:r></w:p></w:tc></w:tr>` +
		`<w:tr><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/><w:cellMerge w:id="8" w:author="Ann" w:vMerge="rest"/></w:tcPr><w:p><w:r><w:t>a3</w:t></w:r></w:p></w:tc><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/><w:cellDel w:id="9" w:author="Ann"/></w:tcPr><w:p><w:r><w:t>b3</w:t></w:r></w:p></w:tc></w:tr>` +
		`<w:tr><w:tblPrEx><w:jc w:val="right"/><w:tblPrExChange w:id="10" w:author="Ann"><w:tblPrEx/></w:tblPrExChange></w:tblPrEx><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/><w:cellMerge w:id="11" w:author="Ann" w:vMerge="cont"/></w:tcPr><w:p><w:r><w:t>a4</w:t></w:r></w:p></w:tc><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>b4</w:t></w:r></w:p></w:tc></w:tr><w:sdt><w:sdtContent>` +
		`<w:tr><w:trPr><w:ins w:id="14" w:author="Cy"/></w:trPr><w:tc><w:p/></w:tc></w:tr></w:sdtContent></w:sdt></w:tbl>` +
		`<w:p w14:paraId="0A000002"><w:pPr><w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="700" w:header="720" w:footer="720" w:gutter="0"/><w:sectPrChange w:id="12" w:author="Ann"><w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr></w:sectPrChange></w:sectPr></w:pPr><w:r><w:t>two</w:t></w:r></w:p>` +
		`<w:p w14:paraId="0A000003"><w:r><w:t>three</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="800" w:header="720" w:footer="720" w:gutter="0"/><w:sectPrChange w:id="13" w:author="Ann"><w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr></w:sectPrChange></w:sectPr>` + docTail})
	var got []string
	for _, e := range listedRevisions(t, b) {
		f := func(key string) string { s, _ := e[key].(string); return s }
		got = append(got, strings.Join([]string{f("id"), f("kind"), f("author"), f("locator"), f("at")}, " "))
	}
	want := []string{
		"revision:12 sectPrChange Ann p11:0-0 section:0A000002",
		"revision:6 ins Ann row table:1/row:2",
		"revision:7 del Bob row table:1/row:2",
		"revision:14 ins Cy row ",
		"revision:1 tblPrChange Ann table table:1",
		"revision:2 tblGridChange  table table:1",
		"revision:3 trPrChange Ann row table:1/row:1",
		"revision:4 tcPrChange Ann cell table:1/row:1/cell:1",
		"revision:5 cellIns Bob cell table:1/row:1/cell:2",
		"revision:8 cellMerge Ann cell table:1/row:3/cell:1",
		"revision:9 cellDel Ann cell table:1/row:3/cell:2",
		"revision:10 tblPrExChange Ann row table:1/row:4",
		"revision:11 cellMerge Ann cell table:1/row:4/cell:1",
		"revision:13 sectPrChange Ann section section:final",
	}
	if !slices.Equal(got, want) {
		t.Errorf("revisions\n%s\nwant\n%s", strings.Join(got, "\n"), strings.Join(want, "\n"))
	}
}
