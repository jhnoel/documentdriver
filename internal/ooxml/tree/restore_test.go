package tree

import "testing"

// TestRestoreAttr: after any sequence of attribute writes, RestoreAttr of
// every attribute the writes touched gives back the start tag byte for
// byte as parsed: odd spacing, single quotes, character references and
// attribute order included. Rows are an input tag, the writes, and the
// names restored.
func TestRestoreAttr(t *testing.T) {
	const in = `<r xmlns:x="urn:x"  a = 'one&#x20;two'	b="&quot;q&quot;" x:c="3"><k/></r>`
	type write struct {
		name, value string
		remove      bool
	}
	for _, c := range []struct {
		name    string
		writes  []write
		restore []string
	}{
		{"value set and restored", []write{{name: "a", value: "one two"}}, []string{"a"}},
		{"value changed", []write{{name: "a", value: "other"}}, []string{"a"}},
		{"reference rewritten", []write{{name: "b", value: `"r"`}, {name: "b", value: `"q"`}}, []string{"b"}},
		{"removed, back in place", []write{{name: "a", remove: true}}, []string{"a"}},
		{"middle removed", []write{{name: "b", remove: true}, {name: "x:c", value: "9"}}, []string{"b", "x:c"}},
		{"added then dropped", []write{{name: "d", value: "new"}}, []string{"d"}},
		{"declaration added", []write{{name: "xmlns:y", value: "urn:y"}}, []string{"xmlns:y"}},
		{"all removed, restored out of order", []write{{name: "a", remove: true}, {name: "b", remove: true}, {name: "x:c", remove: true}}, []string{"x:c", "a", "b"}},
		{"untouched", nil, []string{"a"}},
	} {
		d := mustParse(t, in)
		r := d.Root()
		for _, w := range c.writes {
			if w.remove {
				r.RemoveAttr(w.name)
			} else if err := r.SetAttr(w.name, w.value); err != nil {
				t.Fatal(err)
			}
		}
		for _, name := range c.restore {
			if !r.RestoreAttr(name) {
				t.Fatalf("%s: RestoreAttr(%s) reported a built element", c.name, name)
			}
		}
		if got := string(d.Bytes()); got != in {
			t.Errorf("%s:\n got %s\nwant %s", c.name, got, in)
		}
	}
}

// TestOriginalAttr: the value the parsed tag held, decoded, whatever was
// written since; absent for an attribute the input lacked and for an
// element built in code.
func TestOriginalAttr(t *testing.T) {
	d := mustParse(t, `<r a='one&#x20;two'/>`)
	r := d.Root()
	if err := r.SetAttr("a", "changed"); err != nil {
		t.Fatal(err)
	}
	if err := r.SetAttr("b", "new"); err != nil {
		t.Fatal(err)
	}
	for _, c := range []struct {
		name, want string
		ok         bool
	}{{"a", "one two", true}, {"b", "", false}} {
		if got, ok := r.OriginalAttr(c.name); got != c.want || ok != c.ok {
			t.Errorf("OriginalAttr(%s) = %q, %v; want %q, %v", c.name, got, ok, c.want, c.ok)
		}
	}
	e, err := NewElement("", "", "e")
	if err != nil {
		t.Fatal(err)
	}
	if _, ok := e.OriginalAttr("a"); ok {
		t.Error("a built element has an original attribute")
	}
	if e.RestoreAttr("a") {
		t.Error("RestoreAttr on a built element reported true")
	}
}
