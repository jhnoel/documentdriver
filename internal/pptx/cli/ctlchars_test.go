package pptxcli

import (
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// TestControlCharactersRefused: a character XML 1.0 cannot store in an
// object's name, descr or title, a group's name or text.replace's with
// is refused before the deck is opened, as invalid_operation at the
// field, with the character named. Before the check these came back as
// operation_failed at the operation with the tree's message (hunt2.md
// finding 4). text.set's html already refused them at the field.
func TestControlCharactersRefused(t *testing.T) {
	deck := testdeck.Diagram(t)
	dir := t.TempDir()
	for _, c := range []struct{ op, path, char string }{
		{`{"op":"object.set","at":"slide1/s10","name":"a\u0000"}`, "ops[0].name", "U+0000"},
		{`{"op":"object.set","at":"slide1/s10","descr":"a\u0001"}`, "ops[0].descr", "U+0001"},
		{`{"op":"object.set","at":"slide1/s10","title":"a\uffff"}`, "ops[0].title", "U+FFFF"},
		{`{"op":"object.add","at":"slide1","kind":"shape","geom":"rect","box":[1,1,10,10],"name":"a\u000b"}`, "ops[0].name", "U+000B"},
		{`{"op":"object.add","at":"slide1","kind":"shape","geom":"rect","box":[1,1,10,10],"name":"a","descr":"\u000c"}`, "ops[0].descr", "U+000C"},
		{`{"op":"object.add","at":"slide1","kind":"shape","geom":"rect","box":[1,1,10,10],"name":"a","title":"\u0007"}`, "ops[0].title", "U+0007"},
		{`{"op":"group.create","at":["slide1/s3","slide1/s10"],"name":"a\u0001"}`, "ops[0].name", "U+0001"},
		{`{"op":"text.replace","at":"slide1/s10","select":"a","with":"b\u0001","all":true}`, "ops[0].with", "U+0001"},
	} {
		plan := filepath.Join(dir, "plan.json")
		if err := os.WriteFile(plan, []byte(`{"ops":[`+c.op+`]}`), 0o600); err != nil {
			t.Fatal(err)
		}
		code, errs := runErr(t, "apply", deck, plan, "--dry-run")
		if code != 1 || len(errs) != 1 || errs[0].Code != cli.CodeInvalidOperation || errs[0].Path != c.path || !strings.Contains(errs[0].Message, c.char) {
			t.Errorf("%s: exit %d %+v, want one invalid_operation at %s naming %s", c.op, code, errs, c.path, c.char)
		}
		// The plan alone is enough: the deck is never opened.
		code, errs = runErr(t, "apply", filepath.Join(dir, "missing.pptx"), plan)
		if code != 1 || errs[0].Code != cli.CodeInvalidOperation || errs[0].Path != c.path {
			t.Errorf("%s without the deck: exit %d %+v", c.op, code, errs)
		}
	}
}
