package create

import (
	"errors"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/ops"
)

// TestLevelTextOneRule (ruling B26): create's data-level-text and
// list.set's levels[].label are one fact in one form, checked by one
// rule: each text gets the same verdict, in the same words, from both
// (create's message names the attribute first, as its every message
// does).
func TestLevelTextOneRule(t *testing.T) {
	for _, c := range []struct {
		text  string
		level int
		ok    bool
	}{
		{"%1.", 0, true},
		{"%10", 0, true},
		{"%1%10", 0, true},
		{"%1.%2.", 1, true},
		{"(%1)", 0, true},
		{"%2.", 0, false},
		{"%0", 0, false},
		{"50%", 0, false},
		{"%a.", 2, false},
		{"%1.%3", 1, false},
	} {
		in := `<ol data-level="` + strconv.Itoa(c.level) + `" data-level-text="` + c.text + `"><li>a</li></ol>`
		_, err := Build(in)
		var ce *Error
		if err != nil && !errors.As(err, &ce) {
			t.Fatalf("%s: %v", in, err)
		}
		levels := make([]ops.ListLevel, c.level+1)
		for i := range levels {
			levels[i] = ops.ListLevel{Format: "decimal", Label: "%" + strconv.Itoa(i+1) + "."}
		}
		levels[c.level].Label = c.text
		_, d := ops.NewPlan(ops.SourceHash("sha256:"+strings.Repeat("0", 64)), "Ann", ops.ModeDirect,
			&ops.SetList{At: []ops.ParagraphAddress{"0000000A"}, Level: ops.Whole(c.level), Levels: &levels})
		if c.ok {
			if err != nil || d != nil {
				t.Errorf("%q at level %d: create %v, list.set %+v; want both to accept", c.text, c.level, err, d)
			}
			continue
		}
		path := "ops[0].levels[" + strconv.Itoa(c.level) + "].label"
		switch {
		case ce == nil || ce.Code != "invalid_operation" || ce.Path != "html@data-level-text":
			t.Errorf("%q at level %d: create %v, want invalid_operation at html@data-level-text", c.text, c.level, err)
		case d == nil || d.Code != "invalid_operation" || d.Path != path:
			t.Errorf("%q at level %d: list.set %+v, want invalid_operation at %s", c.text, c.level, d, path)
		case d.Message != strings.TrimPrefix(ce.Msg, "data-level-text: "):
			t.Errorf("%q at level %d: list.set says %q, create %q", c.text, c.level, d.Message, ce.Msg)
		}
	}
}

// TestStoredLevelTextFault (ruling B26): a stored level text the rule
// refuses as a new value ("50%", %2 at level 0) is shown in
// data-level-text as stored, and its data-marker is left out.
func TestStoredLevelTextFault(t *testing.T) {
	for _, text := range []string{"50%", "%2.", "%0"} {
		doc := withPart(t, created(t, `<ol><li>a</li><li>b</li></ol>`), "word/numbering.xml", func(x string) string {
			return strings.Replace(x, `<w:lvlText w:val="%1."/>`, `<w:lvlText w:val="`+text+`"/>`, 1)
		})
		m := markupOf(t, doc)
		if !strings.Contains(m, `data-level-text="`+text+`"`) {
			t.Errorf("%q: read does not show the stored text:\n%s", text, m)
		}
		if strings.Contains(m, "data-marker") {
			t.Errorf("%q: read shows a marker:\n%s", text, m)
		}
	}
}
