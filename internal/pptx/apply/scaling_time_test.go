package apply

import (
	"fmt"
	"path/filepath"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/pptx/model"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// slidePart is a part whose root is the PresentationML element root, with
// the objects in its shape tree.
func slidePart(root, objects string) []byte {
	return []byte(`<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` +
		`<p:` + root + ` xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">` +
		`<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>` + objects +
		`</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:` + root + `>`)
}

// TestScalingPlaceholders reads a slide of n placeholders, each of which
// inherits from one of the n of its layout.
func TestScalingPlaceholders(t *testing.T) {
	setup := func(n int) (func() error, error) {
		var b strings.Builder
		for i := range n {
			fmt.Fprintf(&b, `<p:sp><p:nvSpPr><p:cNvPr id="%d" name="p"/><p:cNvSpPr/><p:nvPr><p:ph type="body" idx="%d"/></p:nvPr></p:nvSpPr><p:spPr/></p:sp>`, i+2, i+10)
		}
		path := testdeck.MinimalWith(t, map[string][]byte{
			"ppt/slides/slide1.xml":             slidePart("sld", b.String()),
			"ppt/slideLayouts/slideLayout1.xml": slidePart("sldLayout", b.String()),
		})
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
			_, err = d.ReadSlide("/ppt/slides/slide1.xml")
			return err
		}, nil
	}
	laws.Scales(t, "pptx read placeholders", setup)
	laws.TimeScales(t, "pptx read placeholders", setup)
}

// applying is the operation op on the only slide of a deck, which holds
// objects.
func applying(t *testing.T, objects, op string) func() error {
	path := testdeck.MinimalWith(t, map[string][]byte{"ppt/slides/slide1.xml": slidePart("sld", objects)})
	out := filepath.Join(t.TempDir(), "out.pptx")
	return func() error {
		_, err := Run(path, []byte(`{"ops": [`+op+`]}`), Options{Out: out})
		return err
	}
}

// boxes are n rectangles with the ids from 3 up.
func boxes(n int) string {
	var b strings.Builder
	for i := range n {
		fmt.Fprintf(&b, `<p:sp><p:nvSpPr><p:cNvPr id="%d" name="b"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="%d" y="0"/><a:ext cx="12700" cy="12700"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:sp>`, i+3, i*12700)
	}
	return b.String()
}

// TestScalingGroupMembers makes a group of the n objects of a slide, and
// dissolves and copies a group of n.
func TestScalingGroupMembers(t *testing.T) {
	group := func(n int) string {
		return `<p:grpSp><p:nvGrpSpPr><p:cNvPr id="2" name="g"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="25400000" cy="25400"/><a:chOff x="0" y="0"/><a:chExt cx="12700000" cy="12700"/></a:xfrm></p:grpSpPr>` + boxes(n) + `</p:grpSp>`
	}
	for _, op := range []struct {
		name  string
		setup func(n int) (func() error, error)
	}{
		{"group.create", func(n int) (func() error, error) {
			at := make([]string, n)
			for i := range at {
				at[i] = fmt.Sprintf(`"slide1/s%d"`, i+3)
			}
			return applying(t, boxes(n), `{"op": "group.create", "at": [`+strings.Join(at, ", ")+`], "name": "g"}`), nil
		}},
		{"group.ungroup", func(n int) (func() error, error) {
			return applying(t, group(n), `{"op": "group.ungroup", "at": "slide1/s2"}`), nil
		}},
		{"object.duplicate", func(n int) (func() error, error) {
			return applying(t, group(n), `{"op": "object.duplicate", "at": "slide1/s2", "as": "copy"}`), nil
		}},
	} {
		laws.Scales(t, "pptx apply "+op.name+" of a group", op.setup)
		laws.TimeScales(t, "pptx apply "+op.name+" of a group", op.setup)
	}
}

// TestScalingAdjustments sets n adjust values, new ones and then those.
func TestScalingAdjustments(t *testing.T) {
	setup := func(n int) (func() error, error) {
		adj := func(add int) string {
			var b strings.Builder
			for i := range n {
				fmt.Fprintf(&b, `, "g%d": %d`, i, i+add)
			}
			return `{"op": "object.set", "at": "slide1/s3", "adj": {` + b.String()[2:] + `}}`
		}
		return applying(t, boxes(1), adj(0)+", "+adj(1)), nil
	}
	laws.Scales(t, "pptx apply object.set adj", setup)
	laws.TimeScales(t, "pptx apply object.set adj", setup)
}

// TestScalingNewText gives a shape a text of n paragraphs, and a text of n
// links with a target each.
func TestScalingNewText(t *testing.T) {
	shape := `<p:sp><p:nvSpPr><p:cNvPr id="3" name="t"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:pPr algn="ctr"/><a:r><a:t>Old</a:t></a:r></a:p></p:txBody></p:sp>`
	for _, x := range []struct{ name, html string }{
		{"paragraphs", "<p>New %d</p>"},
		{"links", "<p><a href='https://example.com/%d'>New %d</a></p>"},
	} {
		setup := func(n int) (func() error, error) {
			var b strings.Builder
			for i := range n {
				b.WriteString(strings.ReplaceAll(x.html, "%d", strconv.Itoa(i)))
			}
			return applying(t, shape, `{"op": "text.set", "at": "slide1/s3", "html": "`+b.String()+`"}`), nil
		}
		laws.Scales(t, "pptx apply text.set "+x.name, setup)
		laws.TimeScales(t, "pptx apply text.set "+x.name, setup)
	}
}

// TestScalingReplaceAll replaces the n matches in one run.
func TestScalingReplaceAll(t *testing.T) {
	setup := func(n int) (func() error, error) {
		shape := `<p:sp><p:nvSpPr><p:cNvPr id="3" name="t"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>` + strings.Repeat("one two ", n) + `</a:t></a:r></a:p></p:txBody></p:sp>`
		return applying(t, shape, `{"op": "text.replace", "at": "slide1/s3", "select": "two", "with": "three", "all": true}`), nil
	}
	laws.Scales(t, "pptx apply text.replace all", setup)
	laws.TimeScales(t, "pptx apply text.replace all", setup)
}
