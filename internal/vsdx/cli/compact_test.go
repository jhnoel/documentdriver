package vsdxcli

import (
	"bytes"
	"encoding/json"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// TestApplyCreateCompact checks contract §2 (default layout is
// compact; --pretty indents) for apply and create: without --pretty
// stdout is the compact JSON on one line, and with --pretty it is the
// same value indented (hunt nit: both printed the indented layout).
func TestApplyCreateCompact(t *testing.T) {
	plan := planFile(t, `{"ops":[{"op":"object.set","at":"page0/s1","name":"Box"}]}`)
	createPlan := planFile(t, `{"ops":[{"op":"object.add","at":"page0","geom":"rect","box":[72,72,72,36]}]}`)
	dir := t.TempDir()
	for _, tc := range []struct {
		name string
		args []string
	}{
		{"apply", []string{"apply", drawingFile(t), plan, "--dry-run"}},
		{"create", []string{"create", createPlan, "-o", filepath.Join(dir, "c.vsdx"), "--dry-run"}},
	} {
		code, out, errs := runCLI(t, tc.args...)
		if code != cli.ExitOK {
			t.Fatalf("%s: exit %d %v", tc.name, code, errs)
		}
		var c bytes.Buffer
		if err := json.Compact(&c, []byte(out)); err != nil {
			t.Fatalf("%s: %v", tc.name, err)
		}
		if out != c.String()+"\n" {
			t.Errorf("%s stdout is not compact:\n%s", tc.name, out)
		}
		code, pretty, _ := runCLI(t, append(tc.args, "--pretty")...)
		if code != cli.ExitOK || !strings.Contains(pretty, "\n  ") {
			t.Errorf("%s --pretty: exit %d, not indented:\n%s", tc.name, code, pretty)
		}
	}
}
