package ops

import (
	"strings"
	"testing"
)

// planRow is a verdict of the agent contract on a plan of one operation:
// accepted (want ""), or refused with the code and path ("code path").
type planRow struct {
	name, op, want string
}

// planGroup is rows that follow one sentence of docs/contract.md.
type planGroup struct {
	// cite is the section and its words.
	cite string
	rows []planRow
}

// planVerdict is ParsePlan's verdict on a tracked plan of operation op:
// "" or its first error's code and path.
func planVerdict(op string) string {
	_, errs := ParsePlan([]byte(`{"author":"Ann","change_mode":"track","ops":[` + op + `]}`))
	if errs == nil {
		return ""
	}
	return strings.TrimSpace(errs[0].Code + " " + errs[0].Path)
}

// checkPlanGroups runs every row through ParsePlan.
func checkPlanGroups(t *testing.T, groups []planGroup) {
	t.Helper()
	for _, g := range groups {
		for _, r := range g.rows {
			if got := planVerdict(r.op); got != r.want {
				t.Errorf("%s: %s: got %q, want %q\n  %s", g.cite, r.name, got, r.want, r.op)
			}
		}
	}
}
