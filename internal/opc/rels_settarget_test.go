package opc

import (
	"bytes"
	"errors"
	"testing"
)

// TestRelsSetTarget: SetTarget changes only the Target attribute of the
// relationship it names (the rest of the relationships part keeps its
// bytes, Get reads the new target back), setting the target a
// relationship already has changes nothing, setting it back to the
// input's value leaves the package unmodified, and an id the part does
// not have, or a source with no relationships part, is ErrNoRelationship.
func TestRelsSetTarget(t *testing.T) {
	p := reachPackage(t, false)
	rels, err := p.Rels("/x/a.xml")
	if err != nil {
		t.Fatal(err)
	}
	pt, err := p.Part(rels.Name())
	if err != nil {
		t.Fatal(err)
	}
	orig, err := pt.Original()
	if err != nil {
		t.Fatal(err)
	}
	if err := rels.SetTarget("r2", "/x/c.xml"); err != nil {
		t.Fatal(err)
	}
	if mod, _ := p.Modified(); mod {
		t.Fatal("setting the current target modified the package")
	}
	if err := rels.SetTarget("r2", "#'New Name'!A1"); err != nil {
		t.Fatal(err)
	}
	if r, _ := rels.Get("r2"); r.Target != "#'New Name'!A1" {
		t.Errorf("Get after SetTarget: %q", r.Target)
	}
	doc, err := pt.Tree()
	if err != nil {
		t.Fatal(err)
	}
	want := bytes.Replace(orig, []byte(`Target="/x/c.xml"`), []byte(`Target="#'New Name'!A1"`), 1)
	if got := doc.Bytes(); !bytes.Equal(got, want) {
		t.Errorf("relationships part:\n got %s\nwant %s", got, want)
	}
	if mod, _ := p.Modified(); !mod {
		t.Error("package not modified after a new target")
	}
	if err := rels.SetTarget("r2", "/x/c.xml"); err != nil {
		t.Fatal(err)
	}
	if mod, _ := p.Modified(); mod {
		t.Error("setting the target back left the package modified")
	}
	if err := rels.SetTarget("r9", "x"); !errors.Is(err, ErrNoRelationship) {
		t.Errorf("unknown id: %v, want ErrNoRelationship", err)
	}
	none, err := p.Rels("/x/d.xml")
	if err != nil {
		t.Fatal(err)
	}
	if err := none.SetTarget("r1", "x"); !errors.Is(err, ErrNoRelationship) {
		t.Errorf("no relationships part: %v, want ErrNoRelationship", err)
	}
	if p.Has(none.Name()) {
		t.Error("SetTarget created a relationships part")
	}
}
