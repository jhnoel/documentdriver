package main

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// TestKnownReadFile keeps known/read.tsv parseable and free of duplicate
// rows.
func TestKnownReadFile(t *testing.T) {
	c := testConfig(t)
	known, err := loadKnown(filepath.Join(c.baseline, "known", "read.tsv"), "corpus-lo")
	if err != nil {
		t.Fatal(err)
	}
	if len(known) == 0 {
		t.Fatal("no corpus-lo rows in known/read.tsv")
	}
}

// TestKnownDuplicateRefused holds the loaders to refusing a key listed
// twice: loadKnown would keep the last row's reason, explained the first.
func TestKnownDuplicateRefused(t *testing.T) {
	dir := t.TempDir()
	write := func(name, body string) string {
		t.Helper()
		p := filepath.Join(dir, name)
		if err := os.WriteFile(p, []byte(body), 0o600); err != nil {
			t.Fatal(err)
		}
		return p
	}
	read := write("read.tsv", "# c\nlo\ta.docx\tread-revisions\tfirst\nother\ta.docx\tread-revisions\tsame key, other set\nlo\ta.docx\tread-revisions\tsecond\n")
	if _, err := loadKnown(read, "lo"); err == nil || !strings.Contains(err.Error(), ":4: lo a.docx read-revisions is already listed at line 2") {
		t.Errorf("loadKnown duplicate: err %v", err)
	}
	// The duplicate is refused whichever set is loaded.
	if _, err := loadKnown(read, "other"); err == nil {
		t.Error("loadKnown duplicate of another set: no error")
	}
	if _, err := loadKnown(write("ok.tsv", "lo\ta.docx\tfind\tr\nlo\ta.docx\tread-revisions\tr\nx\ta.docx\tfind\tr\n"), "lo"); err != nil {
		t.Errorf("loadKnown distinct keys: %v", err)
	}
	a := write("write-a.tsv", "p/positive/s/*\t*\tproj:*\tfirst\n")
	b := write("write-b.tsv", "p/positive/s/*\ttrack\tproj:*\tother mode\n\np/positive/s/*\t*\tproj:*\tsecond\n")
	if _, err := loadKnownWrite(a, b); err == nil || !strings.Contains(err.Error(), "write-b.tsv:3: p/positive/s/* * proj:* is already listed at "+a+":1") {
		t.Errorf("loadKnownWrite duplicate across files: err %v", err)
	}
	if _, err := loadKnownWrite(write("write-d.tsv", "q/*\tdirect\tpart:*\tr\nq/*\tdirect\tpart:*\tr\n")); err == nil {
		t.Error("loadKnownWrite duplicate in one file: no error")
	}
	if _, err := loadKnownWrite(a, write("write-c.tsv", "p/positive/s/*\ttrack\tproj:*\tother mode\n")); err != nil {
		t.Errorf("loadKnownWrite distinct keys: %v", err)
	}
}
