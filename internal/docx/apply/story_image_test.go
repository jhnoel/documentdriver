package apply

import (
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/read"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// imageParaID is the stored id of the body paragraph imageDocx writes.
const imageParaID = "1A2B3C4D"

// imageDrawing is an inline picture whose blip names relationship rid.
func imageDrawing(rid string) string {
	return `<w:r><w:drawing><wp:inline><wp:extent cx="952500" cy="476250"/><wp:docPr id="1" name="Picture 1"/>` +
		`<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic><pic:blipFill>` +
		`<a:blip r:embed="` + rid + `"/></pic:blipFill></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>`
}

// imageNS declares the prefixes imageDrawing uses.
const imageNS = ` xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"` +
	` xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"` +
	` xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"` +
	` xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"`

// imageDocx writes a package of two images (word/media/image1.png and
// image2.png, different bytes): the body's paragraph imageParaID holds
// text, image1 and text, its second paragraph image2; the default
// header holds story (its blocks before storyKeepEnd), whose pictures
// name image1 as rId3. It returns the path.
func imageDocx(t *testing.T, story string) string {
	t.Helper()
	const decl = `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>`
	rels := func(rs string) string {
		return decl + `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">` + rs + `</Relationships>`
	}
	b, err := opc.BuildZip(
		opc.ZipMember{Name: "[Content_Types].xml", Body: decl + `<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">` +
			`<Default Extension="rels" ContentType="` + ctypes.CTPackageRelationships + `"/>` +
			`<Default Extension="xml" ContentType="application/xml"/>` +
			`<Default Extension="png" ContentType="` + ctypes.CTImagePng + `"/>` +
			`<Override PartName="/word/document.xml" ContentType="` + ctypes.CTWordprocessingmlDocumentMain + `"/>` +
			`<Override PartName="/word/header1.xml" ContentType="` + ctypes.CTWordprocessingmlHeader + `"/></Types>`},
		opc.ZipMember{Name: "_rels/.rels", Body: rels(`<Relationship Id="rId1" Type="` + ctypes.RelOfficeDocument + `" Target="word/document.xml"/>`)},
		opc.ZipMember{Name: "word/_rels/document.xml.rels", Body: rels(`<Relationship Id="rId1" Type="` + ctypes.RelHeader + `" Target="header1.xml"/>` +
			`<Relationship Id="rId7" Type="` + ctypes.RelImage + `" Target="media/image1.png"/>` +
			`<Relationship Id="rId8" Type="` + ctypes.RelImage + `" Target="media/image2.png"/>`)},
		opc.ZipMember{Name: "word/_rels/header1.xml.rels", Body: rels(`<Relationship Id="rId3" Type="` + ctypes.RelImage + `" Target="media/image1.png"/>`)},
		opc.ZipMember{Name: "word/media/image1.png", Body: "first image bytes"},
		opc.ZipMember{Name: "word/media/image2.png", Body: "second image bytes"},
		opc.ZipMember{Name: "word/document.xml", Body: decl + `<w:document` + nsDecl + imageNS + `><w:body>` +
			`<w:p w14:paraId="` + imageParaID + `" w14:textId="77777777"><w:r><w:t xml:space="preserve">left side </w:t></w:r>` + imageDrawing("rId7") +
			`<w:r><w:t xml:space="preserve"> right side</w:t></w:r></w:p>` +
			`<w:p w14:paraId="1A2B3C4E" w14:textId="77777777">` + imageDrawing("rId8") + `</w:p>` +
			`<w:sectPr><w:headerReference w:type="default" r:id="rId1"/></w:sectPr></w:body></w:document>`},
		opc.ZipMember{Name: "word/header1.xml", Body: decl + `<w:hdr` + nsDecl + imageNS + `>` +
			story + storyKeepEnd + `</w:hdr>`},
	)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "image.docx")
	if err := os.WriteFile(path, b, 0o600); err != nil {
		t.Fatal(err)
	}
	return path
}

