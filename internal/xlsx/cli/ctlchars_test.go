package xlsxcli

import (
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// TestControlCharactersRefused: a character XML 1.0 cannot store in a
// number format or a formula (cell values starting with =, validation
// and conditional-format formulas, a name's refers_to) is refused
// before the workbook is opened, as invalid_operation at the field,
// with the character named. Before the check these came back as
// internal (hunt2.md finding 4). Plain text values keep their _xHHHH_
// escape: the last row stores U+0001 in a cell.
func TestControlCharactersRefused(t *testing.T) {
	dir := t.TempDir()
	book := filepath.Join(dir, "book.xlsx")
	seed := filepath.Join(dir, "seed.json")
	if err := os.WriteFile(seed, []byte(`{"ops":[{"op":"cell.set","at":"Sheet1!A1","value":"hi"},{"op":"name.add","name":"nm","refers_to":"=1"}]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	if code, _, errs := runCLI(t, "create", seed, "-o", book); code != 0 {
		t.Fatalf("create: %+v", errs)
	}
	for _, c := range []struct{ op, path, char string }{
		{`{"op":"range.format","at":"Sheet1!A1","number_format":"0\u0001"}`, "ops[0].number_format", "U+0001"},
		{`{"op":"range.format","at":"Sheet1!A1","number_format":"0\uffff"}`, "ops[0].number_format", "U+FFFF"},
		{`{"op":"cell.set","at":"Sheet1!A1","value":"=\"a\u0001\""}`, "ops[0].value", "U+0001"},
		{`{"op":"range.set","at":"Sheet1!A1:A2","values":[["a"],["=\"\u000b\""]]}`, "ops[0].values[1][0]", "U+000B"},
		{`{"op":"range.set_validation","at":"Sheet1!A1","type":"custom","formula1":"=\"a\u0001\""}`, "ops[0].formula1", "U+0001"},
		{`{"op":"range.set_validation","at":"Sheet1!A1","type":"whole","operator":"between","formula1":"=1","formula2":"=\"\u0002\""}`, "ops[0].formula2", "U+0002"},
		{`{"op":"range.set_conditional_format","at":"Sheet1!A1","rules":[{"type":"expression","formulas":["=\"a\u0001\"=A1"],"dxf":{"bold":true}}]}`, "ops[0].rules[0].formulas[0]", "U+0001"},
		{`{"op":"name.add","name":"x","refers_to":"=\"\u0001\""}`, "ops[0].refers_to", "U+0001"},
		{`{"op":"name.set","at":"name:nm","refers_to":"=\"\u001f\""}`, "ops[0].refers_to", "U+001F"},
	} {
		plan := filepath.Join(dir, "plan.json")
		if err := os.WriteFile(plan, []byte(`{"ops":[`+c.op+`]}`), 0o600); err != nil {
			t.Fatal(err)
		}
		code, _, errs := runCLI(t, "apply", book, plan, "--dry-run")
		if code != 1 || len(errs) != 1 || errs[0].Code != cli.CodeInvalidOperation || errs[0].Path != c.path || !strings.Contains(errs[0].Message, c.char) {
			t.Errorf("%s: exit %d %+v, want one invalid_operation at %s naming %s", c.op, code, errs, c.path, c.char)
		}
		// The plan alone is enough: the workbook is never opened.
		code, _, errs = runCLI(t, "apply", filepath.Join(dir, "missing.xlsx"), plan)
		if code != 1 || errs[0].Code != cli.CodeInvalidOperation || errs[0].Path != c.path {
			t.Errorf("%s without the workbook: exit %d %+v", c.op, code, errs)
		}
	}
	plan := filepath.Join(dir, "text.json")
	if err := os.WriteFile(plan, []byte(`{"ops":[{"op":"cell.set","at":"Sheet1!B1","value":"a\u0001b"}]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	if code, out, errs := runCLI(t, "apply", book, plan, "--dry-run"); code != 0 || !strings.Contains(out, `"B1":"a\u0001b"`) {
		t.Errorf("a text value with U+0001: exit %d %s %+v, want it stored", code, out, errs)
	}
}
