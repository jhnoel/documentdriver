package opc

import (
	"bytes"
	"io"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/splice"
)

// TestSaveKeepsLimits: a save the package's own limits would not let be
// read back is refused as reading it would be, by every way to save and
// with the files as they were; the same edit with room is saved, and what
// it saved reads under the same limits.
func TestSaveKeepsLimits(t *testing.T) {
	t.Parallel()
	x := func(n int) []byte { return []byte("<a>" + strings.Repeat("x", n-7) + "</a>") }
	set := func(name string, n int) func(*testing.T, *Package) {
		return func(t *testing.T, p *Package) {
			t.Helper()
			pt, err := p.Part(name)
			if err != nil {
				t.Fatal(err)
			}
			pt.SetBytes(x(n))
		}
	}
	add := func(t *testing.T, p *Package) {
		t.Helper()
		if _, err := p.AddPart("/c.xml", x(50), ""); err != nil {
			t.Fatal(err)
		}
	}
	grow := func(t *testing.T, p *Package) {
		t.Helper()
		pt, err := p.Part("a.xml")
		if err != nil {
			t.Fatal(err)
		}
		orig, _, err := pt.OriginalString()
		if err != nil {
			t.Fatal(err)
		}
		patch := splice.New(orig)
		if err := patch.Replace(3, 3, strings.Repeat("y", 11)); err != nil {
			t.Fatal(err)
		}
		if err := pt.SetPatch(patch); err != nil {
			t.Fatal(err)
		}
	}
	for _, tc := range []struct {
		name        string
		edit        func(*testing.T, *Package)
		tight, room Limits
		want        string
	}{
		{"part", set("a.xml", 111), Limits{MaxPartSize: 110}, Limits{MaxPartSize: 111}, "/a.xml: opc: package exceeds a safety limit: part decompresses to more than 110 bytes"},
		{"patched part", grow, Limits{MaxPartSize: 110}, Limits{MaxPartSize: 111}, "/a.xml: opc: package exceeds a safety limit: part decompresses to more than 110 bytes"},
		{"added part", add, Limits{MaxTotalSize: 249}, Limits{MaxTotalSize: 250}, "/c.xml: opc: package exceeds a safety limit: parts read decompress to more than 249 bytes in total"},
		{"total", set("b.xml", 120), Limits{MaxTotalSize: 219}, Limits{MaxTotalSize: 220}, "/b.xml: opc: package exceeds a safety limit: parts read decompress to more than 219 bytes in total"},
		// The input is over the total already: the save does not make it so.
		{"entries", add, Limits{MaxEntries: 3}, Limits{MaxEntries: 4, MaxTotalSize: 150}, "/c.xml: opc: package exceeds a safety limit: 4 zip entries (limit 3)"},
		{"ratio", set("a.xml", 5000), Limits{MaxRatio: 100, RatioMinSize: 5000}, Limits{MaxRatio: 100, RatioMinSize: 5001}, "part decompresses at more than 100:1 (5000 bytes from "},
	} {
		t.Run(tc.name, func(t *testing.T) {
			t.Parallel()
			path := buildZip(t, zipMember{"a.xml", x(100), 8}, zipMember{"b.xml", x(100), 8}, zipMember{"m.bin", make([]byte, 900), 8})
			input, err := os.ReadFile(path)
			if err != nil {
				t.Fatal(err)
			}
			out := filepath.Join(filepath.Dir(path), "out.pptx")
			if err := os.WriteFile(out, []byte("before"), 0o600); err != nil {
				t.Fatal(err)
			}
			for name, save := range map[string]func(*Package) error{
				"Save":   (*Package).Save,
				"SaveAs": func(p *Package) error { return p.SaveAs(out) },
				"Seal":   func(p *Package) error { _, err := p.Seal(); return err },
				"Zip":    func(p *Package) error { return p.WriteZip(io.Discard) },
			} {
				p := openLimits(t, path, tc.tight)
				tc.edit(t, p)
				err := save(p)
				wantLimit(t, err, tc.want)
				for file, want := range map[string][]byte{path: input, out: []byte("before")} {
					if got, err := os.ReadFile(file); err != nil || !bytes.Equal(got, want) {
						t.Errorf("%s: %s changed (%v)", name, filepath.Base(file), err)
					}
				}
			}
			if des, err := os.ReadDir(filepath.Dir(path)); err != nil || len(des) != 2 {
				t.Errorf("left behind: %v %v", des, err)
			}
			p := openLimits(t, path, tc.room)
			tc.edit(t, p)
			if err := p.Save(); err != nil {
				t.Fatalf("with room: %v", err)
			}
			if err := readPart(t, openLimits(t, path, tc.room), "a.xml"); err != nil {
				t.Errorf("reading what was saved: %v", err)
			}
		})
	}
}
