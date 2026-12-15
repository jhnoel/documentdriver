package apply

import (
	"path/filepath"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/vsdx/model"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// groupMemberDrawing builds a drawing with two groups made by
// group.create, whose members' PinX, PinY, Width and Height are bound
// to their group's size (hunt2 finding 5): one plain, one rotated
// 30 degrees and flipped, and returns its path.
func groupMemberDrawing(t *testing.T) string {
	t.Helper()
	out := filepath.Join(t.TempDir(), "members.vsdx")
	rot, flip := 30.0, true
	_, err := Run(vsdxtest.Blank(t), &ops.Plan{Ops: []ops.Spec{
		&ops.ObjectAddSpec{At: "page0", Geom: "rect", Box: []float64{72, 72, 100, 50}, As: "a"},
		&ops.ObjectAddSpec{At: "page0", Geom: "ellipse", Box: []float64{200, 90, 60, 60}, As: "b"},
		&ops.GroupCreateSpec{At: []string{"$a", "$b"}, As: "g"},
		&ops.ObjectAddSpec{At: "page0", Geom: "rect", Box: []float64{100, 300, 80, 40}, As: "c"},
		&ops.ObjectAddSpec{At: "page0", Geom: "rect", Box: []float64{220, 340, 40, 90}, As: "d"},
		&ops.GroupCreateSpec{At: []string{"$c", "$d"}, As: "h"},
		&ops.ObjectSetSpec{At: "$h", Rot: &rot, FlipH: &flip},
	}}, Options{Out: out})
	if err != nil {
		t.Fatalf("building the group drawing: %v", err)
	}
	return out
}

// memberBoxSuite is the box suite restricted to group members: a
// member's first move or box replaces its group-size formulas with
// values (finding 5), so its undo pair restores what read shows but
// not the bytes, and every member is sticky.
func memberBoxSuite() *laws.Suite[boxValue] {
	return groupBoxSuite(true)
}

// groupBoxSuite is the box suite restricted to group members
// (members, sticky as memberBoxSuite says) or to the groups
// themselves (!members, not sticky: a group's box moved by +-1 pt in
// x writes only the group).
func groupBoxSuite(members bool) *laws.Suite[boxValue] {
	s := boxSuite()
	read := s.Read
	s.Read = func(path string) ([]laws.Value[boxValue], error) {
		vals, err := read(path)
		if err != nil {
			return nil, err
		}
		pages, err := lawPages(path)
		if err != nil {
			return nil, err
		}
		keep := map[string]bool{}
		for _, lp := range pages {
			for _, o := range lp.page.Objects {
				if members && o.Parent != "" || !members && o.Kind == model.Group {
					keep[o.ID] = true
				}
			}
		}
		var out []laws.Value[boxValue]
		for _, v := range vals {
			if keep[v.Target.Addr] {
				out = append(out, v)
			}
		}
		return out, nil
	}
	if members {
		s.Sticky = func(laws.Value[boxValue]) bool { return true }
	}
	return s
}

// TestLawsGroupMembers runs the box suite's five laws on members of
// groups made by group.create, plain and rotated and flipped: identity
// (read's box sent back writes nothing), inverse (object.set box +-1 pt
// reads back, only the member's Shape unit changes), atomicity, and
// sequencing with the object.move by d then -d undo pair (sticky: the
// shown box comes back). The members were refused under the Formulas
// rule before finding 5; now none is.
func TestLawsGroupMembers(t *testing.T) {
	var rep laws.Report
	memberBoxSuite().Check(t, groupMemberDrawing(t), 51, &rep)
	t.Logf("group members: %s", rep.String())
	if rep.Targets != 4 || rep.InverseOK == 0 || rep.UndoPlans == 0 {
		t.Errorf("group members exercised too little: %s", rep.String())
	}
	if rep.InverseRefused != 0 || rep.UndoRefused != 0 {
		t.Errorf("group members refused: %s", rep.String())
	}
}

// TestLawsGroupFrames runs the box suite's five laws on the groups of
// the same drawing: a box that moves a group (x +-1 pt, size kept)
// must leave its members' bytes alone. Before, every group box write
// re-evaluated the members' Sheet.<group>!Width*k cells, rewriting
// their values in the last digits and listing them in changed though
// nothing they show moved.
func TestLawsGroupFrames(t *testing.T) {
	var rep laws.Report
	groupBoxSuite(false).Check(t, groupMemberDrawing(t), 52, &rep)
	t.Logf("group frames: %s", rep.String())
	if rep.Targets != 2 || rep.InverseOK == 0 || rep.UndoPlans == 0 {
		t.Errorf("group frames exercised too little: %s", rep.String())
	}
}
