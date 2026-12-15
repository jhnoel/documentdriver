package ops

import (
	"encoding/json"
	"errors"
	"maps"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/pptx/ops/edit"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/text"
)

// TestCompileRejectsOutOfSchema: a value outside the schema type of the
// attribute it would be written to fails object.add's plan at compile,
// before the deck is opened, naming the field, the value and some valid
// values. For object.set the same fault, with the same message, is
// recorded by field in the operation's Kept: the object may already
// hold the value (read shows it as stored), so the operation refuses it
// only where it would write it (docs/contract.md section 10).
func TestCompileRejectsOutOfSchema(t *testing.T) {
	set := func(f string) string { return `{"op": "object.set", "at": "slide1/s10", ` + f + `}` }
	for _, c := range []struct{ op, field, value, valid string }{
		{set(`"geom": "notAShape"`), "geom", "notAShape", "rtTriangle"},
		{`{"op": "object.add", "at": "slide1", "kind": "shape", "name": "x", "geom": "notAShape", "box": [1, 2, 3, 4]}`, "geom", "notAShape", "rect"},
		{set(`"line": {"dash": "foo"}`), "line dash", "foo", "dashDot"},
		{set(`"line": {"cap": "round"}`), "line cap", "round", "rnd"},
		{set(`"line": {"tail": "foo"}`), "line tail type", "foo", "triangle"},
		{set(`"line": {"head": "triangle w=huge"}`), "line head w", "huge", "med"},
		{set(`"line": {"head": "triangle len=huge"}`), "line head len", "huge", "lg"},
		{set(`"line": {"w": 1600}`), "line w 1600", "20320000", "20116800"},
		{set(`"line": {"w": -1}`), "line w -1", "-12700", "from 0"},
		{set(`"fill": {"scheme": "accent9"}`), "fill: colour: scheme colour", "accent9", "accent1"},
		{set(`"fill": {"preset": "reddish"}`), "fill: colour: prst colour", "reddish", "aliceBlue"},
		{set(`"fill": {"sys": "notASystemColour"}`), "fill: colour: sys colour", "notASystemColour", "scrollBar"},
		{set(`"line": {"color": {"hsl": [21600000, 0, 0]}}`), "line color: colour: hsl hue", "21600000", "21599999"},
		{set(`"fill": {"scheme": "accent1", "mods": [{"alpha": 100001}]}`), "modifier alpha", "100001", "100000"},
		{set(`"fill": {"scheme": "accent1", "mods": [{"frob": 1}]}`), "fill: colour", "frob", "tint"},
		{set(`"fill": {"scheme": "accent1", "mods": ["lumMod"]}`), "modifier lumMod", "", "needs a value"},
		{set(`"from_glue": "s11:-1"`), "from_glue", "-1", "0 to 4294967295"},
		{set(`"box": [0, 0, -5, 10]`), "box width -5", "-63500", "from 0"},
	} {
		p, err := DecodePlan(strings.NewReader(`{"ops": [` + c.op + `]}`))
		if err != nil {
			t.Fatalf("%s: %v", c.op, err)
		}
		ops, err := p.Compile()
		if set, ok := firstSet(ops); ok && err == nil {
			if len(set.Kept) != 1 {
				t.Errorf("%s: kept %v, want one field", c.op, set.Kept)
				continue
			}
			for _, e := range set.Kept {
				err = e
			}
		}
		if err == nil {
			t.Errorf("%s: compiled", c.op)
			continue
		}
		msg := err.Error()
		if !strings.Contains(msg, c.field) || !strings.Contains(msg, c.value) || !strings.Contains(msg, c.valid) {
			t.Errorf("%s: %v\nwant it to name %q, %q and %q", c.op, err, c.field, c.value, c.valid)
		}
		if c.value != "" && c.field != "fill: colour" && !errors.Is(err, edit.ErrSchema) {
			t.Errorf("%s: %v does not wrap edit.ErrSchema", c.op, err)
		}
	}
}

// firstSet returns the first operation of ops if it is object.set.
func firstSet(ops []Op) (*Set, bool) {
	if len(ops) == 0 {
		return nil, false
	}
	s, ok := ops[0].(*Set)
	return s, ok
}

// planFault returns the fault the plan's checks find in the plan of
// one op: the compile error, else, for object.set, the schema fault it
// records in Kept (refused by the operation where the object does not
// already hold the value; docs/contract.md section 10), else nil.
func planFault(t *testing.T, op string) error {
	t.Helper()
	p, err := DecodePlan(strings.NewReader(`{"ops": [` + op + `]}`))
	if err != nil {
		t.Fatal(err)
	}
	ops, err := p.Compile()
	if set, ok := firstSet(ops); ok && err == nil {
		for _, k := range slices.Sorted(maps.Keys(set.Kept)) {
			return set.Kept[k]
		}
	}
	return err
}

// TestCompileRejectsPlaceholderColor: phClr, valid only in a theme's
// style matrix, is refused as a slide colour wherever a plan gives one:
// object.add's with the plan; object.set's (a field kept in Kept) and
// html sent to existing text (read by text.ParseEdit) where the object
// does not already hold it, which the operation finds.
func TestCompileRejectsPlaceholderColor(t *testing.T) {
	for _, op := range []string{
		`{"op": "object.set", "at": "slide1/s10", "fill": {"scheme": "phClr"}}`,
		`{"op": "object.set", "at": "slide1/s10", "fill": {"scheme": "phClr", "mods": [{"lumMod": 50000}]}}`,
		`{"op": "object.set", "at": "slide1/s10", "line": {"color": {"scheme": "phClr"}}}`,
		`{"op": "object.add", "at": "slide1", "kind": "shape", "name": "x", "geom": "rect", "box": [1, 2, 3, 4], "fill": {"scheme": "phClr"}}`,
		`{"op": "text.set", "at": "slide1/s10", "html": "<span style=\"color:var(--phClr)\">x</span>"}`,
		`{"op": "object.set", "at": "slide1/s10", "html": "<span data-color=\"phClr lumMod=50000\">x</span>"}`,
	} {
		err := planFault(t, op)
		var withHTML struct {
			HTML string `json:"html"`
		}
		if json.Unmarshal([]byte(op), &withHTML) == nil && withHTML.HTML != "" && err == nil {
			// Accepted for existing text; Parse, as for new text, refuses it.
			_, err = text.Parse(withHTML.HTML)
		}
		if err == nil || !strings.Contains(err.Error(), "phClr is the placeholder colour") {
			t.Errorf("%s: %v", op, err)
		}
	}
}

// TestCompileAcceptsSchemaValues: values the schema allows compile,
// including the tool's own words for shown-only values.
func TestCompileAcceptsSchemaValues(t *testing.T) {
	for _, op := range []string{
		`{"op": "object.set", "at": "slide1/s10", "geom": "custom"}`,
		`{"op": "object.set", "at": "slide1/s10", "line": {"dash": "custom", "cap": "flat", "w": 1584, "head": "stealth w=lg len=sm"}}`,
		`{"op": "object.set", "at": "slide1/s10", "fill": {"sys": "windowText", "mods": [{"lumMod": 50000}, "inv"]}}`,
		`{"op": "object.set", "at": "slide1/s10", "fill": {"type": "gradFill"}}`,
		`{"op": "object.set", "at": "slide1/s12", "from_glue": "#999:4", "to_glue": "none"}`,
	} {
		p, err := DecodePlan(strings.NewReader(`{"ops": [` + op + `]}`))
		if err != nil {
			t.Fatal(err)
		}
		if _, err := p.Compile(); err != nil {
			t.Errorf("%s: %v", op, err)
		}
	}
}
