package docxcli

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
)

// TestHelpRulesStateRules checks hunt2 finding 9 through the command
// line: every rule `docx help <op>` lists states the rule, as the op
// table gives it, not an error-message template ("…", several messages
// joined by " | ", a quoted placeholder) or a path into the tool's
// source; a rule is listed once; and the table address rules name the
// address form `at` takes.
func TestHelpRulesStateRules(t *testing.T) {
	forms := map[string]string{
		"table.delete": "table:N", "row.insert": "table:N/row:N", "row.delete": "table:N/row:N",
		"column.insert": "table:N/column:N", "cell.merge": "table:N/row:N/cell:N",
	}
	for _, d := range ops.Ops {
		code, out, errs := runCLI(t, "help", d.Name)
		if code != cli.ExitOK {
			t.Fatalf("help %s: exit %d %+v", d.Name, code, errs)
		}
		_, rules, _ := strings.Cut(out, "\nrules:\n")
		seen := map[string]bool{}
		for line := range strings.SplitSeq(strings.TrimRight(rules, "\n"), "\n") {
			line = strings.TrimSpace(line)
			if line == "" {
				continue
			}
			for _, bad := range []string{"…", " | ", `got "`, "internal/", "invalid alias", "invalid inserted"} {
				if strings.Contains(line, bad) {
					t.Errorf("help %s: rule %q is not a statement of the rule (has %q)", d.Name, line, bad)
				}
			}
			if seen[line] {
				t.Errorf("help %s: rule %q is listed twice", d.Name, line)
			}
			seen[line] = true
		}
		if form, ok := forms[d.Name]; ok && !strings.Contains(rules, form) {
			t.Errorf("help %s: rules do not name the address form %s:\n%s", d.Name, form, rules)
		}
	}
}
