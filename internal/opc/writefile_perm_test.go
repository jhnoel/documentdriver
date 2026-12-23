package opc

import (
	"os"
	"path/filepath"
	"testing"
)

// TestWriteFileKeepsPrivate checks the permissions of a file WriteFile
// replaces: those asked for, without the ones the old file did not have.
func TestWriteFileKeepsPrivate(t *testing.T) {
	path := filepath.Join(t.TempDir(), "x.png")
	for _, c := range []struct{ old, want os.FileMode }{{0, 0o644}, {0o600, 0o600}, {0o666, 0o644}, {0o640, 0o640}} {
		os.Remove(path) //nolint:errcheck // absent the first time
		if c.old != 0 {
			if err := os.WriteFile(path, nil, 0o600); err != nil {
				t.Fatal(err)
			}
			if err := os.Chmod(path, c.old); err != nil {
				t.Fatal(err)
			}
		}
		if err := WriteFile(path, []byte("x"), 0o644); err != nil {
			t.Fatal(err)
		}
		st, err := os.Stat(path)
		if err != nil {
			t.Fatal(err)
		}
		if got := st.Mode().Perm(); got != c.want {
			t.Errorf("over a file with mode %o: %o, want %o", c.old, got, c.want)
		}
	}
}
