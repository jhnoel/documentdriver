package apply

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// TestPlacementBeyondRangeRefusedInPlan checks that a placement number
// beyond the range a drawing can hold (|v| > 1e300 in the plan's
// units) is invalid_operation at its field before the document opens:
// object.move dx and dy, object.set box and object.add box, pin, from
// and to (hunt finding 5: dx 1.7e308 was written, and read could not
// show the shape).
func TestPlacementBeyondRangeRefusedInPlan(t *testing.T) {
	for _, tc := range []struct{ plan, field string }{
		{`{"op":"object.move","at":"page0/s1","dx":1.7e308}`, "dx"},
		{`{"op":"object.move","at":"page0/s1","dy":-2e300}`, "dy"},
		{`{"op":"object.duplicate","at":"page0/s1","dx":1e301}`, "dx"},
		{`{"op":"object.set","at":"page0/s1","box":[1.7e308,0,1.7e308,10]}`, "box"},
		{`{"op":"object.add","at":"page0","geom":"rect","box":[1.7e308,0,1.7e308,10]}`, "box"},
		{`{"op":"object.add","at":"page0","geom":"rect","pin":[0,-1e305]}`, "pin"},
		{`{"op":"object.add","at":"page0","kind":"connector","from":[0,0],"to":[1e302,0]}`, "to"},
		{`{"op":"object.set","at":"page0/s1","from":[1e302,0]}`, "from"},
	} {
		_, errs := ops.ParsePlan([]byte(`{"ops":[` + tc.plan + `]}`))
		if len(errs) != 1 {
			t.Errorf("%s: errors %v, want one invalid_operation", tc.plan, errs)
			continue
		}
		if e := errs[0]; e.Code != cli.CodeInvalidOperation || e.Path != "ops[0]."+tc.field {
			t.Errorf("%s: got %s at %q, want invalid_operation at ops[0].%s", tc.plan, e.Code, e.Path, tc.field)
		}
	}
	// The bound itself is accepted.
	if _, errs := ops.ParsePlan([]byte(`{"ops":[{"op":"object.move","at":"page0/s1","dx":1e300}]}`)); len(errs) != 0 {
		t.Errorf("dx 1e300: errors %v, want none", errs)
	}
}

// TestMoveResultBeyondRangeRefused checks that moves whose plan values
// are each in range but whose sum takes the shape beyond the range
// (PinX past 1e300 in) are invalid_operation at the move's dx, for a
// 2-D shape (v1-minimal page0/s1) and a connector's free ends (a
// master-less connector the plan adds first), and nothing is written.
func TestMoveResultBeyondRangeRefused(t *testing.T) {
	for _, tc := range []struct{ fixture, at, first string }{
		{"v1-minimal", "page0/s1", ""},
		{"v1-minimal", "$c", `{"op":"object.add","at":"page0","as":"c","kind":"connector","from":[10,10],"to":[100,50]},`},
	} {
		src := vsdxtest.Fixture(t, tc.fixture)
		var b strings.Builder
		b.WriteString(tc.first)
		const n = 100
		for i := range n {
			if i > 0 {
				b.WriteString(",")
			}
			fmt.Fprintf(&b, `{"op":"object.move","at":%q,"dx":9e299}`, tc.at)
		}
		p, errs := ops.ParsePlan([]byte(`{"ops":[` + b.String() + `]}`))
		if len(errs) != 0 {
			t.Fatal(errs)
		}
		out := filepath.Join(t.TempDir(), "out.vsdx")
		_, err := Run(src, p, Options{Out: out})
		ce, ok := errors.AsType[*cli.Error](err)
		if !ok {
			t.Fatalf("%s %s: error %v, want *cli.Error", tc.fixture, tc.at, err)
		}
		if ce.Code != cli.CodeInvalidOperation || !strings.HasSuffix(ce.Path, "].dx") {
			t.Errorf("%s %s: got %s at %q (%s), want invalid_operation at ops[k].dx", tc.fixture, tc.at, ce.Code, ce.Path, ce.Message)
		}
		if _, statErr := os.Stat(out); !errors.Is(statErr, os.ErrNotExist) {
			t.Errorf("%s %s: a refused plan wrote its out file", tc.fixture, tc.at)
		}
	}
}

// TestBoxResultBeyondRangeRefused checks object.set box whose numbers
// are each in range (1e300 in, plan units in) but whose pin would be
// stored past 1e300 in: invalid_operation at box, nothing written.
func TestBoxResultBeyondRangeRefused(t *testing.T) {
	src := vsdxtest.Fixture(t, "v1-minimal")
	p, errs := ops.ParsePlan([]byte(`{"units":"in","ops":[{"op":"object.set","at":"page0/s1","box":[1e300,0,1e300,1]}]}`))
	if len(errs) != 0 {
		t.Fatal(errs)
	}
	out := filepath.Join(t.TempDir(), "out.vsdx")
	_, err := Run(src, p, Options{Out: out})
	ce, ok := errors.AsType[*cli.Error](err)
	if !ok {
		t.Fatalf("error %v, want *cli.Error", err)
	}
	if ce.Code != cli.CodeInvalidOperation || ce.Path != "ops[0].box" {
		t.Errorf("got %s at %q (%s), want invalid_operation at ops[0].box", ce.Code, ce.Path, ce.Message)
	}
	if _, statErr := os.Stat(out); !errors.Is(statErr, os.ErrNotExist) {
		t.Errorf("a refused plan wrote its out file")
	}
}
