package apply

import (
	"bytes"
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// shortForms are operations on v5-glue that give a value in another form,
// with the ones that give it in the standard form.
var shortForms = [][2]string{
	{`{"op":"object.set","at":"page0/s5","from_glue":"s1:left","to_glue":"s2:right"}`,
		`{"op":"object.set","at":"page0/s5","from_glue":"s1:2","to_glue":"s2:2"}`},
	{`{"op":"object.add","at":"page0","kind":"connector","from_glue":"s1:right","to_glue":"s2:left"}`,
		`{"op":"object.add","at":"page0","kind":"connector","from_glue":"s1:1","to_glue":"s2:1"}`},
	// The address as read shows it.
	{`{"op":"object.set","at":"page0/s5","from_glue":"page0/s1:2","to_glue":"page0/s2:right"}`,
		`{"op":"object.set","at":"page0/s5","from_glue":"s1:2","to_glue":"s2:2"}`},
	{`{"op":"object.add","at":"page0","kind":"connector","from_glue":"page0/s1:1","to_glue":"page0/s2:1"}`,
		`{"op":"object.add","at":"page0","kind":"connector","from_glue":"s1:1","to_glue":"s2:1"}`},
	// A side is that of the shape as it stands.
	{`{"op":"object.set","at":"page0/s1","rot":90},{"op":"object.set","at":"page0/s5","from_glue":"s1:top","to_glue":"s1:bottom"}`,
		`{"op":"object.set","at":"page0/s1","rot":90},{"op":"object.set","at":"page0/s5","from_glue":"s1:2","to_glue":"s1:1"}`},
	{`{"op":"object.set","at":"page0/s1","flip_h":true},{"op":"object.set","at":"page0/s5","from_glue":"s1:left"}`,
		`{"op":"object.set","at":"page0/s1","flip_h":true},{"op":"object.set","at":"page0/s5","from_glue":"s1:1"}`},
	{`{"op":"object.add","at":"page0","geom":"rect","box":[10,10,50,50],"as":"r"},{"op":"object.add","at":"page0","kind":"connector","from_glue":"$r:bottom","to_glue":"s2:left"}`,
		`{"op":"object.add","at":"page0","geom":"rect","box":[10,10,50,50],"as":"r"},{"op":"object.add","at":"page0","kind":"connector","from_glue":"$r:3","to_glue":"s2:1"}`},
	{`{"op":"object.add","at":"page0","geom":"rect","box":[10,10,50,50],"as":"r"},{"op":"object.set","at":"page0/s5","from":[60,35],"from_glue":"$r:right"}`,
		`{"op":"object.add","at":"page0","geom":"rect","box":[10,10,50,50],"as":"r"},{"op":"object.set","at":"page0/s5","from":[60,35],"from_glue":"$r:2"}`},
	// A colour alone is a solid fill.
	{`{"op":"object.set","at":"page0/s1","fill":"#ffcc00"}`,
		`{"op":"object.set","at":"page0/s1","fill":{"hex":"#FFCC00"}}`},
	{`{"op":"object.add","at":"page0","geom":"rect","box":[10,10,50,50],"fill":"#FFFFFF"}`,
		`{"op":"object.add","at":"page0","geom":"rect","box":[10,10,50,50],"fill":{"hex":"#FFFFFF"}}`},
	// A plain font name needs no quotes.
	{`{"op":"text.set","at":"page0/s1","html":"<p><span style='font-family:Calibri'>x</span></p>"}`,
		`{"op":"text.set","at":"page0/s1","html":"<p><span style=\"font-family:'Calibri'\">x</span></p>"}`},
	{`{"op":"text.set","at":"page0/s1","html":"<p><span style='font-family: Segoe UI 2'>x</span></p>"}`,
		`{"op":"text.set","at":"page0/s1","html":"<p><span style=\"font-family:'Segoe UI 2'\">x</span></p>"}`},
}

// formRun applies the operations plan to a fixture and returns the
// output's bytes.
func formRun(t *testing.T, fixture, plan string) ([]byte, error) {
	t.Helper()
	p, errs := ops.ParsePlan([]byte(`{"ops":[` + plan + `]}`))
	if len(errs) != 0 {
		return nil, errs
	}
	out := filepath.Join(t.TempDir(), "out.vsdx")
	if _, err := Run(vsdxtest.Fixture(t, fixture), p, Options{Out: out}); err != nil {
		return nil, err
	}
	return os.ReadFile(out)
}

// TestShortForms checks that a value in another form writes what the
// standard form writes.
func TestShortForms(t *testing.T) {
	for _, tc := range shortForms {
		want, err := formRun(t, "v5-glue", tc[1])
		if err != nil {
			t.Fatalf("%s: %v", tc[1], err)
		}
		if got, err := formRun(t, "v5-glue", tc[0]); err != nil || !bytes.Equal(got, want) {
			t.Errorf("%s does not write what %s does: %v", tc[0], tc[1], err)
		}
	}
}

// formRefusals are operations on a fixture that give a value in a form
// that is not taken, with what the error says.
var formRefusals = [][3]string{
	{"v5-glue", `{"op":"object.set","at":"page0/s5","from_glue":"s1:top"}`,
		"page0/s1 has no connection point on its top: it has 1 right, 2 left"},
	{"v5-glue", `{"op":"object.set","at":"page0/s5","to_glue":"s3:top"}`,
		"page0/s3 has no connection point on its top: it has no connection points"},
	{"v5-glue", `{"op":"object.set","at":"page0/s5","from_glue":"s1:0"}`,
		"page0/s1 has no connection point 0, they count from 1: it has 1 right, 2 left"},
	{"v5-glue", `{"op":"object.add","at":"page0","geom":"rect","box":[10,10,50,50],"as":"r"},{"op":"object.add","at":"page0","kind":"connector","from_glue":"$r:0","to":[300,300]}`,
		"has no connection point 0, they count from 1: it has 1 top, 2 right, 3 bottom, 4 left"},
	{"v5-glue", `{"op":"object.set","at":"page0/s5","from_glue":"s1:5"}`,
		"connection point 5 of page0/s1 is not found: it has 1 right, 2 left"},
	{"v5-glue", `{"op":"object.set","at":"page0/s5","to_glue":"s99:top"}`, "no shape page0/s99: not found"},
	// The one point is the centre.
	{"v2-master", `{"op":"object.add","at":"page0","kind":"connector","from_glue":"s1:right","to":[300,300]}`,
		"page0/s1 has no connection point on its right: it has 1"},
	{"v5-glue", `{"op":"object.set","at":"page0/s5","to_glue":"page1/s1:2"}`,
		"page1/s1 is not on page0, the connector's page: glue stays on one page"},
	{"v5-glue", `{"op":"page.add","name":"N","as":"p"},{"op":"object.add","at":"$p","kind":"connector","from_glue":"page0/s1:2","to":[300,300]}`,
		"page0/s1 is not on page1, the connector's page: glue stays on one page"},
	{"v5-glue", `{"op":"object.set","at":"page0/s5","to_glue":"page0/s1~2:1"}`, "must be s12:3, s12:top, s12, $name:3 or none"},
	{"v5-glue", `{"op":"object.set","at":"page0/s5","to_glue":"page0:1"}`, "must be s12:3, s12:top, s12, $name:3 or none"},
	{"v5-glue", `{"op":"object.set","at":"page0/s5","to_glue":"s1:00"}`, "must be s12:3, s12:top, s12, $name:3 or none"},
	{"v5-glue", `{"op":"object.set","at":"page0/s5","to_glue":"s1:Top"}`, "must be s12:3, s12:top, s12, $name:3 or none"},
	{"v5-glue", `{"op":"object.set","at":"page0/s5","to_glue":"s1:middle"}`, "must be s12:3, s12:top, s12, $name:3 or none"},
	{"v5-glue", `{"op":"object.set","at":"page0/s1","fill":"FFCC00"}`, `fill "FFCC00": want "none", a colour as "#RRGGBB" or an object`},
	{"v5-glue", `{"op":"object.set","at":"page0/s1","fill":3}`, `expected "none", a colour as "#RRGGBB" or an object, found a number`},
	{"v5-glue", `{"op":"text.set","at":"page0/s1","html":"<p><span style='font-family:Calibri, Arial'>x</span></p>"}`, "font-family:Calibri, Arial: want the name of one font, such as 'Calibri'"},
	{"v5-glue", `{"op":"text.set","at":"page0/s1","html":"<p><span style='font-family:Serif'>x</span></p>"}`, "font-family:Serif: want the name of one font, such as 'Calibri'"},
	{"v5-glue", `{"op":"text.set","at":"page0/s1","html":"<p style='font-family:Calibri'>x</p>"}`,
		"paragraph style property font-family is not in the text grammar: put it on a <span> in the paragraph"},
}

// TestFormRefusals checks what the refusals of a form say.
func TestFormRefusals(t *testing.T) {
	for _, tc := range formRefusals {
		if _, err := formRun(t, tc[0], tc[1]); err == nil || !strings.Contains(err.Error(), tc[2]) {
			t.Errorf("%s: %v, want %q", tc[1], err, tc[2])
		}
	}
}

// TestWholeGlueHint checks that the hint of a refused whole-shape glue
// names the Dynamic connector master only when the drawing has it.
func TestWholeGlueHint(t *testing.T) {
	const named, trigger = "NameU='Pair' IsCustomNameU='1' Name='Pair'", "<Cell N='PinX' V='1'/>"
	for _, tc := range []struct {
		cell, want string
	}{
		{"", `glue to a connection point or side, as "s1:right"`},
		{"<Cell N='BegTrigger' V='1' F='_XFTRIGGER(EventXFMod)'/>",
			`glue to a connection point or side, as "s1:right", or add the connector with object.add master "Dynamic connector"`},
	} {
		path := vsdxtest.Patched(t, "v2-master", map[string][2]string{
			"visio/masters/masters.xml": {named, strings.ReplaceAll(named, "Pair", "Dynamic connector")},
			"visio/masters/master2.xml": {trigger, trigger + tc.cell},
		})
		p, errs := ops.ParsePlan([]byte(`{"ops":[{"op":"object.add","at":"page0","kind":"connector","from_glue":"s1","to":[300,300]}]}`))
		if len(errs) != 0 {
			t.Fatal(errs)
		}
		_, err := Run(path, p, Options{Out: filepath.Join(t.TempDir(), "out.vsdx")})
		e, ok := errors.AsType[*cli.Error](err)
		if !ok || e.Hint != tc.want || !strings.HasPrefix(e.Message, "the connector is not from a master") {
			t.Errorf("%v, hint %q; want %q", err, e.Hint, tc.want)
		}
	}
}

// TestGlueSides checks that the result names the side each glued end
// landed on, and none for whole-shape glue and a point on no side.
func TestGlueSides(t *testing.T) {
	p, errs := ops.ParsePlan([]byte(`{"ops":[{"op":"object.set","at":"page0/s3","to_glue":"s1:2"},{"op":"object.set","at":"page0/s5","from_glue":"s2:1","to_glue":"s1:right"}]}`))
	if len(errs) != 0 {
		t.Fatal(errs)
	}
	path := vsdxtest.Fixture(t, "v5-glue")
	r, err := Run(path, p, Options{Out: filepath.Join(t.TempDir(), "out.vsdx")})
	if err != nil {
		t.Fatal(err)
	}
	got, err := cli.Marshal(r.Changed)
	if err != nil {
		t.Fatal(err)
	}
	for _, want := range []string{
		`"from_glue":"s1","to_glue":"s1:2","to_side":"left","fill"`,
		`"from_glue":"s2:1","to_glue":"s1:1","from_side":"left","to_side":"right","fill"`,
	} {
		if !bytes.Contains(got, []byte(want)) {
			t.Errorf("changed %s, want %s", got, want)
		}
	}
}
