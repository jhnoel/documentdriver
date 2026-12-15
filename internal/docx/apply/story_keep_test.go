package apply

import (
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/create"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// storyKeepEnd is the last paragraph of every storyKeepDocx header: the
// one a change elsewhere leaves as it is.
const storyKeepEnd = `<w:p><w:r><w:t>end</w:t></w:r></w:p>`

// storyKeepDocx writes a package whose main document's paragraphs have
// no paraIds and whose default header holds paragraph first and then
// storyKeepEnd, and returns its path.
func storyKeepDocx(t *testing.T, first string) string {
	t.Helper()
	const decl = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>`
	b, err := opc.BuildZip(
		opc.ZipMember{Name: "[Content_Types].xml", Body: decl + `<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">` +
			`<Default Extension="rels" ContentType="` + ctypes.CTPackageRelationships + `"/>` +
			`<Default Extension="xml" ContentType="application/xml"/>` +
			`<Override PartName="/word/document.xml" ContentType="` + ctypes.CTWordprocessingmlDocumentMain + `"/>` +
			`<Override PartName="/word/header1.xml" ContentType="` + ctypes.CTWordprocessingmlHeader + `"/></Types>`},
		opc.ZipMember{Name: "_rels/.rels", Body: decl + `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` +
			`<Relationship Id="rId1" Type="` + ctypes.RelOfficeDocument + `" Target="word/document.xml"/></Relationships>`},
		opc.ZipMember{Name: "word/_rels/document.xml.rels", Body: decl + `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` +
			`<Relationship Id="rId1" Type="` + ctypes.RelHeader + `" Target="header1.xml"/></Relationships>`},
		opc.ZipMember{Name: "word/document.xml", Body: decl + `<w:document` + nsDecl + ` xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><w:body>` +
			`<w:p><w:r><w:t>one</w:t></w:r></w:p><w:p><w:r><w:t>two</w:t></w:r></w:p>` +
			`<w:sectPr><w:headerReference w:type="default" r:id="rId1"/></w:sectPr></w:body></w:document>`},
		opc.ZipMember{Name: "word/header1.xml", Body: decl + `<w:hdr` + nsDecl + `>` + first + storyKeepEnd + `</w:hdr>`},
	)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "keep.docx")
	if err := os.WriteFile(path, b, 0o600); err != nil {
		t.Fatal(err)
	}
	return path
}