// readAssets returns read's asset manifest of the document at path:
// each asset's url (its alias, assets/iN.<ext>) by the part holding its
// bytes, and its asset_url (by hash) by the same part.
func readAssets(t *testing.T, path string) (alias, hash map[string]string) {
	t.Helper()
	b, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
	if err != nil {
		t.Fatal(err)
	}
	res, err := read.Read(b, "document", "", read.Options{Equation: math.OMMLToLaTeX})
	if err != nil {
		t.Fatal(err)
	}
	alias, hash = map[string]string{}, map[string]string{}
	list, _ := res.Object()["assets"].([]any)
	for _, a := range list {
		m, _ := a.(read.Object)
		parts, _ := m["parts"].([]any)
		for _, p := range parts {
			name, _ := p.(string)
			alias[name], _ = m["url"].(string)
			hash[name], _ = m["asset_url"].(string)
		}
	}
	if alias["word/media/image1.png"] == "" || alias["word/media/image2.png"] == "" || hash["word/media/image1.png"] == "" {
		t.Fatalf("read lists no aliases of both images: %v %v", alias, hash)
	}
	return alias, hash
}

// assetFilesInWD makes the test's working directory a new one holding
// files named as read names the images (assets/i1.png, i2.png, i99.png),
// none of them the document's bytes: the tool resolves those names in
// the document only, never on disk (ruling B41).
func assetFilesInWD(t *testing.T) {
	t.Helper()
	wd := t.TempDir()
	if err := os.MkdirAll(filepath.Join(wd, "assets"), 0o750); err != nil {
		t.Fatal(err)
	}
	for _, name := range []string{"i1.png", "i2.png", "i99.png"} {
		if err := os.WriteFile(filepath.Join(wd, "assets", name), []byte("not the document's image"), 0o600); err != nil {
			t.Fatal(err)
		}
	}
	t.Chdir(wd)
}

// drawingXML matches a picture's w:drawing element.
var drawingXML = regexp.MustCompile(`<w:drawing>.*?</w:drawing>`)

// imageMessage is the start of the refusal of an image sent back with
// another src than read gave it (ruling B41).
const imageMessage = `<img src="`

// imageStory is a header paragraph of text and image1 (imageDocx).
var imageStory = `<w:p><w:r><w:t xml:space="preserve">start line </w:t></w:r>` + imageDrawing("rId3") + `</w:p>`

// imageTable is a header table whose cell holds text and image1.
var imageTable = `<w:tbl><w:tblPr><w:tblW w:w="5000" w:type="pct"/></w:tblPr><w:tblGrid><w:gridCol w:w="2000"/></w:tblGrid>` +
	`<w:tr><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr><w:p><w:r><w:t xml:space="preserve">cell </w:t></w:r>` + imageDrawing("rId3") + `</w:p></w:tc></w:tr></w:tbl>`

// Outcomes of TestStoryImageAlias's rows.
const (
	outNoOp     = "nothing written"
	outApplied  = "applied, the drawing's bytes unchanged"
	outImage    = "invalid_operation at ops[0].html naming the src"
	outTable    = "the table refusal (operation_failed)"
	outUnpaired = "the unpaired table refusal (operation_failed)"
	outGuard    = "the placeholder guard's refused_in_mode"
	outRebuilt  = "applied, the story rebuilt with the drawing's bytes after the last paragraph's text"
)

