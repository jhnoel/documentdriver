package opc

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// TestRelsGetIndex: Get answers from its id index only while the index
// is true: after Remove, Add and edits made on the tree directly
// (renaming an id, removing an element) it finds what a scan finds.
func TestRelsGetIndex(t *testing.T) {
	p := reachPackage(t, false)
	rels, err := p.Rels("/x/a.xml")
	if err != nil {
		t.Fatal(err)
	}
	target := func(id string) string {
		r, ok := rels.Get(id)
		if !ok {
			return "-"
		}
		return r.Target
	}
	if got := target("r2") + " " + target("r9"); got != "/x/c.xml -" {
		t.Fatalf("before edits: %s", got)
	}
	if !rels.Remove("r1") || rels.Remove("r1") {
		t.Fatal("Remove r1 twice: want true then false")
	}
	id, err := rels.Add("urn:t", "new.xml", false)
	if err != nil {
		t.Fatal(err)
	}
	if got := target("r1") + " " + target(id); got != "- new.xml" {
		t.Errorf("after Remove and Add: %s", got)
	}
	// Edits on the tree that bypass Add and Remove, each checked while
	// the index still holds the element it changed.
	edit := func(id string, f func(e *tree.Node) error) {
		t.Helper()
		target(id) // index id's element
		for _, e := range rels.elements() {
			if v, _ := e.Attr("Id"); v == id {
				if err := f(e); err != nil {
					t.Fatal(err)
				}
				return
			}
		}
		t.Fatalf("fixture lacks %s", id)
	}
	edit("r2", func(e *tree.Node) error { return e.SetAttr("Id", "r7") })
	if got := target("r2") + " " + target("r7"); got != "- /x/c.xml" {
		t.Errorf("after renaming r2 to r7: %s", got)
	}
	edit("r3", func(e *tree.Node) error { return e.Remove() })
	if got := target("r3"); got != "-" {
		t.Errorf("after removing r3: %s", got)
	}
}

// TestRelsGetMissing: a lookup of an id the part does not have leaves
// the index as it is while the part is as parsed, and after the first
// change of each kind, made through Rels or on the tree, a lookup finds
// what a scan finds.
func TestRelsGetMissing(t *testing.T) {
	for name, c := range map[string]struct {
		change func(r *Rels) error
		id     string
		want   bool
	}{
		"add":            {func(r *Rels) error { _, err := r.Add("urn:t", "new.xml", false); return err }, "rId1", true},
		"rename":         {func(r *Rels) error { return r.elements()[1].SetAttr("Id", "r9") }, "r9", true},
		"rename, old id": {func(r *Rels) error { return r.elements()[1].SetAttr("Id", "r9") }, "r2", false},
		"remove":         {func(r *Rels) error { r.Remove("r2"); return nil }, "r2", false},
		"remove on tree": {func(r *Rels) error { return r.elements()[1].Remove() }, "r2", false},
	} {
		p := reachPackage(t, false)
		rels, err := p.Rels("/x/a.xml")
		if err != nil {
			t.Fatal(err)
		}
		if _, ok := rels.Get("r9"); ok {
			t.Fatalf("%s: the fixture has r9", name)
		}
		rels.byID["mark"] = nil
		_, found := rels.Get("rId1")
		if _, kept := rels.byID["mark"]; found || !kept {
			t.Errorf("%s: a second missing id rebuilt the index", name)
		}
		if err := c.change(rels); err != nil {
			t.Fatal(err)
		}
		for range 2 { // from a new index, then from the one built
			if _, ok := rels.Get(c.id); ok != c.want {
				t.Errorf("%s: Get(%s) = %v, want %v", name, c.id, ok, c.want)
			}
		}
	}
}
