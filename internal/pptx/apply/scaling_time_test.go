package apply

import (
	"fmt"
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
