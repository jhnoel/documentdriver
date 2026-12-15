package apply

import (
	"fmt"
	"math"
	"math/rand/v2"
	"path/filepath"
	"slices"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/geom"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/vsdx/model"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// Visio is not available to these laws: that Visio opens the outputs
// and keeps the ends vsdx moved onto their sites is unverified.

// followTolerance is how far, in view points, a followed end may be
// from its site: 1e-6 in.
const followTolerance = 72e-6

// followValue is a glue target as the follow suite sees it: its box,
// and the point-glued ends of other connectors on it, each "on" when
// the end is on its site (within followTolerance) or "off". member
// (not shown) marks a group member: its first move replaces its
// group-size formulas with values (hunt2 finding 5), so its undo pair
// restores what read shows, not the bytes (Sticky).
type followValue struct {
	box    [4]float64
	ends   string
	member bool
}

// followGlued returns, for the object id on page, the connector ends
// point-glued to it: "<connector> <from|to> on|off" in page order,
// and the stored IDs of those connectors.
func followGlued(page *model.Page, id string) (string, []uint32) {
	shapeID := lawShapeIDOf(id)
	byID := map[string]*model.Object{}
	for _, o := range page.Objects {
		byID[o.ID] = o
	}
	target := byID[id]
	var ends []string
	var conns []uint32
	for _, o := range page.Objects {
		for _, e := range []struct {
			name string
			glue string
			pt   *geom.Pt
		}{{"from", o.FromGlue, o.From}, {"to", o.ToGlue, o.To}} {
			g, n, ok := followPointGlue(e.glue)
			if !ok || g != shapeID || target == nil || e.pt == nil {
				continue
			}
			state := "off"
			for _, s := range target.Sites {
				if s.N == n && math.Hypot(s.Pt.X-e.pt.X, s.Pt.Y-e.pt.Y) <= followTolerance {
					state = "on"
				}
			}
			ends = append(ends, o.ID+" "+e.name+" "+state)
			if !slices.Contains(conns, lawShapeIDOf(o.ID)) {
				conns = append(conns, lawShapeIDOf(o.ID))
			}
		}
	}
	return strings.Join(ends, ", "), conns
}

// followPointGlue decodes a point glue as read shows it ("s12:3")
// into the target's stored ID and the point; anything else is false.
func followPointGlue(glue string) (uint32, int, bool) {
	head, pt, ok := strings.Cut(glue, ":")
	if !ok || !strings.HasPrefix(head, "s") {
		return 0, 0, false
	}
	id, err := strconv.ParseUint(head[1:], 10, 32)
	n, err2 := strconv.Atoi(pt)
	if err != nil || err2 != nil {
		return 0, 0, false
	}
	return uint32(id), n, true
}

// followAsksNothing reports whether moving the shape addr of the
// drawing at path by 1 pt applies and leaves nothing for Visio
// (no stale-values hazard): its glued ends all follow, so the plan
// changes only the page part. It is a dry run.
func followAsksNothing(path, addr string) bool {
	res, err := Run(path, &ops.Plan{Ops: []ops.Spec{&ops.ObjectMoveSpec{At: addr, DX: 1}}}, Options{DryRun: true})
	if err != nil {
		return false
	}
	for _, h := range res.Hazards {
		if h.Kind == "stale-values" {
			return false
		}
	}
	return true
}

// followSuite is the glue-follow suite: its targets are the shapes
// and groups with point-glued connector ends on them whose move
// asks Visio for nothing (every end follows), its value their box
// with those ends' on-site state; object.set box varies the box by
// +-1 pt and every end must read back on its site; the undo pair is
// object.move by d then -d (move then move again), which must
// restore the bytes: the followed ends included. A target's
// address carries its connectors' IDs after "#", which it owns with
// the shape.
func followSuite() *laws.Suite[followValue] {
	return &laws.Suite[followValue]{
		Name: "glue-follow",
		Read: func(path string) ([]laws.Value[followValue], error) {
			pages, err := lawPages(path)
			if err != nil {
				return nil, err
			}
			var out []laws.Value[followValue]
			for _, lp := range pages {
				if lp.scaled {
					continue
				}
				dup := lawDuplicateIDs(lp)
				for _, o := range lp.page.Objects {
					if o.Box == nil || (o.Kind != model.Shape && o.Kind != model.Group) || dup[lawShapeIDOf(o.ID)] {
						continue
					}
					ends, conns := followGlued(lp.page, o.ID)
					if o.Kind == model.Group {
						for _, c := range lp.page.Objects {
							if c.Parent == o.ID {
								e, cs := followGlued(lp.page, c.ID)
								if e != "" {
									ends = strings.TrimPrefix(ends+", "+e, ", ")
									conns = append(conns, cs...)
								}
							}
						}
					}
					if ends == "" || !followAsksNothing(path, o.ID) {
						continue
					}
					ids := make([]string, len(conns))
					for i, c := range conns {
						ids[i] = strconv.FormatUint(uint64(c), 10)
					}
					out = append(out, laws.Value[followValue]{
						Target: laws.Target{Part: lp.part, Addr: o.ID + "#" + strings.Join(ids, ",")},
						V:      followValue{box: [4]float64{o.Box.X, o.Box.Y, o.Box.W, o.Box.H}, ends: ends, member: o.Parent != ""},
					})
				}
			}
			return out, nil
		},
		Show: func(v followValue) string {
			return fmt.Sprintf("[%s %s %s %s] %s", geom.FormatNum(v.box[0]), geom.FormatNum(v.box[1]), geom.FormatNum(v.box[2]), geom.FormatNum(v.box[3]), v.ends)
		},
		Set: func(t laws.Target, v followValue) laws.Op {
			return &ops.ObjectSetSpec{At: lawShapeAddr(t.Addr), Box: []float64{v.box[0], v.box[1], v.box[2], v.box[3]}}
		},
		Vary: func(rng *rand.Rand, _ laws.Target, cur followValue) followValue {
			d := 1.0
			if rng.IntN(2) == 0 {
				d = -1
			}
			cur.box[0] += d
			cur.ends = strings.ReplaceAll(cur.ends, " off", " on")
			return cur
		},
		Apply:   lawApply,
		Refused: lawRefused,
		Units:   glueUnits{},
		Owns:    followOwns,
		Fail:    lawFail,
		Undo: func(rng *rand.Rand, t laws.Target) (laws.Op, laws.Op) {
			dx := float64(rng.IntN(2000)-1000) / 100
			dy := float64(rng.IntN(2000)-1000) / 100
			mv := func(x, y float64) laws.Op { return &ops.ObjectMoveSpec{At: lawShapeAddr(t.Addr), DX: x, DY: y} }
			return mv(dx, dy), mv(-dx, -dy)
		},
		Sticky: func(v laws.Value[followValue]) bool { return v.V.member },
		Budget: 3,
	}
}

// followOwns reports whether unit e belongs to a follow target: the
// target's own Shape unit (a group holds its children) and the Shape
// units of the connectors named after "#" in its address. The
// Connects container is never owned: follow keeps every Connect row.
func followOwns(t laws.Target, e *tree.Node) bool {
	if lawOwnsShape(t, e) {
		return true
	}
	if e == nil || e.Kind() != tree.ElementNode || e.Local() != vsd.ElemShape {
		return false
	}
	_, ids, _ := strings.Cut(t.Addr, "#")
	id, _ := e.Attr("ID")
	return id != "" && slices.Contains(strings.Split(ids, ","), id)
}

// followGroupDrawing builds a drawing with a group of two rectangles
// and, outside it, a third rectangle and two straight connectors
// point-glued to the group's children, and returns its path.
func followGroupDrawing(t *testing.T) string {
	t.Helper()
	out := filepath.Join(t.TempDir(), "group.vsdx")
	_, err := Run(vsdxtest.Blank(t), &ops.Plan{Ops: []ops.Spec{
		&ops.ObjectAddSpec{At: "page0", Geom: "rect", Box: []float64{144, 72, 72, 36}, As: "p"},
		&ops.ObjectAddSpec{At: "page0", Geom: "rect", Box: []float64{144, 216, 72, 36}, As: "q"},
		&ops.ObjectAddSpec{At: "page0", Geom: "rect", Box: []float64{360, 144, 72, 36}, As: "r"},
		&ops.ObjectAddSpec{At: "page0", Kind: "connector", FromGlue: "$p:2", ToGlue: "$r:4"},
		&ops.ObjectAddSpec{At: "page0", Kind: "connector", FromGlue: "$r:3", ToGlue: "$q:2"},
		&ops.GroupCreateSpec{At: []string{"$p", "$q"}},
	}}, Options{Out: out})
	if err != nil {
		t.Fatalf("building the group drawing: %v", err)
	}
	return out
}

// TestLawsGlueFollow runs the glue-follow suite's five laws (identity,
// inverse with every end on its site and only the target and its
// connectors changed, atomicity, sequencing with the move-then-move
// undo pair) on V5 and on a drawing with a group whose children are
// glue targets, and requires targets on both.
func TestLawsGlueFollow(t *testing.T) {
	for _, tc := range []struct {
		name string
		path func(t *testing.T) string
	}{
		{"v5-glue", func(t *testing.T) string { return vsdxtest.Fixture(t, "v5-glue") }},
		{"group", followGroupDrawing},
	} {
		t.Run(tc.name, func(t *testing.T) {
			var rep laws.Report
			followSuite().Check(t, tc.path(t), 41, &rep)
			t.Logf("glue-follow: %s", rep.String())
			if rep.Targets == 0 || rep.InverseOK == 0 || rep.UndoPlans == 0 {
				t.Errorf("glue-follow on %s exercised too little: %s", tc.name, rep.String())
			}
		})
	}
}
