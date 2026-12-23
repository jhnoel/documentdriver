package create

import (
	"encoding/json"
	"errors"
	"os"
	"strings"
	"testing"
)

// TestRefusedHTMLDocuments: the html the contract refuses in a whole
// document (internal/docx/html/testdata/refused.json, whose rows name
// their sentence) is invalid_operation in create, at the html or inside
// it.
func TestRefusedHTMLDocuments(t *testing.T) {
	b, err := os.ReadFile("../html/testdata/refused.json")
	if err != nil {
		t.Fatal(err)
	}
	var rows []struct{ Sentence, Surfaces, Input string }
	if err := json.Unmarshal(b, &rows); err != nil {
		t.Fatal(err)
	}
	run := 0
	for _, r := range rows {
		if !strings.Contains(r.Surfaces, "d") {
			continue
		}
		run++
		_, err := Build(r.Input)
		var e *Error
		if es, ok := errors.AsType[Errors](err); ok {
			e = es[0]
		} else if !errors.As(err, &e) {
			e = &Error{}
		}
		if e.Code != "invalid_operation" || !strings.HasPrefix(e.Path, "html") {
			t.Errorf("%s: %v, want invalid_operation at html: %s", r.Sentence, err, r.Input)
		}
	}
	if run == 0 {
		t.Error("no rows")
	}
	t.Logf("%d inputs refused", run)
}
