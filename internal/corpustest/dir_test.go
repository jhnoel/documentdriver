package corpustest

import (
	"path/filepath"
	"testing"
)

// TestDirOf checks the corpus rule of AGENTS.md: a corpus variable that
// is unset gives no directory and no error (the suite skips), a set one
// naming a directory gives it, and a set one naming nothing is an error
// (the suite fails), never a skip and never a default directory.
func TestDirOf(t *testing.T) {
	dir := t.TempDir()
	missing := filepath.Join(dir, "absent")
	for _, tc := range []struct {
		name, value, want string
		fails             bool
	}{
		{name: "unset"},
		{name: "directory", value: dir, want: dir},
		{name: "missing", value: missing, fails: true},
	} {
		t.Run(tc.name, func(t *testing.T) {
			t.Setenv("DD_TEST_CORPUS", tc.value)
			got, err := dirOf("DD_TEST_CORPUS")
			if got != tc.want || (err != nil) != tc.fails {
				t.Errorf("dirOf = %q, %v; want %q, fails %v", got, err, tc.want, tc.fails)
			}
		})
	}
}
