package opc

import (
	"errors"
	"io/fs"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// TestWriteErrorExplain checks that a save that cannot write its target
// is a *WriteError for the target: errors.Is still sees the file system
// cause, Explain names the target and the reason but never the temporary
// file, and a failure at a later stage (here the rename, by fault hook)
// is wrapped the same and leaves no temporary file behind.
func TestWriteErrorExplain(t *testing.T) {
	missing := filepath.Join(t.TempDir(), "missing", "out.bin")
	err := WriteFile(missing, []byte("x"), 0o600)
	we, ok := errors.AsType[*WriteError](err)
	if !ok || !errors.Is(err, fs.ErrNotExist) {
		t.Fatalf("WriteFile into a missing folder: %v; want a *WriteError for ErrNotExist", err)
	}
	if want := "cannot write " + missing + ": no such file or directory"; we.Explain() != want {
		t.Errorf("Explain = %q, want %q", we.Explain(), want)
	}

	dir := t.TempDir()
	dst := filepath.Join(dir, "out.bin")
	boom := errors.New("injected")
	restore := SetFaultHookFor(dst, func(stage, _ string) error {
		if stage == StageRename {
			return boom
		}
		return nil
	})
	err = WriteFile(dst, []byte("x"), 0o600)
	restore()
	we, ok = errors.AsType[*WriteError](err)
	if !ok || !errors.Is(err, boom) || we.Explain() != "cannot write "+dst+": injected" {
		t.Errorf("a failed rename: %v; want a *WriteError explained as %q", err, "cannot write "+dst+": injected")
	}
	entries, rerr := os.ReadDir(dir)
	if rerr != nil {
		t.Fatal(rerr)
	}
	for _, e := range entries {
		if strings.HasSuffix(e.Name(), ".tmp") || e.Name() == "out.bin" {
			t.Errorf("a failed write left %s", e.Name())
		}
	}

	if err := WriteFile(dst, []byte("whole"), 0o600); err != nil {
		t.Fatalf("WriteFile: %v", err)
	}
	if got, err := os.ReadFile(dst); err != nil || string(got) != "whole" {
		t.Errorf("WriteFile wrote %q, %v", got, err)
	}
}