// storyKeepRows are the stored properties header.set's rebuild lost on
// the corpus (T25): each a first header paragraph, a word of read's
// markup to change (from, to; "" changes storyKeepEnd's word instead),
// and what the header must still hold after that change.
var storyKeepRows = []struct {
	name, first, from, to string
	keep                  []string
	// directOnly: a tracked change is refused (a guard of header.set:
	// a content control), though read's markup sent back is a no-op in
	// both modes. A kept placeholder in a story that pairs paragraph by
	// paragraph is no longer refused tracked (lead ruling on R9, B40).
	directOnly bool
}{
	{name: "empty paragraph's mark run properties (rhbz988516)",
		first: `<w:p><w:pPr><w:jc w:val="right"/><w:rPr><w:b/><w:sz w:val="20"/></w:rPr></w:pPr></w:p>`,
		keep:  []string{`<w:p><w:pPr><w:jc w:val="right"/><w:rPr><w:b/><w:sz w:val="20"/></w:rPr></w:pPr></w:p>`}},
	{name: "paragraph mark run properties",
		first: `<w:p><w:pPr><w:rPr><w:b/><w:sz w:val="20"/></w:rPr></w:pPr><w:r><w:t>alpha beta</w:t></w:r></w:p>`,
		from:  "beta", to: "gamma",
		keep: []string{`<w:pPr><w:rPr><w:b/><w:sz w:val="20"/></w:rPr></w:pPr>`}},
	{name: "runs and w:lang (tdf135164)",
		first: `<w:p><w:r><w:rPr><w:lang w:val="en-GB"/></w:rPr><w:t>N</w:t></w:r><w:r><w:rPr><w:lang w:val="en-GB"/></w:rPr><w:t>umbering</w:t></w:r>` +
			`<w:r><w:rPr><w:lang w:val="en-GB"/></w:rPr><w:t xml:space="preserve"> by default</w:t></w:r></w:p>`,
		from: "default", to: "design",
		keep: []string{`<w:r><w:rPr><w:lang w:val="en-GB"/></w:rPr><w:t>N</w:t></w:r><w:r><w:rPr><w:lang w:val="en-GB"/></w:rPr><w:t>umbering</w:t></w:r>`}},
	{name: "w:pBdr and theme fonts (tdf166510)",
		first: `<w:p><w:pPr><w:pBdr><w:bottom w:val="single" w:sz="4" w:space="1" w:color="auto"/></w:pBdr></w:pPr>` +
			`<w:r><w:rPr><w:rFonts w:asciiTheme="majorHAnsi" w:hAnsiTheme="majorHAnsi"/></w:rPr><w:t>Header text</w:t></w:r></w:p>`,
		from: "text", to: "line",
		keep: []string{`<w:pBdr><w:bottom w:val="single" w:sz="4" w:space="1" w:color="auto"/></w:pBdr>`, `w:asciiTheme="majorHAnsi" w:hAnsiTheme="majorHAnsi"`}},
	{name: "w:bidi and w:start (tdf79738)",
		first: `<w:p><w:pPr><w:bidi w:val="0"/><w:ind w:start="0" w:hanging="0"/></w:pPr><w:r><w:t>footer line</w:t></w:r></w:p>`,
		from:  "line", to: "row",
		keep: []string{`<w:pPr><w:bidi w:val="0"/><w:ind w:start="0" w:hanging="0"/></w:pPr>`}},
	{name: "a page number field kept (rhbz988516 footer)",
		first: `<w:p><w:r><w:rPr><w:snapToGrid w:val="0"/></w:rPr><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> PAGE </w:instrText></w:r>` +
			`<w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>1</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r><w:r><w:t xml:space="preserve"> of pages</w:t></w:r></w:p>`,
		from: "pages", to: "sheets",
		keep: []string{`<w:r><w:rPr><w:snapToGrid w:val="0"/></w:rPr><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> PAGE </w:instrText></w:r>`}},
	{name: "a page number gallery's content control (tdf92472, FDO76312)",
		first: `<w:sdt><w:sdtPr><w:docPartObj><w:docPartGallery w:val="Page Numbers (Bottom of Page)"/><w:docPartUnique/></w:docPartObj></w:sdtPr><w:sdtContent>` +
			`<w:sdt><w:sdtPr><w:docPartObj><w:docPartGallery w:val="Page Numbers (Top of Page)"/></w:docPartObj></w:sdtPr><w:sdtContent>` +
			`<w:p><w:pPr><w:jc w:val="right"/></w:pPr><w:r><w:t>page one</w:t></w:r></w:p></w:sdtContent></w:sdt></w:sdtContent></w:sdt>`,
		from: "one", to: "two", directOnly: true,
		keep: []string{`<w:docPartGallery w:val="Page Numbers (Bottom of Page)"/>`, `<w:docPartGallery w:val="Page Numbers (Top of Page)"/>`, `<w:pPr><w:jc w:val="right"/></w:pPr>`}},
	// R4: read addresses a header paragraph with a stored w14:paraId, so
	// its field shows as 1A2B3C4D/opaque:1; header.set takes that back.
	{name: "a field in a paragraph with a paraId (floattable-anchorpos)",
		first: `<w:p w14:paraId="1A2B3C4D"><w:r><w:t xml:space="preserve">Page </w:t></w:r><w:fldSimple w:instr=" PAGE "><w:r><w:t>1</w:t></w:r></w:fldSimple></w:p>`,
		from:  "Page", to: "Sheet",
		keep: []string{`<w:p w14:paraId="1A2B3C4D">`, `<w:fldSimple w:instr=" PAGE "><w:r><w:t>1</w:t></w:r></w:fldSimple>`}},
	// R4: a field in a text box's paragraph is inside the drawing read
	// shows as opaque:1; read shows no address of its own (opaque:2), and
	// header.set does not ask for one.
	{name: "a field in a text box (tdf102466)",
		first: `<w:p><w:r><w:pict xmlns:v="urn:schemas-microsoft-com:vml"><v:shape><v:textbox><w:txbxContent>` +
			`<w:p><w:fldSimple w:instr=" PAGE "><w:r><w:t>1</w:t></w:r></w:fldSimple></w:p></w:txbxContent></v:textbox></v:shape></w:pict></w:r></w:p>`,
		keep: []string{`<w:fldSimple w:instr=" PAGE "><w:r><w:t>1</w:t></w:r></w:fldSimple></w:p></w:txbxContent>`}},
	// A field split across a text box's paragraphs is inside the drawing
	// read shows as one placeholder: it keeps the header's paragraphs
	// paired (tdf167527).
	{name: "a field split across a text box's paragraphs (tdf167527)",
		first: `<w:p><w:r><w:pict xmlns:v="urn:schemas-microsoft-com:vml"><v:shape><v:textbox><w:txbxContent>` +
			`<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> PAGE </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>1</w:t></w:r></w:p>` +
			`<w:p><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p></w:txbxContent></v:textbox></v:shape></w:pict></w:r></w:p>`,
		keep: []string{`<w:p><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p></w:txbxContent>`}},
}

