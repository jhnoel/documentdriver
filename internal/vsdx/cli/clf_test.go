package vsdxcli

import (
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// TestHelpApplyComplete checks the CLF row: `vsdx help apply` says what
// apply prints, that it runs in place without -o, --dry-run, a plan
// example, the base and units fields, and the contract.
func TestHelpApplyComplete(t *testing.T) {
	code, out, _ := runCLI(t, "help", "apply")
	if code != cli.ExitOK {
		t.Fatalf("help apply exit %d", code)
	}
	for _, want := range []string{
		"base and new_base", "aliases", "deleted", "hazards", "parts",
		"in place", "-o", "atomically", "--dry-run",
		`{"ops":[{"op":"object.move","at":"page0/s5","dx":10,"dy":0}]}`,
		"base", "units",
		"the contract: docs/contract.md, sections 3 and 4",
		"`documentdriver vsdx help ops`",
	} {
		if !strings.Contains(out, want) {
			t.Errorf("help apply lacks %q:\n%s", want, out)
		}
	}
}

// jsonKeys returns the top-level keys of a JSON object in order.
func jsonKeys(t *testing.T, s string) []string {
	t.Helper()
	dec := json.NewDecoder(strings.NewReader(s))
	tok, err := dec.Token()
	if err != nil || tok != json.Delim('{') {
		t.Fatalf("JSON %s: first token %v, %v", s, tok, err)
	}
	var keys []string
	for dec.More() {
		tok, err := dec.Token()
		if err != nil {
			t.Fatalf("JSON %s: key token: %v", s, err)
		}
		keys = append(keys, tok.(string))
		var raw json.RawMessage
		if err := dec.Decode(&raw); err != nil {
			t.Fatalf("JSON %s: value: %v", s, err)
		}
	}
	return keys
}

// TestCreateKeyOrderEqualsApply checks the CLF row: create prints its
// keys in apply's order, as a plan and blank.
func TestCreateKeyOrderEqualsApply(t *testing.T) {
	cliIn, _ := blankFiles(t)
	dir := t.TempDir()
	planPath := filepath.Join(dir, "c2.json")
	if err := os.WriteFile(planPath, createPlan(t, "c2-shapes.json"), 0o600); err != nil {
		t.Fatal(err)
	}
	clock := defaultClock.Format(time.RFC3339)
	applyOut := filepath.Join(dir, "apply.vsdx")
	code, applyOutText, errs := runCLI(t, "apply", cliIn, planPath, "-o", applyOut, "--seed", "0", "--clock", clock)
	if code != cli.ExitOK {
		t.Fatalf("apply exit %d: %+v", code, errs)
	}
	applyKeys := jsonKeys(t, applyOutText)
	createOut := filepath.Join(dir, "create.vsdx")
	code, createOutText, errs := runCLI(t, "create", planPath, "-o", createOut, "--seed", "0", "--clock", clock)
	if code != cli.ExitOK {
		t.Fatalf("create exit %d: %+v", code, errs)
	}
	var want []string
	for _, k := range applyKeys {
		if k != "base" {
			want = append(want, k)
		}
	}
	got := jsonKeys(t, createOutText)
	if strings.Join(got, ",") != strings.Join(want, ",") {
		t.Errorf("create keys %v, want apply's %v", got, want)
	}
	blankOut := filepath.Join(dir, "blank.vsdx")
	code, blankText, errs := runCLI(t, "create", "-o", blankOut, "--seed", "0", "--clock", clock)
	if code != cli.ExitOK {
		t.Fatalf("blank create exit %d: %+v", code, errs)
	}
	if got := jsonKeys(t, blankText); strings.Join(got, ",") != "format,new_base,dry_run,saved" {
		t.Errorf("blank create keys %v, want [format new_base dry_run saved] in apply's order", got)
	}
}

// TestHelpRequiredFlagsAndCreateKeys checks that the usage lines of
// create and render show their required flags without brackets, and
// that create's help names every result key (docs/contract.md §4).
func TestHelpRequiredFlagsAndCreateKeys(t *testing.T) {
	for _, tc := range []struct{ cmd, want, notWant string }{
		{"create", "] -o <file>", "[-o <file>]"},
		{"render", "<drawing.vsdx> (<pageN> | --page <pageN>) -o <file>", "[--page <pageN>]"},
	} {
		code, out, _ := runCLI(t, "help", tc.cmd)
		if code != cli.ExitOK {
			t.Fatalf("help %s exit %d", tc.cmd, code)
		}
		if !strings.Contains(out, tc.want) || strings.Contains(out, tc.notWant) {
			t.Errorf("help %s usage: want %q, not %q:\n%s", tc.cmd, tc.want, tc.notWant, out)
		}
	}
	_, out, _ := runCLI(t, "help", "create")
	for _, want := range []string{"dry_run", "saved", "new_base", "aliases", "changed", "deleted", "hazards", "parts", "units"} {
		if !strings.Contains(out, want) {
			t.Errorf("help create lacks %q", want)
		}
	}
}

// TestHelpAddressesInPlanForm checks that op help gives example
// addresses in the form a plan takes and leaves no doc placeholder.
func TestHelpAddressesInPlanForm(t *testing.T) {
	for op, want := range map[string]string{
		"text.set":    "page0/s5/field:1",
		"prop.set":    "page0/s5/prop:Cost",
		"prop.delete": "page0/s5/prop:Cost",
	} {
		_, out, _ := runCLI(t, "help", op)
		if !strings.Contains(out, want) || strings.Contains(out, "{prop-address}") || strings.Contains(out, "{field-address}") {
			t.Errorf("help %s: want %q and no placeholder:\n%s", op, want, out)
		}
	}
}
