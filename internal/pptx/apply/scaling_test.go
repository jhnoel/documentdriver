package apply

import (
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/pptx/model"
	"github.com/jhnoel/documentdriver/internal/pptx/view"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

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
	laws.Scales(t, "pptx apply object.set", func(n int) (func() error, error) {
		path := deck(n)
		plan := fmt.Appendf(nil, `{"ops": [{"op": "object.set", "at": "slide1/s%d", "rot": 15}]}`, n/2)
		out := filepath.Join(t.TempDir(), "out.pptx")
		return func() error {
			_, err := Run(path, plan, Options{Out: out})
			return err
		}, nil
	})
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
