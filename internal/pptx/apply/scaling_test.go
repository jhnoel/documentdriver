package apply

import (
	"fmt"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/pptx/model"
	"github.com/jhnoel/documentdriver/internal/pptx/pptxtest"
	"github.com/jhnoel/documentdriver/internal/pptx/view"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// finding searches the deck at path for every text, ignoring case, and
// wants the number of matches there are.
func finding(path string, want int) func() error {
	return func() error {
		p, d, err := model.Open(path)
		if err != nil {
			return err
		}
		defer p.Close()
		res := d.Find("", model.FindRequest{Query: "E", IgnoreCase: true})
		if all := d.Find("", model.FindRequest{}); len(all.Matches) != want || len(res.Matches) > want {
			return fmt.Errorf("%d and %d matches, want %d", len(all.Matches), len(res.Matches), want)
		}
		return nil
	}
}

// longText is a slide with one shape of n paragraphs that each match and end
// in a line break.
func longText(n int) []byte {
	para := `<a:p><a:r><a:t>one text</a:t></a:r><a:br/><a:r><a:t>more</a:t></a:r></a:p>`
	shape := pptxtest.Shape(2, "@")
	i, j := strings.Index(shape, "<a:p>"), strings.Index(shape, "</p:txBody>")
	return pptxtest.Slide(shape[:i] + strings.Repeat(para, n) + shape[j:])
}

// TestScaling is the pptx half of the scaling gate (laws.Scales): read
// and apply cost at most linearly more on a slide of four times the
// shapes.
func TestScaling(t *testing.T) {
	deck := func(n int) string {
		return testdeck.MinimalWith(t, map[string][]byte{"ppt/slides/slide1.xml": testdeck.ManyShapesSlide(n)})
	}
	laws.Scales(t, "pptx read", func(n int) (func() error, error) {
		path := deck(n)
		return func() error {
			p, err := opc.Open(path)
			if err != nil {
				return err
			}
			defer p.Close()
			d, err := model.OpenDeck(p)
			if err != nil {
				return err
			}
			s, err := d.ReadSlide("/ppt/slides/slide1.xml")
			if err != nil {
				return err
			}
			_, err = view.JSON(s, view.Options{})
			return err
		}, nil
	})
	laws.Scales(t, "pptx find", func(n int) (func() error, error) {
		return finding(deck(n), n), nil
	})
	laws.Scales(t, "pptx apply object.set", func(n int) (func() error, error) {
		path := deck(n)
		plan := fmt.Appendf(nil, `{"ops": [{"op": "object.set", "at": "slide1/s%d", "rot": 15}]}`, n/2)
		out := filepath.Join(t.TempDir(), "out.pptx")
		return func() error {
			_, err := Run(path, plan, Options{Out: out})
			return err
		}, nil
	})
	// A table of n cells (n/10 rows of 10): read shows every cell, and
	// text.set writes one cell in the middle.
	table := func(n int) string { return pptxtest.Deck(t, pptxtest.TableSlide(n/10, 10)) }
	laws.Scales(t, "pptx read table", func(n int) (func() error, error) {
		path := table(n)
		return func() error {
			p, err := opc.Open(path)
			if err != nil {
				return err
			}
			defer p.Close()
			d, err := model.OpenDeck(p)
			if err != nil {
				return err
			}
			s, err := d.ReadSlide("/ppt/slides/slide1.xml")
			if err != nil {
				return err
			}
			_, err = view.JSON(s, view.Options{})
			return err
		}, nil
	})
	laws.Scales(t, "pptx find table", func(n int) (func() error, error) {
		return finding(table(n), n/10*10+1), nil
	})
	laws.Scales(t, "pptx find in one text", func(n int) (func() error, error) {
		return finding(pptxtest.Deck(t, longText(n)), 1), nil
	})
	laws.Scales(t, "pptx apply text.set table cell", func(n int) (func() error, error) {
		path := table(n)
		plan := fmt.Appendf(nil, `{"ops": [{"op": "text.set", "at": "slide1/s3/row:%d/cell:5", "html": "<p>Changed</p>"}]}`, n/20)
		out := filepath.Join(t.TempDir(), "out.pptx")
		return func() error {
			_, err := Run(path, plan, Options{Out: out})
			return err
		}, nil
	})
	// The row and column operations on the same table: a row in the
	// middle (one row copied, every row's grid read), and a column, which
	// copies a cell in every row.
	for _, op := range []string{
		`{"op": "row.insert", "at": "slide1/s3/row:%d", "position": "after", "count": 2}`,
		`{"op": "row.delete", "at": "slide1/s3/row:%d", "count": 2}`,
		`{"op": "column.insert", "at": "slide1/s3/column:5", "position": "before"}`,
		`{"op": "column.delete", "at": "slide1/s3/column:5"}`,
	} {
		name, _, _ := strings.Cut(strings.TrimPrefix(op, `{"op": "`), `"`)
		laws.Scales(t, "pptx apply "+name+" table", func(n int) (func() error, error) {
			path := table(n)
			plan := []byte(`{"ops": [` + strings.ReplaceAll(op, "%d", strconv.Itoa(n/20)) + `]}`)
			out := filepath.Join(t.TempDir(), "out.pptx")
			return func() error {
				_, err := Run(path, plan, Options{Out: out})
				return err
			}, nil
		})
	}
	laws.Scales(t, "pptx apply slide.delete", func(n int) (func() error, error) {
		path, err := manySlides(t, n)
		if err != nil {
			return nil, err
		}
		plan := []byte(`{"ops": [{"op": "slide.delete", "at": "slide1"}]}`)
		out := filepath.Join(t.TempDir(), "out.pptx")
		return func() error {
			_, err := Run(path, plan, Options{Out: out})
			return err
		}, nil
	})
	laws.Scales(t, "pptx apply slide.duplicate", func(n int) (func() error, error) {
		path, err := manySlides(t, n)
		if err != nil {
			return nil, err
		}
		plan := fmt.Appendf(nil, `{"ops": [{"op": "slide.duplicate", "at": "slide%d"}]}`, n)
		out := filepath.Join(t.TempDir(), "out.pptx")
		return func() error {
			_, err := Run(path, plan, Options{Out: out})
			return err
		}, nil
	})
	laws.Scales(t, "pptx apply slide.add", func(n int) (func() error, error) {
		path, err := manySlides(t, n)
		if err != nil {
			return nil, err
		}
		plan := fmt.Appendf(nil, `{"ops": [{"op": "slide.add", "layout": "slideLayout1", "to": "slide%d", "position": "after"}]}`, n/2)
		out := filepath.Join(t.TempDir(), "out.pptx")
		return func() error {
			_, err := Run(path, plan, Options{Out: out})
			return err
		}, nil
	})
	laws.Scales(t, "pptx read slide list with notes", func(n int) (func() error, error) {
		path := notedSlides(t, n)
		return func() error {
			p, err := opc.Open(path)
			if err != nil {
				return err
			}
			defer p.Close()
			d, err := model.OpenDeck(p)
			if err != nil {
				return err
			}
			list, err := d.List()
			if err != nil {
				return err
			}
			lays, om := d.Layouts()
			props, pom := d.Properties()
			_, err = view.SlideList(list, lays, props, append(om, pom...), "")
			return err
		}, nil
	})
	laws.Scales(t, "pptx apply slide.set_speaker_notes", func(n int) (func() error, error) {
		path := notedSlides(t, n)
		// slide1 has no notes slide (one is made); the last slide has one.
		plan := fmt.Appendf(nil, `{"ops": [{"op": "slide.set_speaker_notes", "at": "slide1", "html": "<p>New</p>"}, {"op": "slide.set_speaker_notes", "at": "slide%d", "html": "<p>Changed</p>"}]}`, n)
		out := filepath.Join(t.TempDir(), "out.pptx")
		return func() error {
			_, err := Run(path, plan, Options{Out: out})
			return err
		}, nil
	})
	// document.set_properties adds the core properties part to a deck of
	// n slides: only the package changes, whatever the deck holds.
	laws.Scales(t, "pptx apply document.set_properties", func(n int) (func() error, error) {
		path, err := manySlides(t, n)
		if err != nil {
			return nil, err
		}
		plan := []byte(`{"ops": [{"op": "document.set_properties", "title": "Scaled", "creator": "Law"}]}`)
		out := filepath.Join(t.TempDir(), "out.pptx")
		return func() error {
			_, err := Run(path, plan, Options{Out: out})
			return err
		}, nil
	})
	laws.Scales(t, "pptx apply slide.reorder", func(n int) (func() error, error) {
		path, err := manySlides(t, n)
		if err != nil {
			return nil, err
		}
		plan := fmt.Appendf(nil, `{"ops": [{"op": "slide.reorder", "at": "slide%d", "to": "slide1", "position": "before"}]}`, n)
		out := filepath.Join(t.TempDir(), "out.pptx")
		return func() error {
			_, err := Run(path, plan, Options{Out: out})
			return err
		}, nil
	})
}

// manySlides builds the minimal deck with n slides: slide1 the minimal
// one, slides 2 to n one titled shape each on the same layout, each
// listed in the presentation, its relationships and the content types.
func manySlides(t *testing.T, n int) (string, error) {
	dir := filepath.Join(testdeck.Root(), "testdata", "decks")
	read := func(name string) (string, error) {
		b, err := os.ReadFile(filepath.Join(dir, filepath.FromSlash(name)))
		return string(b), err
	}
	ct, err := read("minimal/[Content_Types].xml")
	if err != nil {
		return "", err
	}
	pres, err := read("minimal/ppt/presentation.xml")
	if err != nil {
		return "", err
	}
	rels, err := read("minimal/ppt/_rels/presentation.xml.rels")
	if err != nil {
		return "", err
	}
	slide, err := read("slides/ppt/slides/slide4.xml")
	if err != nil {
		return "", err
	}
	slideRels, err := read("slides/ppt/slides/_rels/slide4.xml.rels")
	if err != nil {
		return "", err
	}
	var ov, ids, rs strings.Builder
	over := map[string][]byte{}
	for i := 2; i <= n; i++ {
		fmt.Fprintf(&ov, `<Override PartName="/ppt/slides/slide%d.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slide+xml"/>`, i)
		fmt.Fprintf(&ids, `<p:sldId id="%d" r:id="rIdS%d"/>`, 255+i, i)
		fmt.Fprintf(&rs, `<Relationship Id="rIdS%d" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide%d.xml"/>`, i, i)
		over[fmt.Sprintf("ppt/slides/slide%d.xml", i)] = []byte(slide)
		over[fmt.Sprintf("ppt/slides/_rels/slide%d.xml.rels", i)] = []byte(slideRels)
	}
	over["[Content_Types].xml"] = []byte(strings.Replace(ct, "</Types>", ov.String()+"</Types>", 1))
	over["ppt/presentation.xml"] = []byte(strings.Replace(pres, "</p:sldIdLst>", ids.String()+"</p:sldIdLst>", 1))
	over["ppt/_rels/presentation.xml.rels"] = []byte(strings.Replace(rels, "</Relationships>", rs.String()+"</Relationships>", 1))
	return testdeck.MinimalWith(t, over), nil
}

// notedSlides builds the notes fixture (testdeck.Notes) with slides 5
// to n added, each a copy of slide4 with a notes slide of its own (a
// copy of slide2's), listed in the presentation, its relationships and
// the content types.
func notedSlides(t *testing.T, n int) string {
	all := map[string][]byte{}
	for name, b := range deckParts(t, testdeck.Notes(t)) {
		all[strings.TrimPrefix(name, "/")] = []byte(b)
	}
	slide, notes := string(all["ppt/slides/slide4.xml"]), string(all["ppt/notesSlides/notesSlide1.xml"])
	var ov, ids, rs strings.Builder
	for i := 5; i <= n; i++ {
		fmt.Fprintf(&ov, `<Override PartName="/ppt/slides/slide%d.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slide+xml"/><Override PartName="/ppt/notesSlides/notesSlide%d.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.notesSlide+xml"/>`, i, i+10)
		fmt.Fprintf(&ids, `<p:sldId id="%d" r:id="rIdS%d"/>`, 255+i, i)
		fmt.Fprintf(&rs, `<Relationship Id="rIdS%d" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide%d.xml"/>`, i, i)
		all[fmt.Sprintf("ppt/slides/slide%d.xml", i)] = []byte(slide)
		all[fmt.Sprintf("ppt/slides/_rels/slide%d.xml.rels", i)] = fmt.Appendf(nil, `<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesSlide" Target="../notesSlides/notesSlide%d.xml"/></Relationships>`, i+10)
		all[fmt.Sprintf("ppt/notesSlides/notesSlide%d.xml", i+10)] = []byte(notes)
		all[fmt.Sprintf("ppt/notesSlides/_rels/notesSlide%d.xml.rels", i+10)] = fmt.Appendf(nil, `<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesMaster" Target="../notesMasters/notesMaster1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="../slides/slide%d.xml"/></Relationships>`, i)
	}
	all["[Content_Types].xml"] = []byte(strings.Replace(string(all["[Content_Types].xml"]), "</Types>", ov.String()+"</Types>", 1))
	all["ppt/presentation.xml"] = []byte(strings.Replace(string(all["ppt/presentation.xml"]), "</p:sldIdLst>", ids.String()+"</p:sldIdLst>", 1))
	all["ppt/_rels/presentation.xml.rels"] = []byte(strings.Replace(string(all["ppt/_rels/presentation.xml.rels"]), "</Relationships>", rs.String()+"</Relationships>", 1))
	return testdeck.MinimalWith(t, all)
}
