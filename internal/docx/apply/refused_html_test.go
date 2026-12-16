package apply

import (
	"encoding/json"
	"strings"
	"testing"
)

// TestRefusedHTMLInPlans: the html the contract refuses in an operation
// (internal/docx/html/testdata/refused.json, whose rows name their
// sentence) is invalid_operation in a plan, at the html field or inside
// it. Section 7 says the path names the element or attribute
// (ops[0].html@onclick); most refusals name the field alone, so the row
// asserts no more than the field. An input that holds a table is left
// out: header.set answers it as a change to a table (operation_failed)
// before it reads the rest.
func TestRefusedHTMLInPlans(t *testing.T) {
	var rows []struct{ Sentence, Surfaces, Input string }
	if err := json.Unmarshal(mustRead(t, "../html/testdata/refused.json"), &rows); err != nil {
		t.Fatal(err)
	}
	path := writeDocx(t, ruleBody)
	run, tables := 0, 0
	for _, r := range rows {
		if !strings.Contains(r.Surfaces, "f") {
			continue
		}
		if strings.Contains(r.Input, "<table") || strings.Contains(r.Input, "</table") {
			tables++
			continue
		}
		run++
		src, err := json.Marshal(r.Input)
		if err != nil {
			t.Fatal(err)
		}
		_, refused, msg := contractRun(t, path, "direct", `{"op":"header.set","at":"section:1","html":`+string(src)+`}`)
		if !strings.HasPrefix(refused, "invalid_operation ops[0].html") {
			t.Errorf("%s: %q (%s), want invalid_operation at ops[0].html: %s", r.Sentence, refused, msg, r.Input)
		}
	}
	if run == 0 {
		t.Error("no rows")
	}
	t.Logf("%d inputs refused, %d with a table left out", run, tables)
}
