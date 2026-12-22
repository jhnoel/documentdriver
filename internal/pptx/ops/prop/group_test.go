package prop

import (
	"errors"
	"fmt"
	"testing"

	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// TestFitFramesKeepsExtents: a frame whose extent would round to 0 while
// the children have one is refused; an extent that was 0, or that the
// children do not have, stays 0.
func TestFitFramesKeepsExtents(t *testing.T) {
	const slide = `<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>` +
		`<p:grpSp><p:nvGrpSpPr><p:cNvPr id="2" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="%d" cy="%d"/><a:chOff x="0" y="0"/><a:chExt cx="4000000" cy="9000000000000"/></a:xfrm></p:grpSpPr>` +
		`<p:sp><p:nvSpPr><p:cNvPr id="3" name=""/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1000000" cy="%d"/></a:xfrm></p:spPr></p:sp></p:grpSp></p:spTree></p:cSld></p:sld>`
	for _, c := range []struct {
		w, h, child int
		refused     bool
	}{
		{4000000, 3000000, 1000000, true},
		{4000000, 3000000, 0, false},
		{4000000, 0, 1000000, false},
		{4000000, 9000000, 1000000, false},
	} {
		deck := testdeck.MinimalWith(t, map[string][]byte{"ppt/slides/slide1.xml": fmt.Appendf(nil, slide, c.w, c.h, c.child)})
		_, w := open(t, deck)
		_, _, err := FitFrames(handle(t, w, "slide1#2"))
		if refused := errors.Is(err, ErrInexpressible); refused != c.refused || err != nil && !refused {
			t.Errorf("FitFrames of %+v: %v", c, err)
		}
	}
}
