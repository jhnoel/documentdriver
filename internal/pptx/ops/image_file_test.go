package ops

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// TestReadImageFile: a regular file within the limit is read, through a
// link too; a device, a folder and a file over the limit are refused.
func TestReadImageFile(t *testing.T) {
	dir := t.TempDir()
	file, link := filepath.Join(dir, "a"), filepath.Join(dir, "l")
	if err := os.WriteFile(file, []byte("12345"), 0o600); err != nil {
		t.Fatal(err)
	}
	if err := os.Symlink(file, link); err != nil {
		t.Skip(err)
	}
	for _, c := range []struct {
		name  string
		limit int64
		want  string // the content, or the end of the error
	}{
		{file, 5, "12345"},
		{link, 5, "12345"},
		{file, 4, "a holds more than 4 bytes"},
		{link, 4, "l holds more than 4 bytes"},
		{os.DevNull, 5, os.DevNull + " is not a regular file"},
		{dir, 5, "is a directory"},
		{filepath.Join(dir, "no"), 5, "no such file or directory"},
	} {
		b, err := readImageFile(c.name, c.limit)
		got := string(b)
		if err != nil {
			got = err.Error()
		}
		if !strings.HasSuffix(got, c.want) || (err == nil) != (c.want == "12345") {
			t.Errorf("readImageFile(%s, %d) = %q, want %q", c.name, c.limit, got, c.want)
		}
	}
}