// TestStoryImageAlias (ruling B41): read shows a header's image with its
// alias src (assets/iN.png) and header.set takes that markup back, for
// an image in a paragraph, the same with a table after it, and an image
// in a table's cell, in both modes. Read's own markup writes nothing
// (the image in a table was refused: the story's render, which the
// table is compared with, kept the hash src). For the image in a
// paragraph: the image's hash form (asset_url, which read's markup
// never shows), another image's alias, or an alias naming no image
// (assets/i99.png) is refused invalid_operation at ops[0].html naming the src, real
// files of those names in the working directory notwithstanding; a
// word changed beside the image is applied in both modes with the
// drawing's bytes unchanged (the story pairs paragraph by paragraph, so
// the tracked guard on kept placeholders does not apply: lead ruling on
// R9, B40); the image moved to the last paragraph gets what a moved
// placeholder gets: the story without a table is rebuilt directly (the
// drawing's bytes kept) and refused tracked by the placeholder guard,
// and the one with a table is refused in both modes (the table would
// be lost).
// For the image in a table's cell, the table is compared byte for byte
// with read's: any other src, or the image moved out, is the table
// refusal; a word changed in the paragraph before it is applied in
// both modes.
func TestStoryImageAlias(t *testing.T) {
	assetFilesInWD(t)

	cases := []struct {
		name, story string
		// What each row gives, by mode where they differ.
		badSrc                  string
		wordDirect, wordTrack   string
		movedDirect, movedTrack string
	}{
		{"in a paragraph", imageStory, outImage, outApplied, outApplied, outRebuilt, outGuard},
		{"in a paragraph, a table after it", imageStory + storyTable, outImage, outApplied, outApplied, outUnpaired, outUnpaired},
		{"in a table's cell", storyTableStart + imageTable, outTable, outApplied, outApplied, outTable, outTable},
	}
	for _, c := range cases {
		in := imageDocx(t, c.story)
		alias, hash := readAssets(t, in)
		own, other := alias["word/media/image1.png"], alias["word/media/image2.png"]
		header := storyMarkups(t, in)[1]["header default"]
		img := regexp.MustCompile(`<img [^>]*>`).FindString(header)
		if !strings.Contains(img, `src="`+own+`"`) || !strings.Contains(img, `data-ref="opaque:1"`) || !strings.Contains(header, "start line") {
			t.Fatalf("%s: read shows no aliased image placeholder in the header:\n%s", c.name, header)
		}
		drawing := drawingXML.FindString(partOf(t, in, "word/header1.xml"))
		check := func(mode, row, want, html string) {
			t.Helper()
			path := laws.Private(t, in)
			r, err := runText(path, opsText(t, path, mode, setStoryOp("header", "1", "default", html)), Options{View: viewOpt})
			if err != nil {
				t.Fatal(err)
			}
			d := r.Diagnostic
			out := ""
			if r.Outcome != Rejected && len(r.Parts) > 0 {
				out = string(zipEntries(t, r.Snapshot)["word/header1.xml"])
			}
			var ok bool
			switch want {
			case outNoOp:
				ok = r.Outcome != Rejected && len(r.Parts) == 0
			case outApplied:
				// Tracked, "line" is deleted and "row" inserted after "start ".
				ok = r.Outcome != Rejected && strings.Contains(out, drawing) && (strings.Contains(out, "start row") || strings.Contains(out, ">row</w:t>")) && !strings.Contains(out, "start line")
			case outRebuilt:
				ok = r.Outcome != Rejected && strings.Contains(out, drawing) && strings.Index(out, drawing) > strings.Index(out, ">end<")
			case outImage:
				ok = r.Outcome == Rejected && d.Code == "invalid_operation" && d.Path == "ops[0].html" && strings.HasPrefix(d.Message, imageMessage)
			case outTable:
				ok = r.Outcome == Rejected && d.Code == "operation_failed" && d.Path == "ops[0].html" && d.Message == storyTableMessage
			case outUnpaired:
				ok = r.Outcome == Rejected && d.Code == "operation_failed" && strings.HasPrefix(d.Message, "header.set keeps a story's table only while")
			case outGuard:
				ok = r.Outcome == Rejected && d.Code == "refused_in_mode"
			}
			if !ok {
				t.Errorf("%s, %s, %s: %v %v %+v; want %s\n%s", c.name, mode, row, r.Outcome, r.Parts, d, want, out)
			}
		}
		for _, mode := range []string{laws.Direct, laws.Track} {
			check(mode, "read's own markup", outNoOp, header)
			for _, src := range []string{"assets/i99.png", other, hash["word/media/image1.png"]} {
				want := c.badSrc
				bad := strings.Replace(header, `src="`+own+`"`, `src="`+src+`"`, 1)
				check(mode, "src "+src, want, bad)
				if want == outImage {
					// The message names the src the html gave.
					path := laws.Private(t, in)
					r, err := runText(path, opsText(t, path, mode, setStoryOp("header", "1", "default", bad)), Options{View: viewOpt})
					if err != nil {
						t.Fatal(err)
					}
					if r.Diagnostic == nil || !strings.HasPrefix(r.Diagnostic.Message, imageMessage+src+`"`) {
						t.Errorf("%s, %s, src %s: %+v, want the message to name the src", c.name, mode, src, r.Diagnostic)
					}
				}
			}
			word, moved := c.wordDirect, c.movedDirect
			if mode == laws.Track {
				word, moved = c.wordTrack, c.movedTrack
			}
			check(mode, "a word changed beside the image", word, strings.Replace(header, "start line", "start row", 1))
			check(mode, "the image moved to the last paragraph", moved, strings.Replace(strings.Replace(header, img, "", 1), ">end<", ">end"+img+"<", 1))
		}
	}
}

