package apply

import (
	"fmt"
	"math/rand/v2"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/geom"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/vsdx/edit"
	"github.com/jhnoel/documentdriver/internal/vsdx/model"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// lineEndValue is one line end as read shows it: its arrow ("none"
// when read shows no end) and its size when shown.
type lineEndValue struct {
	arrow   string
	size    float64
	hasSize bool
}

// lineEndsValue is a connector's begin and end.
type lineEndsValue struct {
	begin, end lineEndValue
}

// lawLineEnd returns e in the suite's form; nil is "none".
func lawLineEnd(e *model.LineEnd) lineEndValue {
	if e == nil {
		return lineEndValue{arrow: "none"}
	}
	return lineEndValue{arrow: e.Arrow, size: e.Size, hasSize: e.HasSize}
}

// lawLineEndSpec returns v as a plan's line end, its size only when
// shown.
func lawLineEndSpec(v lineEndValue) *ops.LineEndSpec {
	s := &ops.LineEndSpec{Arrow: v.arrow}
	if v.hasSize {
		sz := v.size
		s.Size = &sz
	}
	return s
}

// lawLineEndsOmitted reports whether read omits a line end of o (a
// themed or non-numeric arrow), which the suite cannot send back.
func lawLineEndsOmitted(o *model.Object) bool {
	for _, om := range o.Omitted {
		if strings.HasPrefix(om.Prop, "line.begin") || strings.HasPrefix(om.Prop, "line.end") {
			return true
		}
	}
	return false
}

// lawVaryArrow returns a built-in arrow 1 to vsd.ArrowMax other than
// the one cur stores, in read's form (the contract's name for 4 and
// 5).
func lawVaryArrow(rng *rand.Rand, cur string) string {
	stored, _ := vsd.ArrowStored(cur)
	for {
		ix := strconv.Itoa(1 + rng.IntN(vsd.ArrowMax))
		if ix == stored {
			continue
		}
		if name, named := vsd.ArrowNames[ix]; named {
			return name
		}
		return ix
	}
}

// lineEndsSuite is the line ends suite: object.set line.begin and
// line.end on every connector whose line is not "none" and whose ends
// read derives, its value the two ends read shows ("none" for no
// end), varied to other built-in arrows 1 to 45 with the size kept.
func lineEndsSuite() *laws.Suite[lineEndsValue] {
	return &laws.Suite[lineEndsValue]{
		Name: "line-ends",
		Read: func(path string) ([]laws.Value[lineEndsValue], error) {
			pages, err := lawPages(path)
			if err != nil {
				return nil, err
			}
			var out []laws.Value[lineEndsValue]
			for _, lp := range pages {
				for _, o := range lp.page.Objects {
					if o.Kind != model.Connector || (o.Line != nil && o.Line.None) || lawLineEndsOmitted(o) {
						continue
					}
					var v lineEndsValue
					if o.Line != nil {
						v = lineEndsValue{begin: lawLineEnd(o.Line.Begin), end: lawLineEnd(o.Line.End)}
					} else {
						v = lineEndsValue{begin: lawLineEnd(nil), end: lawLineEnd(nil)}
					}
					out = append(out, laws.Value[lineEndsValue]{Target: laws.Target{Part: lp.part, Addr: o.ID}, V: v})
				}
			}
			return out, nil
		},
		Show: func(v lineEndsValue) string {
			show := func(e lineEndValue) string {
				if !e.hasSize {
					return e.arrow
				}
				return e.arrow + "/" + geom.FormatNum(e.size)
			}
			return fmt.Sprintf("begin=%s end=%s", show(v.begin), show(v.end))
		},
		Set: func(t laws.Target, v lineEndsValue) laws.Op {
			return &ops.ObjectSetSpec{At: t.Addr, Line: &ops.LineSpec{Begin: lawLineEndSpec(v.begin), End: lawLineEndSpec(v.end)}}
		},
		Vary: func(rng *rand.Rand, _ laws.Target, cur lineEndsValue) lineEndsValue {
			out := cur
			out.begin.arrow = lawVaryArrow(rng, cur.begin.arrow)
			out.end.arrow = lawVaryArrow(rng, cur.end.arrow)
			return out
		},
		Apply:   lawApply,
		Refused: lawRefused,
		Units:   edit.Units(),
		Owns:    lawOwnsShape,
		Fail:    lawFail,
		Budget:  3,
	}
}

// TestLawsLineEnds runs the line ends suite (also a TestLawsWrite
// suite over V1 to V17, whose only connectors are v5-glue's, with no
// arrows) on v5-glue with arrows stored on its connector s3
// (BeginArrow 13, and EndArrow 5 with size 3), requiring varied ends
// read back.
func TestLawsLineEnds(t *testing.T) {
	src := vsdxtest.Patched(t, "v5-glue", map[string][2]string{
		"visio/pages/page1.xml": {
			"<Cell N='EndY' V='9'/><Cell N='ObjType' V='2'/><Section N='Geometry' IX='0'><Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='2'><Cell N='X' V='2' F='Width'/>",
			"<Cell N='EndY' V='9'/><Cell N='ObjType' V='2'/><Cell N='BeginArrow' V='13'/><Cell N='EndArrow' V='5'/><Cell N='EndArrowSize' V='3'/><Section N='Geometry' IX='0'><Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='2'><Cell N='X' V='2' F='Width'/>",
		},
	})
	var rep laws.Report
	lineEndsSuite().Check(t, src, 32, &rep)
	t.Logf("v5-glue with arrows: %s", rep.String())
	if rep.Targets == 0 || rep.InverseOK == 0 {
		t.Errorf("%s: want targets and varied ends read back", rep.String())
	}
}
