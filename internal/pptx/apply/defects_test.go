package apply

import (
	"bytes"
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/pptx/model"
	"github.com/jhnoel/documentdriver/internal/pptx/pptxtest"
	"github.com/jhnoel/documentdriver/internal/pptx/view"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// The tests here hold the rule for documents with defects
// (docs/contract.md, section 10): a defect the input already had never
// blocks a read, an edit elsewhere or the save.

func slideSource(t *testing.T) []byte {
	t.Helper()
	b, err := os.ReadFile(filepath.Join(testdeck.Root(), "testdata", "decks", "minimal", "ppt", "slides", "slide1.xml"))
	if err != nil {
		t.Fatal(err)
	}
	return b
}

func readJSON(t *testing.T, path string) string {
	t.Helper()
	p, err := opc.Open(path)
	if err != nil {
		t.Fatal(err)
	}
	defer p.Close()
	d, err := model.OpenDeck(p)
	if err != nil {
		t.Fatal(err)
	}
	part, err := d.ResolveSlide("slide1")
	if err != nil {
		t.Fatal(err)
	}
	s, err := d.ReadSlide(part)
	if err != nil {
		t.Fatalf("read with a defect elsewhere: %v", err)
	}
	b, err := view.JSON(s, view.Options{})
	if err != nil {
		t.Fatal(err)
	}
	return string(b)
}

// TestUnreadableLayoutIsANote: a layout, master or theme that is not
// well-formed XML is left out with a note; the slide is still read, and
// an edit of an object on it still applies and saves.
func TestUnreadableLayoutIsANote(t *testing.T) {
	for _, part := range []string{"ppt/slideLayouts/slideLayout1.xml", "ppt/slideMasters/slideMaster1.xml", "ppt/theme/theme1.xml"} {
		path := testdeck.MinimalWith(t, map[string][]byte{part: []byte("<p:broken")})
		got := readJSON(t, path)
		if !strings.Contains(got, `"at":"slide1","reason":"`) || !strings.Contains(got, "unreadable") || !strings.Contains(got, `"id":"slide1/s2"`) {
			t.Errorf("%s: read does not note the unreadable part or lost the objects:\n%s", part, got)
		}
		res, err := Run(path, []byte(`{"ops": [{"op": "object.move", "at": "slide1/s2", "dx": 10}]}`), Options{})
		if err != nil {
			t.Errorf("%s: an edit elsewhere is blocked: %v", part, err)
			continue
		}
		if len(res.Changed) != 1 || res.Saved != path {
			t.Errorf("%s: changed %d, saved %q", part, len(res.Changed), res.Saved)
		}
	}
}

// TestInvalidExistingValueCanBeOverwritten: a value the file already has
// wrong (a rotation that is not a number, a preset that does not exist,
// a boolean that is neither) does not stop an operation from setting it,
// nor from changing something else on the same object.
func TestInvalidExistingValueCanBeOverwritten(t *testing.T) {
	src := slideSource(t)
	for _, c := range []struct{ name, old, bad, op, want string }{
		{"rot", `<a:xfrm><a:off x="914400" y="1828800"/>`, `<a:xfrm rot="sideways"><a:off x="914400" y="1828800"/>`,
			`{"op": "object.set", "at": "slide1/s2", "rot": 15}`, `rot="900000"`},
		{"flip", `<a:xfrm><a:off x="914400" y="1828800"/>`, `<a:xfrm flipH="maybe"><a:off x="914400" y="1828800"/>`,
			`{"op": "object.set", "at": "slide1/s2", "flip_h": true}`, `flipH="1"`},
		{"geom", `<a:prstGeom prst="rect">`, `<a:prstGeom prst="blob">`,
			`{"op": "object.set", "at": "slide1/s2", "geom": "ellipse"}`, `prst="ellipse"`},
		{"anchor", `<a:bodyPr anchor="ctr"/>`, `<a:bodyPr anchor="middle"/>`,
			`{"op": "object.set", "at": "slide1/s2", "text": {"anchor": "b"}}`, `anchor="b"`},
		{"elsewhere on the object", `<a:xfrm><a:off x="914400" y="1828800"/>`, `<a:xfrm rot="sideways"><a:off x="914400" y="1828800"/>`,
			`{"op": "object.set", "at": "slide1/s2", "name": "Renamed"}`, `name="Renamed"`},
		{"another object", `<a:xfrm><a:off x="914400" y="1828800"/>`, `<a:xfrm rot="sideways"><a:off x="914400" y="1828800"/>`,
			`{"op": "object.move", "at": "slide1/s3", "dx": 10}`, `rot="sideways"`},
	} {
		if !bytes.Contains(src, []byte(c.old)) {
			t.Fatalf("%s: the fixture lacks %s", c.name, c.old)
		}
		path := testdeck.MinimalWith(t, map[string][]byte{"ppt/slides/slide1.xml": bytes.Replace(src, []byte(c.old), []byte(c.bad), 1)})
		readJSON(t, path) // the read model takes the defect without failing
		if _, err := Run(path, []byte(`{"ops": [`+c.op+`]}`), Options{}); err != nil {
			t.Errorf("%s: %v", c.name, err)
			continue
		}
		p, err := opc.Open(path)
		if err != nil {
			t.Fatal(err)
		}
		pt, err := p.Part("/ppt/slides/slide1.xml")
		if err != nil {
			t.Fatal(err)
		}
		got, err := pt.Bytes()
		p.Close()
		if err != nil {
			t.Fatal(err)
		}
		if !bytes.Contains(got, []byte(c.want)) {
			t.Errorf("%s: the saved slide lacks %s", c.name, c.want)
		}
	}
}

// TestUnreadableTargetRefusesAtTheOp: an operation that needs a value of
// its own target that the file stores wrong is refused at that operation
// with unreadable_target, not at save time, and nothing is written.
func TestUnreadableTargetRefusesAtTheOp(t *testing.T) {
	src := slideSource(t)
	bad := bytes.Replace(src, []byte(`<a:xfrm><a:off x="914400" y="1828800"/>`), []byte(`<a:xfrm><a:off x="left" y="1828800"/>`), 1)
	path := testdeck.MinimalWith(t, map[string][]byte{"ppt/slides/slide1.xml": bad})
	before, _ := os.ReadFile(path)
	_, err := Run(path, []byte(`{"ops": [{"op": "object.move", "at": "slide1/s3", "dx": 1}, {"op": "object.move", "at": "slide1/s2", "dx": 10}]}`), Options{})
	var e *cli.Error
	if !errors.As(err, &e) || e.Code != cli.CodeUnreadableTarget || e.Path != "ops[1].at" || e.Detail == "" {
		t.Fatalf("got %v, want unreadable_target at ops[1].at with a detail", err)
	}
	if after, _ := os.ReadFile(path); !bytes.Equal(before, after) {
		t.Error("a refused plan wrote the deck")
	}
}

// TestTableDefects: a table whose grid is inconsistent (a row with the
// wrong number of cells, a span past the grid or not a positive integer,
// a merge flag that is not a boolean, an element among a row's cells, a
// frame without its a:tbl) is read without its cells, with the reason
// in omitted; a width or height that is not whole EMU leaves out only
// cols or rows. A cell write to an unreadable grid is refused with
// unreadable_target at that operation, and an edit elsewhere on the
// slide still applies.
func TestTableDefects(t *testing.T) {
	ok := pptxtest.Row(pptxtest.Cell("", "a"), pptxtest.Cell("", "b"))
	for _, c := range []struct {
		name, tbl, omitted string
		cellsShown         bool
	}{
		{"short row", pptxtest.TblPr + pptxtest.Grid(2) + ok + pptxtest.Row(pptxtest.Cell("", "c")), `"prop":"cells","reason":"table grid is inconsistent: row 2 has 1 cells for 2 grid columns"`, false},
		{"long row", pptxtest.TblPr + pptxtest.Grid(2) + pptxtest.Row(pptxtest.Cell("", "a"), pptxtest.Cell("", "b"), pptxtest.Cell("", "c")), `row 1 has 3 cells for 2 grid columns`, false},
		{"gridSpan past the grid", pptxtest.TblPr + pptxtest.Grid(2) + pptxtest.Row(pptxtest.Cell("", "a"), pptxtest.Cell(` gridSpan="2"`, "b")), `gridSpan 2 reaches past the 2 grid columns`, false},
		{"rowSpan past the rows", pptxtest.TblPr + pptxtest.Grid(2) + pptxtest.Row(pptxtest.Cell(` rowSpan="3"`, "a"), pptxtest.Cell("", "b")) + ok, `rowSpan 3 reaches past the 2 rows`, false},
		{"gridSpan not a number", pptxtest.TblPr + pptxtest.Grid(2) + pptxtest.Row(pptxtest.Cell(` gridSpan="two"`, "a"), pptxtest.Cell("", "b")), `a:tc@gridSpan=\"two\": not an integer`, false},
		{"rowSpan zero", pptxtest.TblPr + pptxtest.Grid(2) + pptxtest.Row(pptxtest.Cell(` rowSpan="0"`, "a"), pptxtest.Cell("", "b")), `rowSpan 0 is not positive`, false},
		{"hMerge not a boolean", pptxtest.TblPr + pptxtest.Grid(2) + pptxtest.Row(pptxtest.Cell("", "a"), pptxtest.Cell(` hMerge="maybe"`, "b")), `a:tc@hMerge=\"maybe\": not an xsd:boolean`, false},
		{"foreign element in a row", pptxtest.TblPr + pptxtest.Grid(2) + `<a:tr h="370840"><a:tc><a:txBody><a:bodyPr/><a:p/></a:txBody></a:tc><a:foo/><a:tc><a:txBody><a:bodyPr/><a:p/></a:txBody></a:tc></a:tr>`, `row 1 holds <a:foo>, not a cell`, false},
		{"no grid", pptxtest.TblPr + ok, `"prop":"cells","reason":"table grid is inconsistent: no a:tblGrid"`, false},
		{"width in inches", pptxtest.TblPr + `<a:tblGrid><a:gridCol w="1in"/><a:gridCol w="2032000"/></a:tblGrid>` + ok, `"prop":"cols","reason":"a:gridCol@w=\"1in\": not an integer"`, true},
		{"row without a height", pptxtest.TblPr + pptxtest.Grid(2) + `<a:tr>` + pptxtest.Cell("", "a") + pptxtest.Cell("", "b") + `</a:tr>`, `"prop":"rows","reason":"a:tr@h is not written"`, true},
	} {
		path := pptxtest.Deck(t, pptxtest.Slide(pptxtest.Shape(2, "Title"), pptxtest.TableFrame(3, c.tbl)))
		full := tableJSON(t, path, "s3", view.Options{Detail: view.Full})
		if !strings.Contains(full, c.omitted) {
			t.Errorf("%s: omitted lacks %s:\n%s", c.name, c.omitted, full)
		}
		if strings.Contains(full, `"cells":`) != c.cellsShown {
			t.Errorf("%s: cells shown %v, want %v:\n%s", c.name, !c.cellsShown, c.cellsShown, full)
		}
		before := fileBytes(t, path)
		_, err := Run(path, []byte(`{"ops":[{"op":"text.set","at":"slide1/s2","html":"<p>elsewhere</p>"},{"op":"text.set","at":"slide1/s3/row:1/cell:1","html":"<p>x</p>"}]}`), Options{})
		var e *cli.Error
		switch {
		case c.cellsShown:
			if err != nil {
				t.Errorf("%s: a cell write with readable cells: %v", c.name, err)
			}
			continue
		case !errors.As(err, &e) || e.Code != cli.CodeUnreadableTarget || e.Path != "ops[1].at" || e.Detail == "":
			t.Errorf("%s: got %v, want unreadable_target at ops[1].at", c.name, err)
		}
		if !bytes.Equal(before, fileBytes(t, path)) {
			t.Errorf("%s: a refused plan wrote the deck", c.name)
		}
		if _, err := Run(path, []byte(`{"ops":[{"op":"text.set","at":"slide1/s2","html":"<p>elsewhere</p>"}]}`), Options{}); err != nil {
			t.Errorf("%s: an edit elsewhere is blocked: %v", c.name, err)
		}
	}
	// A table frame without its a:tbl: no grid at all, a note, and a cell
	// write is unreadable_target.
	noTbl := strings.Replace(pptxtest.TableFrame(3, ""), "<a:tbl></a:tbl>", "", 1)
	path := pptxtest.Deck(t, pptxtest.Slide(pptxtest.Shape(2, "Title"), noTbl))
	if full := tableJSON(t, path, "s3", view.Options{Detail: view.Full}); !strings.Contains(full, `"prop":"cells","reason":"table frame has no a:tbl"`) || strings.Contains(full, `"cols":`) {
		t.Errorf("no a:tbl:\n%s", full)
	}
	_, err := Run(path, []byte(`{"ops":[{"op":"text.set","at":"slide1/s3/row:1/cell:1","html":"<p>x</p>"}]}`), Options{})
	var e *cli.Error
	if !errors.As(err, &e) || e.Code != cli.CodeUnreadableTarget {
		t.Errorf("no a:tbl: got %v, want unreadable_target", err)
	}
}
