package formula

import (
	"strings"
	"testing"
)

// FuzzDropSheet: on any formula, DropSheet does not panic; on one that
// validates, its output validates, names the deleted sheet nowhere (a
// prefix or a 3-D end, outside another workbook), names no table of
// it, and a second pass changes nothing.
func FuzzDropSheet(f *testing.F) {
	for i, s := range fuzzSeeds {
		f.Add(s, uint8(i))
	}
	for _, s := range []string{"Gone!A1+1", "SUM(Jan:Gone!A1)", "SUM(Gone:Mar!A1,'Gone'!B:B)", "Sales[Qty]+Gone!Rate", "Gone!f(1)"} {
		f.Add(s, uint8(1))
	}
	order := []string{"Jan", "Gone", "Mar", "My Sheet"}
	tables := []string{"Sales"}
	f.Fuzz(func(t *testing.T, s string, pick uint8) {
		name := order[int(pick)%len(order)]
		d, err := DropSheet(s, Tabs{Order: order}, name, tables)
		if err != nil || Validate(s) != nil {
			return
		}
		if err := Validate(d.Text); err != nil {
			t.Fatalf("DropSheet(%q, %s) = %q, which does not validate: %v", s, name, d.Text, err)
		}
		for _, tok := range Lex(d.Text) {
			switch tok.Kind {
			case Ref, Name, Func:
				pre, _, ok := SplitQualified(tok.Text)
				if ok && !pre.HasBook && (strings.EqualFold(pre.First, name) || pre.Last != "" && strings.EqualFold(pre.Last, name)) {
					t.Fatalf("DropSheet(%q, %s) = %q still names it in %q", s, name, d.Text, tok.Text)
				}
			case StructRef:
				if table, _, ok := strings.Cut(tok.Text, "["); ok && strings.EqualFold(table, "Sales") {
					t.Fatalf("DropSheet(%q, %s) = %q still names table Sales", s, name, d.Text)
				}
			}
		}
		again, err := DropSheet(d.Text, Tabs{Order: order}, name, tables)
		if err != nil || again.Text != d.Text {
			t.Fatalf("DropSheet is not idempotent on %q: %q then %q (%v)", s, d.Text, again.Text, err)
		}
	})
}
