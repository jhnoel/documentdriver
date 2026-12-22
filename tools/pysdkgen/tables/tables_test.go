package tables

import (
	"errors"
	"fmt"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	docxops "github.com/jhnoel/documentdriver/internal/docx/ops"
	pptxops "github.com/jhnoel/documentdriver/internal/pptx/ops"
	vsdxops "github.com/jhnoel/documentdriver/internal/vsdx/ops"
	xlsxops "github.com/jhnoel/documentdriver/internal/xlsx/ops"
)

// parsers are the formats' plan decoders, by format name.
var parsers = map[string]func([]byte) cli.Errors{
	"docx": func(b []byte) cli.Errors { _, errs := docxops.ParsePlan(b); return errs },
	"pptx": func(b []byte) cli.Errors {
		_, err := pptxops.ParsePlan(b)
		if err == nil {
			return nil
		}
		return cli.AsErrors(err)
	},
	"vsdx": func(b []byte) cli.Errors { _, errs := vsdxops.ParsePlan(b); return errs },
	"xlsx": func(b []byte) cli.Errors { _, errs := xlsxops.ParsePlan(b); return errs },
}

// plan returns a plan of one valid operation every format has, with the
// given top-level members before it.
func plan(members ...string) []byte {
	members = append(members, `"ops":[{"op":"document.set_properties","title":"t"}]`)
	return []byte("{" + strings.Join(members, ",") + "}")
}

// at returns the errors of errs whose path is path.
func at(errs cli.Errors, path string) cli.Errors {
	var out cli.Errors
	for _, e := range errs {
		if e.Path == path {
			out = append(out, e)
		}
	}
	return out
}

// TestSettings holds each format's Settings to its plan decoder: the
// names are the ones the decoder lists for an unknown field, a setting
// is required exactly when a plan without it is refused at its path,
// and an enumerated setting takes each listed value and refuses another.
func TestSettings(t *testing.T) {
	for _, f := range Formats() {
		parse := parsers[f.Name]
		if parse == nil {
			t.Fatalf("%s: no plan decoder in this test", f.Name)
		}
		var names, required []string
		for _, s := range f.Settings {
			names = append(names, s.Name)
			if s.Required {
				// The last value: docx change_mode direct needs no author.
				required = append(required, fmt.Sprintf("%q:%q", s.Name, s.Enum[len(s.Enum)-1]))
			}
		}
		unknown := at(parse(plan(append(slices.Clone(required), `"zz":1`)...)), "zz")
		if len(unknown) != 1 {
			t.Fatalf("%s: want one error at zz, got %v", f.Name, unknown)
		}
		want := "plan fields: ops, base, contract"
		if len(names) > 0 {
			want += ", " + strings.Join(names, ", ")
		}
		got := strings.Split(unknown[0].Hint, ", ")
		slices.Sort(got[3:])
		sorted := strings.Split(want, ", ")
		slices.Sort(sorted[3:])
		if !slices.Equal(got, sorted) {
			t.Errorf("%s: the decoder's plan fields are %q, Settings give %q", f.Name, unknown[0].Hint, want)
		}
		if errs := parse(plan(required...)); len(errs) != 0 {
			t.Errorf("%s: a plan with the required settings is refused: %v", f.Name, errors.Join(errs.Unwrap()...))
		}
		for _, s := range f.Settings {
			others := slices.DeleteFunc(slices.Clone(required), func(m string) bool { return strings.HasPrefix(m, `"`+s.Name+`"`) })
			if missing := len(at(parse(plan(others...)), s.Name)) > 0; missing != s.Required {
				t.Errorf("%s: %s required is %v, but a plan without it refused at it: %v", f.Name, s.Name, s.Required, missing)
			}
			for _, v := range s.Enum {
				if errs := at(parse(plan(append(slices.Clone(others), fmt.Sprintf("%q:%q", s.Name, v))...)), s.Name); len(errs) != 0 {
					t.Errorf("%s: %s %q is refused: %v", f.Name, s.Name, v, errs)
				}
			}
			if len(s.Enum) > 0 {
				if errs := at(parse(plan(append(slices.Clone(others), fmt.Sprintf("%q:%q", s.Name, "no-such-value"))...)), s.Name); len(errs) == 0 {
					t.Errorf("%s: %s takes a value outside %v", f.Name, s.Name, s.Enum)
				}
			}
		}
	}
}

// TestFormats checks the formats are sorted, and that each has commands
// and operations to generate from.
func TestFormats(t *testing.T) {
	fs := Formats()
	if !slices.IsSortedFunc(fs, func(a, b Format) int { return strings.Compare(a.Name, b.Name) }) {
		t.Error("Formats is not sorted by name")
	}
	for _, f := range fs {
		if f.App.Tool != f.Name || len(f.App.Commands) == 0 || len(f.Ops) == 0 {
			t.Errorf("%s: app %q with %d commands and %d operations", f.Name, f.App.Tool, len(f.App.Commands), len(f.Ops))
		}
	}
}
