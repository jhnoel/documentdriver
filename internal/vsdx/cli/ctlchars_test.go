package vsdxcli

import (
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// TestControlCharactersRefused: a character XML 1.0 cannot store in a
// shape's, page's or group's name, or in a shape data row's label,
// value or format, is refused before the drawing is opened, as
// invalid_operation at the field, with the character named. Before the
// check these came back as internal, or as operation_failed at the
// wrong field (hunt2.md finding 4).
func TestControlCharactersRefused(t *testing.T) {
	dir := t.TempDir()
	drawing := filepath.Join(dir, "d.vsdx")
	seed := planFile(t, `{"ops":[{"op":"object.add","at":"page0","geom":"rect","box":[72,72,100,50],"as":"x"},{"op":"object.add","at":"page0","geom":"ellipse","box":[300,72,80,80],"as":"y"},{"op":"prop.add","at":"$x","name":"P","type":"string","value":"v"}]}`)
	if code, _, errs := runCLI(t, "create", seed, "-o", drawing); code != cli.ExitOK {
		t.Fatalf("create: %+v", errs)
	}
	for _, c := range []struct{ op, path, char string }{
		{`{"op":"object.set","at":"page0/s1","name":"a\u0001"}`, "ops[0].name", "U+0001"},
		{`{"op":"object.set","at":"page0/s1","name":"a\ufffe"}`, "ops[0].name", "U+FFFE"},
		{`{"op":"object.add","at":"page0","geom":"rect","box":[1,1,10,10],"name":"a\u000b"}`, "ops[0].name", "U+000B"},
		{`{"op":"page.rename","at":"page0","name":"a\u0001"}`, "ops[0].name", "U+0001"},
		{`{"op":"page.add","name":"a\u0001"}`, "ops[0].name", "U+0001"},
		{`{"op":"prop.add","at":"page0/s1","name":"Q","type":"string","label":"a\u0001"}`, "ops[0].label", "U+0001"},
		{`{"op":"prop.add","at":"page0/s1","name":"Q","type":"string","value":"a\u0001"}`, "ops[0].value", "U+0001"},
		{`{"op":"prop.add","at":"page0/s1","name":"Q","type":"string","format":"a\u0001"}`, "ops[0].format", "U+0001"},
		{`{"op":"prop.set","at":"page0/s1/prop:P","value":"a\u0001"}`, "ops[0].value", "U+0001"},
		{`{"op":"group.create","at":["page0/s1","page0/s2"],"name":"\u0001"}`, "ops[0].name", "U+0001"},
	} {
		plan := planFile(t, `{"ops":[`+c.op+`]}`)
		code, _, errs := runCLI(t, "apply", drawing, plan, "--dry-run")
		if code != cli.ExitFailed || len(errs) != 1 || errs[0].Code != cli.CodeInvalidOperation || errs[0].Path != c.path || !strings.Contains(errs[0].Message, c.char) {
			t.Errorf("%s: exit %d %+v, want one invalid_operation at %s naming %s", c.op, code, errs, c.path, c.char)
		}
		// The plan alone is enough: the drawing is never opened.
		code, _, errs = runCLI(t, "apply", filepath.Join(dir, "missing.vsdx"), plan)
		if code != cli.ExitFailed || errs[0].Code != cli.CodeInvalidOperation || errs[0].Path != c.path {
			t.Errorf("%s without the drawing: exit %d %+v", c.op, code, errs)
		}
	}
	if _, err := os.Stat(drawing); err != nil {
		t.Fatal(err)
	}
}
