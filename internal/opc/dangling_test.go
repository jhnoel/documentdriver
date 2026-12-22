package opc

import (
	"testing"
)

// danglingPackage opens a package whose /x/a.xml has content body, with
// the relationships of reachPackage.
func danglingPackage(t *testing.T, body string) *Rels {
	t.Helper()
	p := reachPackage(t, false)
	pt, err := p.Part("/x/a.xml")
	if err != nil {
		t.Fatal(err)
	}
	pt.SetBytes([]byte(body))
	rels, err := p.Rels("/x/a.xml")
	if err != nil {
		t.Fatal(err)
	}
	return rels
}

// TestAddPassesOverNamedIDs: a new relationship takes no id the source
// names without having it, whatever prefix binds the relationships
// namespace, Transitional or Strict; an id Remove took out is not passed
// over, and neither is one another namespace's attribute holds.
func TestAddPassesOverNamedIDs(t *testing.T) {
	add := func(r *Rels) string {
		t.Helper()
		id, err := r.Add("urn:t", "new.xml", false)
		if err != nil {
			t.Fatal(err)
		}
		return id
	}
	for body, want := range map[string][2]string{
		`<a xmlns:r="` + nsRel + `"><b r:id="rId1"/><b r:id="rId3"/></a>`:                 {"rId2", "rId4"},
		`<a><b xmlns:q="` + nsRelStrict + `" q:embed="rId1"/><c r="rId2"/></a>`:           {"rId2", "rId3"},
		`<a xmlns:r="urn:other"><b r:id="rId1"/><c r:id="rId2"/></a>`:                     {"rId1", "rId2"},
		`<a xmlns:r="` + nsRel + `"><b r:id="rId1"/><b r:id="rId2">`:                      {"rId1", "rId2"},
		`<a xmlns:r="` + nsRel + `"><b r:id="rId1"/><b xmlns:r="urn:o" r:id="rId2"/></a>`: {"rId2", "rId3"},
	} {
		r := danglingPackage(t, body)
		if got := [2]string{add(r), add(r)}; got != want {
			t.Errorf("%s: added %v, want %v", body, got, want)
		}
	}
	r := danglingPackage(t, `<a xmlns:r="`+nsRel+`"><b r:id="rId1"/></a>`)
	r.avoidRead = true // as when an id was asked for before the content named one
	id := add(r)
	r.avoidRead = false
	if !r.Remove(id) {
		t.Fatalf("Remove %s: not found", id)
	}
	if got := add(r); got != id {
		t.Errorf("after Remove %s: added %s, want it again", id, got)
	}
}

// TestRelsGetMissing: looking up an id the relationships lack reads them
// once while they are unmodified.
func TestRelsGetMissing(t *testing.T) {
	r := danglingPackage(t, "<a/>")
	if _, ok := r.Get("r9"); ok {
		t.Fatal("r9 found")
	}
	r.byID["mark"] = nil // stays as long as the index is not rebuilt
	if _, ok := r.Get("r8"); ok {
		t.Fatal("r8 found")
	}
	if _, kept := r.byID["mark"]; !kept {
		t.Error("a missing id rebuilt the index of unmodified relationships")
	}
	id, err := r.Add("urn:t", "new.xml", false)
	if err != nil {
		t.Fatal(err)
	}
	if _, ok := r.Get(id); !ok {
		t.Errorf("%s not found after Add", id)
	}
}