// paraIDAttr matches a stored paragraph id attribute.
var paraIDAttr = regexp.MustCompile(` w14:paraId="[0-9A-F]{8}"`)

// unpropertiedRun matches a run with no run properties.
var unpropertiedRun = regexp.MustCompile(`<w:r>\s*<w:t`)

// TestStoryKeepSentBack (R2, R4, B10, B21): header.set with read's own
// markup of a header writes nothing in either mode, the main document
// included; a word changed in it writes the header (and the main
// document's paragraph ids alone), keeps every
// property read does not show (the rows the corpus lost), and leaves the
// header's other paragraph as it was. Read after the direct write shows
// the markup sent.
func TestStoryKeepSentBack(t *testing.T) {
	for _, row := range storyKeepRows {
		in := storyKeepDocx(t, row.first)
		header := storyMarkups(t, in)[1]["header default"]
		if header == "" {
			t.Fatalf("%s: read shows no default header", row.name)
		}
		edited := strings.Replace(header, ">end<", ">fin<", 1)
		if row.from != "" {
			edited = strings.Replace(header, row.from, row.to, 1)
		}
		if edited == header {
			t.Fatalf("%s: %q is not in read's markup:\n%s", row.name, row.from, header)
		}
		for _, mode := range []string{laws.Direct, laws.Track} {
			path := laws.Private(t, in)
			r, err := runText(path, opsText(t, path, mode, setStoryOp("header", "1", "default", header)), Options{View: viewOpt})
			if err != nil {
				t.Fatal(err)
			}
			if r.Outcome == Rejected {
				t.Fatalf("%s %s: read's markup refused: %+v", row.name, mode, r.Diagnostic)
			}
			if len(r.Parts) != 0 || len(r.Changed) != 0 {
				t.Errorf("%s %s: read's own markup wrote parts %v, changed %v", row.name, mode, r.Parts, r.Changed)
			}

			path = laws.Private(t, in)
			r, err = runText(path, opsText(t, path, mode, setStoryOp("header", "1", "default", edited)), Options{View: viewOpt})
			if err != nil {
				t.Fatal(err)
			}
			if row.directOnly && mode == laws.Track {
				if r.Outcome != Rejected || r.Diagnostic.Code != "refused_in_mode" {
					t.Errorf("%s: a tracked change %v %+v, want refused_in_mode", row.name, r.Outcome, r.Diagnostic)
				}
				continue
			}
			if r.Outcome == Rejected {
				t.Fatalf("%s %s: one word changed refused: %+v", row.name, mode, r.Diagnostic)
			}
			// The main document is written only for the paragraph ids any
			// write stores (TestHeaderOnlyEditStoresParaIDs).
			if !slices.Contains(r.Parts, "/word/header1.xml") || len(r.Parts) > 2 ||
				len(r.Parts) == 2 && !slices.Contains(r.Parts, "/word/document.xml") {
				t.Errorf("%s %s: one word changed wrote %v, want the header and at most the main document", row.name, mode, r.Parts)
			}
			if doc := string(zipEntries(t, r.Snapshot)["word/document.xml"]); paraIDAttr.ReplaceAllString(doc, "") != mainXML(t, in) {
				t.Errorf("%s %s: the main document changed beyond its paragraph ids:\n%s", row.name, mode, doc)
			}
			out := string(zipEntries(t, r.Snapshot)["word/header1.xml"])
			for _, k := range row.keep {
				if !strings.Contains(out, k) {
					t.Errorf("%s %s: the header lost %s:\n%s", row.name, mode, k, out)
				}
			}
			if row.from != "" && !strings.HasSuffix(out, storyKeepEnd+`</w:hdr>`) {
				t.Errorf("%s %s: the unchanged paragraph changed:\n%s", row.name, mode, out)
			}
			if row.from != "" && unpropertiedRun.MatchString(strings.TrimSuffix(out, storyKeepEnd+`</w:hdr>`)) && strings.Contains(row.first, "<w:rPr><w:lang") {
				t.Errorf("%s %s: a new run lost the run properties it replaced:\n%s", row.name, mode, out)
			}
			// Tracked, the revision holds the changed word alone, as
			// paragraph.replace records it.
			if mode == laws.Track && row.from != "" && (strings.Count(out, "<w:delText") != 1 || !strings.Contains(out, ">"+row.from+"</w:delText>")) {
				t.Errorf("%s track: want the deletion of %q alone:\n%s", row.name, row.from, out)
			}
			if mode != laws.Direct {
				continue
			}
			after := filepath.Join(t.TempDir(), "out.docx")
			if err := os.WriteFile(after, r.Snapshot, 0o600); err != nil {
				t.Fatal(err)
			}
			if got := storyMarkups(t, after)[1]["header default"]; got != edited {
				t.Errorf("%s: read after the write shows\n%s\nwant\n%s", row.name, got, edited)
			}
		}
	}
}

