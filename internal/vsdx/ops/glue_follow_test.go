package ops_test

import (
	"math"
	"os"
	"path/filepath"
	"slices"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/plan"
	"github.com/jhnoel/documentdriver/internal/vsdx/apply"
	"github.com/jhnoel/documentdriver/internal/vsdx/model"
	"github.com/jhnoel/documentdriver/internal/vsdx/read"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// Visio is not available to these tests: that Visio opens the
// outputs and keeps the followed ends where vsdx put them (without
// recalculating them elsewhere) is unverified. LibreOffice and the
// read model only show that the cached values are consistent.

// followModel reads page0 of the drawing at path with full detail
// (objects with their sites), failing the test on an error.
func followModel(t *testing.T, path string) *model.Page {
	t.Helper()
	b, err := os.ReadFile(path)
	if err != nil {
		t.Fatalf("read %s: %v", path, err)
	}
	page, err := read.PageModel(b, "page0", read.Options{Detail: "full"})
	if err != nil {
		t.Fatalf("read.PageModel: %v", err)
	}
	return page
}

// followObject returns the object with address id on page, failing
// the test when there is none.
func followObject(t *testing.T, page *model.Page, id string) *model.Object {
	t.Helper()
	for _, o := range page.Objects {
		if o.ID == id {
			return o
		}
	}
	t.Fatalf("no object %s", id)
	return nil
}

// followSite returns site n of the object id on page, failing the
// test when the object or the site is missing.
func followSite(t *testing.T, page *model.Page, id string, n int) [2]float64 {
	t.Helper()
	for _, s := range followObject(t, page, id).Sites {
		if s.N == n {
			return [2]float64{s.Pt.X, s.Pt.Y}
		}
	}
	t.Fatalf("%s has no site %d", id, n)
	return [2]float64{}
}

// followEnd checks one connector end of the page against want, in
// view points, to 1e-6 in.
func followEnd(t *testing.T, page *model.Page, id, end string, want [2]float64) {
	t.Helper()
	o := followObject(t, page, id)
	p := o.From
	if end == "to" {
		p = o.To
	}
	if p == nil {
		t.Fatalf("%s %s: no end", id, end)
	}
	if math.Hypot(p.X-want[0], p.Y-want[1]) > 72e-6 {
		t.Errorf("%s %s = (%v, %v), want (%v, %v)", id, end, p.X, p.Y, want[0], want[1])
	}
}

// followHazard returns the result's hazard of kind, or nil.
func followHazard(res *plan.Result, kind string) *plan.Hazard {
	for i := range res.Hazards {
		if res.Hazards[i].Kind == kind {
			return &res.Hazards[i]
		}
	}
	return nil
}

// followStaleConnector reports whether the page shows a
// stale-connector hazard on the connector id.
func followStaleConnector(page *model.Page, id string) bool {
	for _, h := range page.Hazards {
		if h.Kind == "stale-connector" && h.ID == id {
			return true
		}
	}
	return false
}

// followApply applies the plan text to path, writing a new file,
// and returns the result and the output path.
func followApply(t *testing.T, path, planText string) (*plan.Result, string) {
	t.Helper()
	out := filepath.Join(t.TempDir(), "out.vsdx")
	res, err := apply.Run(path, parsePlan(t, planText), apply.Options{Out: out})
	if err != nil {
		t.Fatalf("Run %s: %v", planText, err)
	}
	return res, out
}

// TestGlueFollowMoveV5 checks the follow row on V5: object.move s2
// by 72 pt moves s3's end (point glue s2:1, site (0, 0.25) of s2)
// from (4.5, 9) to (5.5, 9) in, view [396,144]; s3's begin, glued
// to the unmoved s1, stays at [180,144]; s3 is in changed, keeps
// to_glue s2:1 and its Connect row, stores EndX 5.5 with PinX 4 and
// Width 3 re-evaluated, and has no stale-connector; nothing is left
// for Visio to recalculate, so there is no stale-values hazard.
func TestGlueFollowMoveV5(t *testing.T) {
	path := vsdxtest.Fixture(t, "v5-glue")
	res, out := followApply(t, path, `{"ops":[{"op":"object.move","at":"page0/s2","dx":72}]}`)
	page := followModel(t, out)
	followEnd(t, page, "page0/s3", "to", [2]float64{396, 144})
	followEnd(t, page, "page0/s3", "from", [2]float64{180, 144})
	followEnd(t, page, "page0/s3", "to", followSite(t, page, "page0/s2", 1))
	if s3 := followObject(t, page, "page0/s3"); s3.ToGlue != "s2:1" || s3.FromGlue != "s1" {
		t.Errorf("s3 glue = %q %q, want s1 s2:1", s3.FromGlue, s3.ToGlue)
	}
	if followStaleConnector(page, "page0/s3") {
		t.Errorf("s3 is still stale-connector: %+v", page.Hazards)
	}
	if h := followHazard(res, "stale-values"); h != nil {
		t.Errorf("stale-values %q, want none (every end moved)", h.Detail)
	}
	var changed []string
	for _, raw := range res.Changed {
		changed = append(changed, string(raw))
	}
	if !slices.ContainsFunc(changed, func(s string) bool { return strings.Contains(s, `"page0/s3"`) }) {
		t.Errorf("changed = %v, want page0/s3 among them", changed)
	}
	xml := shapeXML(t, out, "page0/s3")
	for _, want := range []string{"N='EndX' V='5.5'", "N='PinX' V='4' F='(BeginX+EndX)/2'", "N='Width' V='3' F='SQRT((EndX-BeginX)^2+(EndY-BeginY)^2)'", "N='BeginX' V='2.5'"} {
		if !strings.Contains(xml, want) {
			t.Errorf("s3 does not store %s: %s", want, xml)
		}
	}
	checkNoNewFindings(t, path, out)
}

// TestGlueFollowMoveV5Begin checks the begin rows: object.move s1 by
// 72 pt moves s5's begin (point glue s1:1, site (1, 0.25)) onto the
// site, view [252,144], so s5's pre-existing stale-connector (80.5
// pt) is gone; s3's begin, whole-shape glue to s1, is left where it
// was and named in stale-values with its reason.
func TestGlueFollowMoveV5Begin(t *testing.T) {
	path := vsdxtest.Fixture(t, "v5-glue")
	res, out := followApply(t, path, `{"ops":[{"op":"object.move","at":"page0/s1","dx":72}]}`)
	page := followModel(t, out)
	followEnd(t, page, "page0/s5", "from", [2]float64{252, 144})
	followEnd(t, page, "page0/s5", "from", followSite(t, page, "page0/s1", 1))
	followEnd(t, page, "page0/s5", "to", [2]float64{216, 288})
	followEnd(t, page, "page0/s3", "from", [2]float64{180, 144})
	if followStaleConnector(page, "page0/s5") {
		t.Errorf("s5 is still stale-connector: %+v", page.Hazards)
	}
	h := followHazard(res, "stale-values")
	if h == nil || !strings.Contains(h.Detail, "page0/s3 begin left stale (stale-connector: whole-shape glue)") {
		t.Errorf("stale-values = %+v, want it to name page0/s3 begin left stale (whole-shape glue)", h)
	}
	if h != nil && strings.Contains(h.Detail, "page0/s5") {
		t.Errorf("stale-values %q names page0/s5, which followed", h.Detail)
	}
	checkNoNewFindings(t, path, out)
}

// TestGlueFollowSetTransform checks object.set on V5 s2 (site 1 at
// local (0, 0.25), LocPin (0.5, 0.25), pin (5, 9) in): rot 90
// (Angle -pi/2) puts the site at (5, 9.5) in, view [360,108];
// flip_h puts it at (5.5, 9), view [396,144]; box [324,126,144,72]
// (Width 2, Height 1, pin (5.5, 8.75), the constant site kept) puts
// it at (4.5, 8.5), view [324,180]. Each time s3's end is on the
// site read shows and not stale-connector.
func TestGlueFollowSetTransform(t *testing.T) {
	for _, tc := range []struct {
		name, plan string
		want       [2]float64
	}{
		{"rot", `{"ops":[{"op":"object.set","at":"page0/s2","rot":90}]}`, [2]float64{360, 108}},
		{"flip", `{"ops":[{"op":"object.set","at":"page0/s2","flip_h":true}]}`, [2]float64{396, 144}},
		{"box", `{"ops":[{"op":"object.set","at":"page0/s2","box":[324,126,144,72]}]}`, [2]float64{324, 180}},
	} {
		t.Run(tc.name, func(t *testing.T) {
			path := vsdxtest.Fixture(t, "v5-glue")
			_, out := followApply(t, path, tc.plan)
			page := followModel(t, out)
			followEnd(t, page, "page0/s3", "to", tc.want)
			followEnd(t, page, "page0/s3", "to", followSite(t, page, "page0/s2", 1))
			followEnd(t, page, "page0/s3", "from", [2]float64{180, 144})
			if followStaleConnector(page, "page0/s3") {
				t.Errorf("s3 is still stale-connector: %+v", page.Hazards)
			}
			checkNoNewFindings(t, path, out)
		})
	}
}

// TestGlueFollowLeftStale checks the ends followGlue leaves where
// they were, each named in stale-values with its reason and still
// stale-connector in read: s3 with a routed Geometry1 (a third row)
// is "route geometry"; s3 whose EndX formula names another point
// (Connections.X2) than its Connect row is "end formula is not the
// glue its Connect row names".
func TestGlueFollowLeftStale(t *testing.T) {
	const page1 = "visio/pages/page1.xml"
	for _, tc := range []struct {
		name   string
		edit   [2]string
		reason string
	}{
		{"route", [2]string{
			"<Row T='LineTo' IX='2'><Cell N='X' V='2' F='Width'/><Cell N='Y' V='0'/></Row>",
			"<Row T='LineTo' IX='2'><Cell N='X' V='1'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='3'><Cell N='X' V='2' F='Width'/><Cell N='Y' V='0'/></Row>",
		}, "route geometry"},
		{"formula", [2]string{
			"<Cell N='EndX' V='4.5'/>",
			"<Cell N='EndX' V='4.5' F='PAR(PNT(Sheet.2!Connections.X2,Sheet.2!Connections.Y2))'/>",
		}, "end formula is not the glue its Connect row names"},
	} {
		t.Run(tc.name, func(t *testing.T) {
			path := vsdxtest.Patched(t, "v5-glue", map[string][2]string{page1: tc.edit})
			res, out := followApply(t, path, `{"ops":[{"op":"object.move","at":"page0/s2","dx":72}]}`)
			want := "page0/s3 end left stale (stale-connector: " + tc.reason + ")"
			if h := followHazard(res, "stale-values"); h == nil || !strings.Contains(h.Detail, want) {
				t.Errorf("stale-values = %+v, want it to name %q", h, want)
			}
			page := followModel(t, out)
			followEnd(t, page, "page0/s3", "to", [2]float64{324, 144})
			if !followStaleConnector(page, "page0/s3") {
				t.Errorf("s3 is not stale-connector: %+v", page.Hazards)
			}
		})
	}
}

// followGroupPlan builds a drawing with a group of two rectangles
// ($a at [72,72,72,72], $b at [288,72,72,72]) and, outside it, $c
// at [72,288,72,72] with a straight connector $k from $a:3 (a's
// bottom) to $c:1 (c's top).
const followGroupPlan = `{"ops":[
	{"op":"object.add","at":"page0","geom":"rect","box":[72,72,72,72],"as":"a"},
	{"op":"object.add","at":"page0","geom":"rect","box":[288,72,72,72],"as":"b"},
	{"op":"object.add","at":"page0","geom":"rect","box":[72,288,72,72],"as":"c"},
	{"op":"object.add","at":"page0","kind":"connector","from_glue":"$a:3","to_glue":"$c:1","as":"k"},
	{"op":"group.create","at":["$a","$b"],"as":"g"}]}`

// TestGlueFollowGroup checks that moving and resizing a group moves
// the ends glued to its child: object.move of the group by 72 pt
// puts $k's begin on $a's site 3, view [180,144]; object.set box
// doubling the group's width scales $a (Visio's group formulas) and
// puts $k's begin on $a's new site 3; $k's end stays on $c:1 at
// [108,288], and neither output has a stale-connector.
func TestGlueFollowGroup(t *testing.T) {
	res, src := followApply(t, vsdxtest.Blank(t), followGroupPlan)
	k, a, g := res.Aliases["k"], res.Aliases["a"], res.Aliases["g"]
	if k == "" || a == "" || g == "" {
		t.Fatalf("aliases %v", res.Aliases)
	}
	page := followModel(t, src)
	followEnd(t, page, k, "from", [2]float64{108, 144})
	gbox := followObject(t, page, g).Box
	for _, tc := range []struct {
		name, plan string
		want       [2]float64
		fixed      bool
	}{
		{"move", `{"ops":[{"op":"object.move","at":"` + g + `","dx":72}]}`, [2]float64{180, 144}, true},
		{"box", `{"ops":[{"op":"object.set","at":"` + g + `","box":[72,72,` + strconv.FormatFloat(gbox.W*2, 'f', -1, 64) + `,72]}]}`, [2]float64{}, false},
	} {
		t.Run(tc.name, func(t *testing.T) {
			res, out := followApply(t, src, tc.plan)
			page := followModel(t, out)
			if tc.fixed {
				followEnd(t, page, k, "from", tc.want)
			}
			followEnd(t, page, k, "from", followSite(t, page, a, 3))
			followEnd(t, page, k, "to", [2]float64{108, 288})
			if followStaleConnector(page, k) {
				t.Errorf("%s is still stale-connector: %+v", k, page.Hazards)
			}
			if h := followHazard(res, "stale-values"); h != nil && strings.Contains(h.Detail, "stale-connector") {
				t.Errorf("stale-values %q leaves an end stale", h.Detail)
			}
			checkNoNewFindings(t, src, out)
		})
	}
}

// TestGlueFollowConnectorInGroup checks the other direction: a
// connector grouped with its begin's target ($a:3) and glued at its
// end to $c:1 outside the group. Moving the group by 72 pt carries
// the begin with $a (view [180,144]) and puts the end back on $c's
// site 1, which did not move ([108,288]): the connector is in
// changed and not stale-connector.
func TestGlueFollowConnectorInGroup(t *testing.T) {
	res, src := followApply(t, vsdxtest.Blank(t), `{"ops":[
	{"op":"object.add","at":"page0","geom":"rect","box":[72,72,72,72],"as":"a"},
	{"op":"object.add","at":"page0","geom":"rect","box":[72,288,72,72],"as":"c"},
	{"op":"object.add","at":"page0","kind":"connector","from_glue":"$a:3","to_glue":"$c:1","as":"k"},
	{"op":"group.create","at":["$a","$k"],"as":"g"}]}`)
	k, c, g := res.Aliases["k"], res.Aliases["c"], res.Aliases["g"]
	res, out := followApply(t, src, `{"ops":[{"op":"object.move","at":"`+g+`","dx":72}]}`)
	page := followModel(t, out)
	followEnd(t, page, k, "from", [2]float64{180, 144})
	followEnd(t, page, k, "to", [2]float64{108, 288})
	followEnd(t, page, k, "to", followSite(t, page, c, 1))
	if followStaleConnector(page, k) {
		t.Errorf("%s is still stale-connector: %+v", k, page.Hazards)
	}
	found := false
	for _, raw := range res.Changed {
		if strings.Contains(string(raw), `"`+k+`"`) {
			found = true
		}
	}
	if !found {
		t.Errorf("changed %v, want %s among them", res.Changed, k)
	}
	checkNoNewFindings(t, src, out)
}
