package ops

import "testing"

// TestCountDefault: a row or column operation without count means one row
// or column, with cells or without.
func TestCountDefault(t *testing.T) {
	plan := func(op, count string) []byte {
		return []byte(`{"change_mode":"direct","ops":[{` + op + count + `}]}`)
	}
	for _, op := range []string{
		`"op":"row.insert","at":"table:1/row:1","position":"after"`,
		`"op":"row.insert","at":"table:1/row:1","position":"after","cells":["a"]`,
		`"op":"row.delete","at":"table:1/row:1"`,
		`"op":"column.insert","at":"table:1/column:1","position":"after"`,
		`"op":"column.insert","at":"table:1/column:1","position":"after","cells":["a"]`,
		`"op":"column.delete","at":"table:1/column:1"`,
	} {
		one, errs := ParsePlan(plan(op, `,"count":1`))
		if len(errs) > 0 {
			t.Fatal(errs)
		}
		none, errs := ParsePlan(plan(op, ""))
		if len(errs) > 0 {
			t.Errorf("%s: %v", op, errs)
			continue
		}
		if got, want := none.CanonicalJSON(), one.CanonicalJSON(); got != want {
			t.Errorf("%s: %s, want %s", op, got, want)
		}
	}
}
