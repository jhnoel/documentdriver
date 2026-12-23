package opc

import (
	"archive/zip"
	"bytes"
	"encoding/binary"
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"unicode/utf16"

	"github.com/jhnoel/documentdriver/internal/ooxml/splice"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// inUTF16 returns s in UTF-16, little endian, with its byte order mark.
func inUTF16(s string) []byte {
	b := []byte{0xFF, 0xFE}
	for _, u := range utf16.Encode([]rune(s)) {
		b = binary.LittleEndian.AppendUint16(b, u)
	}
	return b
}

const (
	utf16Src  = `<?xml version="1.0" encoding="UTF-16"?><a><b>é€</b></a>`
	utf16Text = `<?xml version="1.0" encoding="UTF-8"?><a><b>é€</b></a>`
)

// utf16Package opens a package with two UTF-16 parts, a.xml and b.xml.
func utf16Package(t *testing.T) *Package {
	t.Helper()
	return open(t, buildZip(t, zipMember{ctStream, []byte(`<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>`), zip.Deflate},
		zipMember{"a.xml", inUTF16(utf16Src), zip.Deflate}, zipMember{"b.xml", inUTF16(utf16Src), zip.Deflate}))
}

// mustPart returns the part called name.
func mustPart(t *testing.T, p *Package, name string) *Part {
	t.Helper()
	pt, err := p.Part(name)
	if err != nil {
		t.Fatal(err)
	}
	return pt
}

// TestUTF16Part checks that a part stored in UTF-16 is read as text in
// UTF-8 while its bytes stay the stored ones, and that a save writes only
// the part that changed in UTF-8, however it was changed.
func TestUTF16Part(t *testing.T) {
	setText := func(n *tree.Node, s string) {
		if err := n.SetText(s); err != nil {
			t.Fatal(err)
		}
	}
	for name, edit := range map[string]func(p *Package, pt *Part) (want string){
		"tree": func(_ *Package, pt *Part) string {
			doc, err := pt.Tree()
			if err != nil {
				t.Fatal(err)
			}
			setText(doc.Root().FirstChild(), "ü")
			return strings.Replace(utf16Text, "é€", "ü", 1)
		},
		"patch": func(_ *Package, pt *Part) string {
			src, _, err := pt.OriginalString()
			if err != nil {
				t.Fatal(err)
			}
			patch := splice.New(src)
			i := strings.Index(src, "<b>")
			if err := patch.Replace(i, strings.Index(src, "</a>"), "<b/>"); err != nil {
				t.Fatal(err)
			}
			if err := pt.SetPatch(patch); err != nil {
				t.Fatal(err)
			}
			return strings.Replace(utf16Text, "<b>é€</b>", "<b/>", 1)
		},
		"bytes": func(_ *Package, pt *Part) string {
			pt.SetBytes(inUTF16(strings.Replace(utf16Src, "é", "ü", 1)))
			return strings.Replace(utf16Text, "é", "ü", 1)
		},
	} {
		t.Run(name, func(t *testing.T) {
			p := utf16Package(t)
			pt := mustPart(t, p, "a.xml")
			raw, err := pt.Bytes()
			if err != nil || !bytes.Equal(raw, inUTF16(utf16Src)) {
				t.Fatalf("Bytes = %q, %v, want the stored bytes", raw, err)
			}
			if text, err := pt.Text(); err != nil || text != utf16Text {
				t.Fatalf("Text = %q, %v", text, err)
			}
			if _, err := pt.Tree(); err != nil {
				t.Fatal(err)
			}
			if raw, err = pt.Bytes(); err != nil || !bytes.Equal(raw, inUTF16(utf16Src)) {
				t.Fatalf("Bytes with a tree = %q, %v, want the stored bytes", raw, err)
			}
			if changed, err := p.ChangedParts(); err != nil || len(changed) != 0 {
				t.Fatalf("Changed = %v, %v after reading", changed, err)
			}
			want := edit(p, pt)
			if text, err := pt.Text(); err != nil || text != want {
				t.Fatalf("Text after the edit = %q, %v, want %q", text, err, want)
			}
			out := filepath.Join(t.TempDir(), "out.pptx")
			if err := p.SaveAs(out); err != nil {
				t.Fatal(err)
			}
			q := open(t, out)
			if got, err := mustPart(t, q, "a.xml").Bytes(); err != nil || string(got) != want {
				t.Errorf("a.xml = %q, %v, want %q", got, err, want)
			}
			if got, err := mustPart(t, q, "b.xml").Bytes(); err != nil || !bytes.Equal(got, inUTF16(utf16Src)) {
				t.Errorf("b.xml = %q, %v, want the stored bytes", got, err)
			}
		})
	}
}

// TestUTF16SameText checks that writing the text a UTF-16 part has already
// is no change: the save writes the input's bytes.
func TestUTF16SameText(t *testing.T) {
	p := utf16Package(t)
	mustPart(t, p, "a.xml").SetBytes([]byte(utf16Text))
	mustPart(t, p, "b.xml").SetBytes(inUTF16(utf16Src))
	if changed, err := p.ChangedParts(); err != nil || len(changed) != 0 {
		t.Errorf("Changed = %v, %v", changed, err)
	}
	in, err := os.ReadFile(p.Path())
	if err != nil {
		t.Fatal(err)
	}
	dst := filepath.Join(t.TempDir(), "out.pptx")
	if err := p.SaveAs(dst); err != nil {
		t.Fatal(err)
	}
	if out, err := os.ReadFile(dst); err != nil || !bytes.Equal(out, in) { //nolint:gosec // G304: a path of the test's own directory
		t.Errorf("the save wrote other bytes (%v)", err)
	}
}

// TestUTF16AddPart checks that a new XML part is stored in UTF-8, and a
// new part that is not XML as it is given.
func TestUTF16AddPart(t *testing.T) {
	p := utf16Package(t)
	for name, want := range map[string]string{"/c.xml": utf16Text, "/c.bin": string(inUTF16(utf16Src))} {
		pt, err := p.AddPart(name, inUTF16(utf16Src), "")
		if err != nil {
			t.Fatal(err)
		}
		if got, err := pt.Bytes(); err != nil || string(got) != want {
			t.Errorf("%s = %q, %v, want %q", name, got, err, want)
		}
	}
}

// TestUTF16Malformed checks that malformed UTF-16 is refused by the tree
// and kept as it is.
func TestUTF16Malformed(t *testing.T) {
	odd := append(inUTF16(utf16Src), 'x')
	lone := append(inUTF16("<a>"), 0x00, 0xD8)
	p := open(t, buildZip(t, zipMember{"odd.xml", odd, zip.Deflate}, zipMember{"lone.xml", lone, zip.Deflate}))
	for name, want := range map[string][]byte{"odd.xml": odd, "lone.xml": lone} {
		pt := mustPart(t, p, name)
		if _, err := pt.Tree(); err == nil {
			t.Errorf("%s: a tree of malformed UTF-16", name)
		}
		if got, err := pt.Bytes(); err != nil || !bytes.Equal(got, want) {
			t.Errorf("%s: Bytes = %q, %v", name, got, err)
		}
	}
}

// TestUTF16Limits checks that the decoded text counts against the limits
// of a part and of all parts, also when the stored bytes are within them,
// once for each read, and that the depth limit holds for it.
func TestUTF16Limits(t *testing.T) {
	long := inUTF16("<a>" + strings.Repeat("€", 100) + "</a>") // 216 bytes, 307 as UTF-8
	deep := inUTF16(strings.Repeat("<a>", tree.MaxDepth+1) + strings.Repeat("</a>", tree.MaxDepth+1))
	path := buildZip(t, zipMember{"long.xml", long, zip.Deflate}, zipMember{"deep.xml", deep, zip.Deflate})
	for _, tc := range []struct {
		l    Limits
		want string
	}{
		{Limits{MaxPartSize: 306}, "more than 306 bytes"},
		{Limits{MaxTotalSize: 522}, "more than 522 bytes in total"},
		{Limits{MaxPartSize: 307, MaxTotalSize: 523}, ""},
	} {
		p, err := OpenWithLimits(path, tc.l)
		if err != nil {
			t.Fatal(err)
		}
		pt := mustPart(t, p, "long.xml")
		if b, err := pt.Bytes(); err != nil || len(b) != 216 {
			t.Fatalf("Bytes = %d bytes, %v", len(b), err)
		}
		for range 2 {
			_, err = pt.Tree()
			if tc.want == "" && err != nil || tc.want != "" && (!errors.Is(err, ErrLimit) || !strings.Contains(err.Error(), tc.want)) {
				t.Errorf("%+v: Tree: %v, want %q", tc.l, err, tc.want)
			}
		}
		if err := p.Close(); err != nil {
			t.Fatal(err)
		}
	}
	if _, err := mustPart(t, open(t, path), "deep.xml").Tree(); err == nil || !strings.Contains(err.Error(), "512") {
		t.Errorf("a tree deeper than the limit: %v", err)
	}
}

// TestUTF16Turns checks that a part read and forgotten in each turn
// (MarkReads) counts its stored bytes and its text once in each, however
// often the turn reads it before it forgets it, and that one that is kept
// counts neither again.
func TestUTF16Turns(t *testing.T) {
	long := inUTF16("<a>" + strings.Repeat("€", 100) + "</a>") // 216 bytes, 307 as UTF-8
	path := buildZip(t, zipMember{"long.xml", long, zip.Deflate})
	for _, tc := range []struct {
		forget bool
		later  int64
	}{{true, 523}, {false, 0}} {
		p := openLimits(t, path, Limits{MaxTotalSize: 523})
		pt := mustPart(t, p, "long.xml")
		reset := p.MarkReads()
		for turn := range 3 {
			for range 2 {
				if s, ok, err := pt.OriginalString(); err != nil || !ok || len(s) != 307 {
					t.Fatalf("turn %d: OriginalString = %d bytes, %v, %v", turn, len(s), ok, err)
				}
			}
			if tc.forget && !pt.Forget() {
				t.Fatalf("turn %d: the part is not forgotten", turn)
			}
			want := tc.later
			if turn == 0 {
				want = 523
			}
			if n := reset(); n != want {
				t.Errorf("forget %v, turn %d: %d bytes counted, want %d", tc.forget, turn, n, want)
			}
		}
	}
}
