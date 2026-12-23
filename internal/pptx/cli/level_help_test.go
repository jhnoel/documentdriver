package pptxcli

import (
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// TestLevelHelp: help html counts paragraph levels as apply takes them,
// from 1 to 9; 0 and 10 are refused.
func TestLevelHelp(t *testing.T) {
	if h := strings.Join(strings.Fields(htmlHelp()), " "); !strings.Contains(h, "data-level, the level of a paragraph, 1 to 9)") {
		t.Error("help html does not give the levels as 1 to 9")
	}
	for level := 0; level <= 10; level++ {
		deck := testdeck.Slides(t)
		plan := filepath.Join(t.TempDir(), "plan.json")
		text := `{"ops":[{"op":"text.set","at":"slide1/s2","html":"<p data-level=\"` + strconv.Itoa(level) + `\">a</p>"}]}`
		if err := os.WriteFile(plan, []byte(text), 0o600); err != nil {
			t.Fatal(err)
		}
		code, errs := runErr(t, "apply", deck, plan)
		if ok := level >= 1 && level <= 9; (code == 0) != ok {
			t.Errorf("data-level %d: exit %d, %v", level, code, errs)
		}
	}
}
