package apply

import (
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// TestRubySelect: an operation whose select overlaps a ruby's text (its
// annotation かん or base text 漢, in part or whole) is refused at the
// select with operation_failed, naming the ruby's address, in both
// change modes and before anything is written; an insertion point
// inside the ruby (between its annotation and base, or within either)
// is refused the same way. Text outside the ruby, and points at its
// edges, are edited as before with the ruby kept byte for byte.
func TestRubySelect(t *testing.T) {
	in := writeDocx(t, rubyBody)
	refused := []struct{ name, op string }{
		{"replace base", `{"op":"text.replace","at":"0000000A","select":"漢","with":"X"}`},
		{"replace annotation", `{"op":"text.replace","at":"0000000A","select":"かん","with":"X"}`},
		{"replace whole ruby", `{"op":"text.replace","at":"0000000A","select":"かん漢","with":"X"}`},
		{"replace across start", `{"op":"text.replace","at":"0000000A","select":"o か","with":"X"}`},
		{"replace across end", `{"op":"text.replace","at":"0000000A","select":"漢 w","with":"X"}`},
		{"delete base", `{"op":"text.replace","at":"0000000A","select":"漢","with":""}`},
		{"revise base", `{"op":"text.revise","at":"0000000A","edits":[{"select":"漢","with":"X"}]}`},
		{"insert before base", `{"op":"text.insert","at":"0000000A","select":"漢","position":"before","with":"X"}`},
		{"insert inside annotation", `{"op":"text.insert","at":"0000000A","select":"か","position":"after","with":"X"}`},
		{"insert html before base", `{"op":"text.insert","at":"0000000A","select":"漢","position":"before","html":"X"}`},
		{"format base", `{"op":"text.format","at":"0000000A","select":"漢","bold":true}`},
		{"format across", `{"op":"text.format","at":"0000000A","select":"Hello かん漢","bold":true}`},
		{"comment base", `{"op":"comment.add","at":"0000000A","select":"漢","text":"c"}`},
		{"bookmark base", `{"op":"bookmark.add","at":"0000000A","select":"漢","name":"bm"}`},
	}
	for _, c := range refused {
		for _, mode := range []string{laws.Direct, laws.Track} {
			out := filepath.Join(t.TempDir(), "out.docx")
			err := runPlan(in, out, mode, "["+c.op+"]")
			r, ok := err.(refusal)
			if !ok || r.d.Code != "operation_failed" || !strings.HasSuffix(r.d.Path, "select") ||
				!strings.Contains(r.d.Message, "0000000A/opaque:1") || !strings.Contains(r.d.Message, "ruby") {
				t.Errorf("%s, %s: %v (path %v), want operation_failed at the select naming ruby 0000000A/opaque:1", c.name, mode, err, pathOf(r))
			}
		}
	}
	kept := []struct{ name, op, text string }{
		{"replace outside", `{"op":"text.replace","at":"0000000A","select":"world","with":"there"}`, "Hello かん漢 there."},
		{"insert at start", `{"op":"text.insert","at":"0000000A","select":"かん","position":"before","with":"X"}`, "Hello Xかん漢 world."},
		{"insert at end", `{"op":"text.insert","at":"0000000A","select":"漢","position":"after","with":"X"}`, "Hello かん漢X world."},
		{"format outside", `{"op":"text.format","at":"0000000A","select":"world","bold":true}`, "Hello かん漢 world."},
	}
	for _, c := range kept {
		for _, mode := range []string{laws.Direct, laws.Track} {
			out := filepath.Join(t.TempDir(), "out.docx")
			if err := runPlan(in, out, mode, "["+c.op+"]"); err != nil {
				t.Errorf("%s, %s: %v", c.name, mode, err)
				continue
			}
			if mode == laws.Direct {
				if got := findText(t, out, "0000000A"); got != c.text {
					t.Errorf("%s: find %q, want %q", c.name, got, c.text)
				}
			}
			if n := strings.Count(mainXML(t, out), rubyElement); n != 1 {
				t.Errorf("%s, %s: ruby kept %d times:\n%s", c.name, mode, n, mainXML(t, out))
			}
		}
	}
}

// pathOf is the path of a refusal, or "" for none.
func pathOf(r refusal) string {
	if r.d == nil {
		return ""
	}
	return r.d.Path
}