// TestParagraphImageAlias (ruling B41): paragraph.replace of a body
// paragraph holding an image takes back read's markup of it, in both
// modes: read's own markup writes nothing, a word changed beside the
// image is applied with the drawing's bytes unchanged, and the image's
// hash form (asset_url), another image's alias or one naming no image
// is refused invalid_operation at ops[0].html naming the src.
func TestParagraphImageAlias(t *testing.T) {
	assetFilesInWD(t)
	in := imageDocx(t, imageStory)
	alias, hash := readAssets(t, in)
	own, other := alias["word/media/image1.png"], alias["word/media/image2.png"]
	_, els := paragraphElements(readMarkup(t, in))
	para := els[imageParaID]
	if !strings.Contains(para, `src="`+own+`"`) || !strings.Contains(para, `data-ref="`+imageParaID+`/opaque:1"`) {
		t.Fatalf("read shows no aliased image in the paragraph:\n%s", para)
	}
	drawing := drawingXML.FindString(mainXML(t, in))
	run := func(mode, html string) *Result {
		t.Helper()
		path := laws.Private(t, in)
		op := `[{"op":"paragraph.replace","at":"` + imageParaID + `","html":` + jsonString(html) + `}]`
		r, err := runText(path, opsText(t, path, mode, op), Options{View: viewOpt})
		if err != nil {
			t.Fatal(err)
		}
		return r
	}
	for _, mode := range []string{laws.Direct, laws.Track} {
		if r := run(mode, para); r.Outcome == Rejected || len(r.Parts) != 0 {
			t.Errorf("%s: read's own markup: %v %v %+v, want nothing written", mode, r.Outcome, r.Parts, r.Diagnostic)
		}
		r := run(mode, strings.Replace(para, "left side", "left hand", 1))
		if r.Outcome == Rejected {
			t.Errorf("%s: a word beside the image refused: %+v", mode, r.Diagnostic)
		} else if out := string(zipEntries(t, r.Snapshot)["word/document.xml"]); !strings.Contains(out, drawing) || !strings.Contains(out, "hand") {
			t.Errorf("%s: want the word changed and the drawing's bytes as they were:\n%s", mode, out)
		}
		for _, src := range []string{"assets/i99.png", other, hash["word/media/image1.png"]} {
			r := run(mode, strings.Replace(para, `src="`+own+`"`, `src="`+src+`"`, 1))
			if r.Outcome != Rejected || r.Diagnostic.Code != "invalid_operation" || r.Diagnostic.Path != "ops[0].html" ||
				!strings.HasPrefix(r.Diagnostic.Message, imageMessage+src+`"`) {
				t.Errorf("%s: src %s: %v %+v, want invalid_operation at ops[0].html naming the src", mode, src, r.Outcome, r.Diagnostic)
			}
		}
	}
}

