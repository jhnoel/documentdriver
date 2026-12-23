package opc

import (
	"archive/zip"
	"bytes"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"testing"
)

// largeStored writes a package with a slide and a stored member of 1 MiB,
// and returns its path.
func largeStored(t *testing.T) string {
	t.Helper()
	var buf bytes.Buffer
	zw := zip.NewWriter(&buf)
	for _, m := range []struct {
		name string
		data []byte
	}{
		{"[Content_Types].xml", []byte(`<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>`)},
		{"a.xml", []byte("<a/>")},
		{"media/large.bin", bytes.Repeat([]byte{7}, 1<<20)},
	} {
		w, err := zw.CreateHeader(&zip.FileHeader{Name: m.name, Method: zip.Store})
		if err != nil {
			t.Fatal(err)
		}
		if _, err := w.Write(m.data); err != nil {
			t.Fatal(err)
		}
	}
	if err := zw.Close(); err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "large.zip")
	if err := os.WriteFile(path, buf.Bytes(), 0o600); err != nil {
		t.Fatal(err)
	}
	return path
}

// setA changes the part /a.xml of a largeStored package.
func setA(t *testing.T, p *Package) {
	t.Helper()
	pt, err := p.Part("/a.xml")
	if err != nil {
		t.Fatal(err)
	}
	if _, err := pt.Original(); err != nil { // read before the file changes
		t.Fatal(err)
	}
	pt.SetBytes([]byte("<b/>"))
}

// onlyFile fails unless path is the one file of its directory and holds want.
func onlyFile(t *testing.T, path string, want []byte) {
	t.Helper()
	if got, err := os.ReadFile(path); err != nil || !bytes.Equal(got, want) {
		t.Errorf("the file is not as the other program left it (%d bytes, want %d): %v", len(got), len(want), err)
	}
	if entries, err := os.ReadDir(filepath.Dir(path)); err != nil || len(entries) != 1 {
		t.Errorf("files left: %v, %v", entries, err)
	}
}

// A file that another program changes while it is being saved, at any
// stage before the rename, is left as that program wrote it.
func TestSaveKeepsFileChangedMeanwhile(t *testing.T) {
	changes := map[string]func(path string, b []byte) ([]byte, error){
		"shortened": func(path string, b []byte) ([]byte, error) {
			return b[:len(b)/2], os.Truncate(path, int64(len(b)/2))
		},
		"rewritten": func(path string, b []byte) ([]byte, error) {
			b = bytes.Replace(b, []byte{7, 7}, []byte{7, 8}, 1)
			return b, os.WriteFile(path, b, 0o600)
		},
		"replaced": func(path string, b []byte) ([]byte, error) {
			tmp := path + ".new"
			if err := os.WriteFile(tmp, b, 0o600); err != nil {
				return nil, err
			}
			return b, os.Rename(tmp, path)
		},
	}
	saves := map[string]func(p *Package) error{
		"save":  (*Package).Save,
		"close": (*Package).SaveAndClose,
		"seal": func(p *Package) error {
			s, err := p.Seal()
			if err != nil {
				return err
			}
			return p.CommitSealed(s, "")
		},
	}
	for _, stage := range []string{StageCreate, StageWrite, StageChmod, StageSync, StageClose, StageRename} {
		for how, change := range changes {
			for name, save := range saves {
				t.Run(fmt.Sprintf("%s/%s/%s", stage, how, name), func(t *testing.T) {
					path := largeStored(t)
					ageFile(t, path)
					want, err := os.ReadFile(path)
					if err != nil {
						t.Fatal(err)
					}
					p := open(t, path)
					setA(t, p)
					done := false
					defer SetFaultHook(func(st, _ string) error {
						if st != stage || done {
							return nil
						}
						done = true
						var err error
						want, err = change(path, want)
						return err
					})()
					if err := save(p); !errors.Is(err, ErrChangedOnDisk) || !done {
						t.Errorf("err = %v, changed: %v", err, done)
					}
					onlyFile(t, path, want)
				})
			}
		}
	}
}

// A save to another file, or into memory, fails when the source was
// shortened, and writes nothing.
func TestShortenedSourceIsNotCopied(t *testing.T) {
	for i := range 4 {
		edit, size := i%2 == 1, []int64{500_000, 20}[i/2]
		path := largeStored(t)
		p := open(t, path)
		if edit {
			setA(t, p)
		}
		if err := os.Truncate(path, size); err != nil {
			t.Fatal(err)
		}
		dst := filepath.Join(t.TempDir(), "out.zip")
		if err := p.SaveAs(dst); !errors.Is(err, ErrChangedOnDisk) {
			t.Errorf("edit %v, %d bytes: SaveAs: %v", edit, size, err)
		}
		if entries, err := os.ReadDir(filepath.Dir(dst)); err != nil || len(entries) != 0 {
			t.Errorf("edit %v, %d bytes: files left: %v, %v", edit, size, entries, err)
		}
		if _, err := p.Seal(); !errors.Is(err, ErrChangedOnDisk) {
			t.Errorf("edit %v, %d bytes: Seal: %v", edit, size, err)
		}
	}
}