// TestStoryKeepListLeft (B10, B21): a header's list item sent back as a
// plain paragraph leaves the list: its direct w:numPr goes and read
// shows no list; tracked, the change is a w:pPrChange holding it. Its
// other properties stay.
func TestStoryKeepListLeft(t *testing.T) {
	out, err := create.Build(`<section><header><ol><li><p>item</p></li></ol><p>end</p></header><p>a</p></section>`)
	if err != nil {
		t.Fatal(err)
	}
	in := filepath.Join(t.TempDir(), "list.docx")
	if err := os.WriteFile(in, out, 0o600); err != nil {
		t.Fatal(err)
	}
	header := storyMarkups(t, in)[1]["header default"]
	li := regexp.MustCompile(`(?s)<ol[^>]*><li[^>]*>(<p[^>]*>item</p>)</li></ol>`).FindStringSubmatch(header)
	if li == nil {
		t.Fatalf("no list item in the header:\n%s", header)
	}
	plain := strings.Replace(header, li[0], li[1], 1)
	for _, mode := range []string{laws.Direct, laws.Track} {
		path := laws.Private(t, in)
		r, err := runText(path, opsText(t, path, mode, setStoryOp("header", "1", "default", plain)), Options{View: viewOpt})
		if err != nil {
			t.Fatal(err)
		}
		if r.Outcome == Rejected {
			t.Fatalf("%s: %+v", mode, r.Diagnostic)
		}
		if r.Snapshot == nil {
			t.Errorf("%s: the change wrote nothing", mode)
			continue
		}
		xml := string(zipEntries(t, r.Snapshot)["word/header1.xml"])
		if mode == laws.Track {
			if !strings.Contains(xml, "<w:pPrChange") || strings.Count(xml, "<w:numPr>") != 1 {
				t.Errorf("track: want the w:numPr in a w:pPrChange alone:\n%s", xml)
			}
			continue
		}
		if strings.Contains(xml, "<w:numPr>") {
			t.Errorf("direct: the item kept its w:numPr:\n%s", xml)
		}
		after := filepath.Join(t.TempDir(), "out.docx")
		if err := os.WriteFile(after, r.Snapshot, 0o600); err != nil {
			t.Fatal(err)
		}
		if got := storyMarkups(t, after)[1]["header default"]; got != plain {
			t.Errorf("direct: read after shows\n%s\nwant\n%s", got, plain)
		}
	}
}

// TestStoryKeepProperties (B10): a header paragraph whose CSS changes in
// read's markup takes it, tracked as a w:pPrChange, and keeps its
// paragraph mark's run properties, which read does not show.
func TestStoryKeepProperties(t *testing.T) {
	in := storyKeepDocx(t, storyKeepRows[0].first)
	header := storyMarkups(t, in)[1]["header default"]
	edited := strings.Replace(header, "text-align:right;", "text-align:center;", 1)
	if edited == header {
		t.Fatalf("the header is not right-aligned:\n%s", header)
	}
	for _, mode := range []string{laws.Direct, laws.Track} {
		path := laws.Private(t, in)
		r, err := runText(path, opsText(t, path, mode, setStoryOp("header", "1", "default", edited)), Options{View: viewOpt})
		if err != nil {
			t.Fatal(err)
		}
		if r.Outcome == Rejected {
			t.Fatalf("%s: %+v", mode, r.Diagnostic)
		}
		if r.Snapshot == nil {
			t.Errorf("%s: the change wrote nothing", mode)
			continue
		}
		xml := string(zipEntries(t, r.Snapshot)["word/header1.xml"])
		if !strings.Contains(xml, `<w:jc w:val="center"/>`) || !strings.Contains(xml, `<w:rPr><w:b/><w:sz w:val="20"/></w:rPr>`) {
			t.Errorf("%s: want the paragraph centred with its mark's run properties:\n%s", mode, xml)
		}
		if mode == laws.Track && !strings.Contains(xml, `<w:pPrChange`) {
			t.Errorf("track: no w:pPrChange:\n%s", xml)
		}
		if mode == laws.Track {
			continue
		}
		after := filepath.Join(t.TempDir(), "out.docx")
		if err := os.WriteFile(after, r.Snapshot, 0o600); err != nil {
			t.Fatal(err)
		}
		if got := storyMarkups(t, after)[1]["header default"]; got != edited {
			t.Errorf("direct: read after shows\n%s\nwant\n%s", got, edited)
		}
	}
}