// TestStoryTableNew (ruling on T38 chunk 1's open question 2): a table
// in header.set or footer.set html for a story that holds none, an
// existing story or a new one, gets the table refusal (operation_failed
// at ops[0].html), in both modes.
func TestStoryTableNew(t *testing.T) {
	in := storyKeepDocx(t, storyTableStart)
	header := storyMarkups(t, in)[1]["header default"]
	table := `<table><tr><td><p>x</p></td></tr></table>`
	for _, mode := range []string{laws.Direct, laws.Track} {
		for _, row := range []struct{ word, html string }{
			{"header", header + table},
			{"footer", "<p>a</p>" + table},
		} {
			path := laws.Private(t, in)
			r, err := runText(path, opsText(t, path, mode, setStoryOp(row.word, "1", "default", row.html)), Options{View: viewOpt})
			if err != nil {
				t.Fatal(err)
			}
			want := row.word + ".set does not change a table: send the table back as read shows it, with the same paragraphs before it"
			if r.Outcome != Rejected || r.Diagnostic.Code != "operation_failed" || r.Diagnostic.Path != "ops[0].html" || r.Diagnostic.Message != want {
				t.Errorf("%s, %s.set: %v %+v; want operation_failed at ops[0].html: %s", mode, row.word, r.Outcome, r.Diagnostic, want)
			}
		}
	}
}

// TestImageSrcNotRead (lead ruling, no magic): an <img data-ref> whose
// src is not the one read shows for that image (a data: URL, an http:
// URL, a package path that is no assets/ name, or no src at all) is
// refused invalid_operation at ops[0].html, the message naming the src
// sent and read's src, as an assets/ name of another image is (ruling
// B41): in header.set and paragraph.replace, both modes.
func TestImageSrcNotRead(t *testing.T) {
	in := imageDocx(t, imageStory)
	alias, _ := readAssets(t, in)
	own := alias["word/media/image1.png"]
	header := storyMarkups(t, in)[1]["header default"]
	_, els := paragraphElements(readMarkup(t, in))
	para := els[imageParaID]
	ops := map[string]string{
		"header.set":        header,
		"paragraph.replace": para,
	}
	for _, name := range []string{"header.set", "paragraph.replace"} {
		markup := ops[name]
		if !strings.Contains(markup, `src="`+own+`"`) {
			t.Fatalf("%s: read shows no aliased image:\n%s", name, markup)
		}
		for _, src := range []string{"data:image/png;base64,AAAA", "http://example.com/i.png", "media/image1.png", ""} {
			sent := strings.Replace(markup, `src="`+own+`"`, `src="`+src+`"`, 1)
			named := `<img src="` + src + `">`
			if src == "" {
				sent = strings.Replace(markup, ` src="`+own+`"`, "", 1)
				named = "has no src"
			}
			for _, mode := range []string{laws.Direct, laws.Track} {
				path := laws.Private(t, in)
				op := setStoryOp("header", "1", "default", sent)
				if name == "paragraph.replace" {
					op = `[{"op":"paragraph.replace","at":"` + imageParaID + `","html":` + jsonString(sent) + `}]`
				}
				r, err := runText(path, opsText(t, path, mode, op), Options{View: viewOpt})
				if err != nil {
					t.Fatal(err)
				}
				d := r.Diagnostic
				if r.Outcome != Rejected || d.Code != "invalid_operation" || d.Path != "ops[0].html" ||
					!strings.Contains(d.Message, named) || !strings.Contains(d.Message, `src="`+own+`"`) {
					t.Errorf("%s, %s, src %q: %v %+v; want invalid_operation at ops[0].html naming %s and read's src", name, mode, src, r.Outcome, d, named)
				}
			}
		}
	}
}
