package pptxcli

import (
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// TestApplyMalformedAddresses: an address that is not in the contract's
// grammar (§6) is an invalid_operation at its field, found with the plan
// and without the deck, every one reported together.
func TestApplyMalformedAddresses(t *testing.T) {
	plan := filepath.Join(t.TempDir(), "plan.json")
	if err := os.WriteFile(plan, []byte(`{"ops": [
	  {"op": "object.move", "at": "slide1/zz", "dx": 1},
	  {"op": "object.move", "at": "slide1/s", "dx": 1},
	  {"op": "object.move", "at": "slide1/s2~0", "dx": 1},
	  {"op": "object.move", "at": "slide1/s2~x", "dx": 1},
	  {"op": "object.move", "at": "slide1/$a", "dx": 1},
	  {"op": "object.add", "at": "slide1", "kind": "connector", "name": "C", "geom": "straightConnector1", "from": [0, 0], "to": [5, 5], "from_glue": "slide1/s4:3"},
	  {"op": "object.set", "at": "slide1/s12", "to_glue": "s:1"},
	  {"op": "object.reorder", "at": "slide1/s10", "to": "slide1/x", "position": "before"},
	  {"op": "group.create", "at": ["slide1/s10", "slide1/q"], "name": "G"},
	  {"op": "text.set", "at": "slide1/zz/row:1/cell:1", "html": "<p>x</p>"},
	  {"op": "row.insert", "at": "slide1/zz/row:1", "position": "after"}]}`), 0o644); err != nil {
		t.Fatal(err)
	}
	// The deck does not exist: none of this needs it.
	code, errs := runErr(t, "apply", filepath.Join(t.TempDir(), "missing.pptx"), plan)
	var got []string
	for _, e := range errs {
		got = append(got, e.Code+" "+e.Path)
		if strings.Contains(e.Message, "#") || strings.Contains(e.Message, "edit:") {
			t.Errorf("%s: internal address form in %q", e.Path, e.Message)
		}
	}
	want := []string{
		"invalid_operation ops[0].at", "invalid_operation ops[1].at", "invalid_operation ops[2].at",
		"invalid_operation ops[3].at", "invalid_operation ops[4].at", "invalid_operation ops[5].from_glue",
		"invalid_operation ops[6].to_glue", "invalid_operation ops[7].to", "invalid_operation ops[8].at[1]",
		"invalid_operation ops[9].at", "invalid_operation ops[10].at",
	}
	if code != 1 || strings.Join(got, "; ") != strings.Join(want, "; ") {
		t.Fatalf("exit %d\n got %v\nwant %v\n%+v", code, got, want, errs)
	}
}

// TestApplyMissingAddresses: a well-formed address that names nothing in
// the deck is not_found at its field, with the address as the plan
// wrote it and never the tool's internal form (slide1#99).
func TestApplyMissingAddresses(t *testing.T) {
	deck := testdeck.Diagram(t)
	dir := t.TempDir()
	for _, c := range []struct{ op, path, says string }{
		{`{"op": "object.move", "at": "slide1/s99", "dx": 1}`, "ops[0].at", "slide1/s99"},
		{`{"op": "object.move", "at": "slide1/s40~3", "dx": 1}`, "ops[0].at", "slide1/s40~3"},
		{`{"op": "object.move", "at": "slide1/s-1", "dx": 1}`, "ops[0].at", "slide1/s-1"},
		{`{"op": "object.move", "at": "slide9/s2", "dx": 1}`, "ops[0].at", "slide9/s2"},
		{`{"op": "object.add", "at": "slide1/s99", "kind": "shape", "name": "A", "geom": "rect", "box": [0, 0, 9, 9]}`, "ops[0].at", "slide1/s99"},
		{`{"op": "object.set", "at": "slide1/s12", "from_glue": "s99:1"}`, "ops[0].from_glue", "s99"},
		{`{"op": "object.add", "at": "slide1", "kind": "connector", "name": "C", "geom": "straightConnector1", "from": [0, 0], "to": [5, 5], "to_glue": "s98:1"}`, "ops[0].to_glue", "s98"},
		{`{"op": "object.reorder", "at": "slide1/s10", "to": "slide1/s99", "position": "before"}`, "ops[0].to", "slide1/s99"},
		{`{"op": "group.create", "at": ["slide1/s10", "slide1/s99"], "name": "G"}`, "ops[0].at[1]", "slide1/s99"},
		{`{"op": "text.set", "at": "slide1/s99/row:1/cell:1", "html": "<p>x</p>"}`, "ops[0].at", "slide1/s99"},
		{`{"op": "text.replace", "at": "slide1/s99", "select": "a", "with": "b"}`, "ops[0].at", "slide1/s99"},
		{`{"op": "row.insert", "at": "slide1/s99/row:1", "position": "after"}`, "ops[0].at", "slide1/s99"},
	} {
		plan := filepath.Join(dir, "plan.json")
		if err := os.WriteFile(plan, []byte(`{"ops": [`+c.op+`]}`), 0o644); err != nil {
			t.Fatal(err)
		}
		code, errs := runErr(t, "apply", deck, plan, "--dry-run")
		if code != 1 || len(errs) != 1 {
			t.Errorf("%s: exit %d %+v", c.op, code, errs)
			continue
		}
		e := errs[0]
		if e.Code != cli.CodeNotFound || e.Path != c.path || !strings.Contains(e.Message, c.says) ||
			strings.Contains(e.Message, "#") || strings.Contains(e.Message, "edit:") {
			t.Errorf("%s: %s %s %q, want not_found at %s naming %s", c.op, e.Code, e.Path, e.Message, c.path, c.says)
		}
	}
}
