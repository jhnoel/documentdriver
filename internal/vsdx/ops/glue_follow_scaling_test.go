package ops

import (
	"fmt"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/vsdx/edit"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsd"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// followAllEnds returns the EndX end of every connector of a
// Generated(n) drawing (IDs n+1 on, one per shape pair), each
// point-glued to Connections.X1 of the next shape.
func followAllEnds(n int) []edit.MovedEnd {
	var out []edit.MovedEnd
	for i, id := 0, uint32(n); i+1 < n; i += 2 { //nolint:gosec // G115: test sizes fit
		id++
		out = append(out, edit.MovedEnd{Connector: vsd.ShapeID("page0", id, 1), ID: id})
	}
	return out
}

// TestGlueFollowGenerated checks that followGlue on every connector
// end of Generated(100) (point glue to the next shape's site 1, not
// stored on it) moves all 50 ends and leaves none stale, so the
// scaling row below measures real follow-up writes.
func TestGlueFollowGenerated(t *testing.T) {
	w, err := edit.Begin(vsdxtest.Generated(t, 100))
	if err != nil {
		t.Fatalf("Begin: %v", err)
	}
	defer w.Tx().Rollback()
	changed, stale, err := followGlue(w, "page0", followAllEnds(100), nil)
	if err != nil {
		t.Fatalf("followGlue: %v", err)
	}
	if len(changed) != 50 || strings.Contains(stale, "left stale") {
		t.Errorf("changed %d connectors, stale %q; want 50 and no end left stale", len(changed), stale)
	}
	if err := w.Verify(); err != nil {
		t.Fatalf("Verify: %v", err)
	}
}

// TestScalingGlueFollow checks the follow scaling row: followGlue
// over every connector end of Generated(N) and Generated(4N)
// (N/2 and 2N connectors) allocates at most 5.5 times as much
// (laws.Scales), so the Connect rows and the page are read once,
// not once per connector, and the time ratio is at most 8
// (laws.TimeScales).
func TestScalingGlueFollow(t *testing.T) {
	setup := func(n int) (func() error, error) {
		src := vsdxtest.Generated(t, n)
		ends := followAllEnds(n)
		return func() error {
			w, err := edit.Begin(src)
			if err != nil {
				return err
			}
			defer w.Tx().Rollback()
			changed, _, err := followGlue(w, "page0", ends, nil)
			if err != nil {
				return err
			}
			if len(changed) != len(ends) {
				return fmt.Errorf("followed %d of %d connectors", len(changed), len(ends))
			}
			return w.Verify()
		}, nil
	}
	laws.Scales(t, "vsdx glue follow connectors", setup)
	laws.TimeScales(t, "vsdx glue follow connectors", setup)
}
