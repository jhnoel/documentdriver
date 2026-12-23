package main

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/repo"
)

// TestNotices checks that the packages carry the notices of the crates and
// the compiler the repository builds with.
func TestNotices(t *testing.T) {
	root, err := repo.Root()
	if err != nil {
		t.Fatal(err)
	}
	if err := checkNotices(root); err != nil {
		t.Error(err)
	}
}

// TestMissingNotices checks that a crate, a crate's version, a compiler and
// a file without a notice in the packages are each refused.
func TestMissingNotices(t *testing.T) {
	const lock = "version = 4\n\n[[package]]\nname = \"a\"\nversion = \"1.0.0\"\nsource = \"registry\"\n\n[[package]]\nname = \"ours\"\nversion = \"0.0.0\"\n"
	const toolchain = "[toolchain]\nchannel = \"1.2.3\"\n"
	whole := []string{"rust/crates/a-1.0.0.txt", "rust/1.2.3/COPYRIGHT-library.html"}
	for _, c := range []struct {
		name, lock, toolchain string
		packed                []string
		want                  string
	}{
		{"whole", lock, toolchain, whole, ""},
		{"another version", strings.Replace(lock, "1.0.0", "1.0.1", 1), toolchain, whole, "the crate a 1.0.1"},
		{"another crate", lock + "\n[[package]]\nname = \"b\"\nversion = \"2.0.0\"\nsource = \"git\"\n", toolchain, whole, "the crate b 2.0.0"},
		{"another form", strings.Replace(lock, "\nsource", "\nother = 1\nsource", 1), toolchain, whole, "not all of the 1 outside crates"},
		{"another compiler", lock, strings.Replace(toolchain, "1.2.3", "1.2.4", 1), whole, "Rust 1.2.4"},
		{"no compiler", lock, "", whole, "pins no compiler"},
		{"not packed", lock, toolchain, whole[:1], "licenseFiles lacks the notice rust/1.2.3/"},
	} {
		err := missingNotices(c.lock, c.toolchain, whole, c.packed)
		if (err == nil) != (c.want == "") || err != nil && !strings.Contains(err.Error(), c.want) {
			t.Errorf("%s: got %v, want %q", c.name, err, c.want)
		}
	}
}
