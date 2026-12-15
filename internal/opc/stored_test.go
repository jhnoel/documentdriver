package opc

import (
	"archive/zip"
	"bytes"
	"errors"
	"hash/crc32"
	"testing"
)

// storedZip returns a zip with a deflated member a.xml holding body and a
// member bad.xml stored uncompressed holding bad under a checksum that
// does not match it, so decompressing bad.xml fails with ErrChecksum.
func storedZip(t *testing.T, body, bad string) []byte {
	t.Helper()
	var buf bytes.Buffer
	zw := zip.NewWriter(&buf)
	w, err := zw.CreateHeader(&zip.FileHeader{Name: "a.xml", Method: zip.Deflate, Modified: ZipStamp})
	if err != nil {
		t.Fatal(err)
	}
	if _, err := w.Write([]byte(body)); err != nil {
		t.Fatal(err)
	}
	w, err = zw.CreateRaw(&zip.FileHeader{
		Name:               "bad.xml",
		Method:             zip.Store,
		CRC32:              crc32.ChecksumIEEE([]byte(bad)) ^ 1,
		CompressedSize64:   uint64(len(bad)),
		UncompressedSize64: uint64(len(bad)),
	})
	if err != nil {
		t.Fatal(err)
	}
	if _, err := w.Write([]byte(bad)); err != nil {
		t.Fatal(err)
	}
	if err := zw.Close(); err != nil {
		t.Fatal(err)
	}
	return buf.Bytes()
}

// openStored opens b in memory with the default limits.
func openStored(t *testing.T, b []byte) *Package {
	t.Helper()
	p, err := OpenBytes(b, DefaultLimits())
	if err != nil {
		t.Fatal(err)
	}
	return p
}

// TestSameStored: the same stored member compares equal without being
// decompressed (a corrupt one included, and after a save copies it
// through); a different stored form, an edited part and a missing one
// do not.
func TestSameStored(t *testing.T) {
	x := openStored(t, storedZip(t, "<a>one</a>", "<b/>"))
	y := openStored(t, storedZip(t, "<a>one</a>", "<b/>"))
	z := openStored(t, storedZip(t, "<a>two</a>", "<c/>"))
	if pt, err := x.Part("/bad.xml"); err != nil {
		t.Fatal(err)
	} else if _, err := pt.Bytes(); !errors.Is(err, zip.ErrChecksum) {
		t.Fatalf("bad.xml reads with %v, want a checksum error", err)
	}

	// A save copies untouched members compressed: its output's bad.xml
	// is still the same stored member.
	var saved bytes.Buffer
	if err := x.WriteZip(&saved); err != nil {
		t.Fatal(err)
	}
	s := openStored(t, saved.Bytes())

	for _, c := range []struct {
		name string
		p, q *Package
		part string
		want bool
	}{
		{"same deflated", x, y, "/a.xml", true},
		{"same corrupt", x, y, "/bad.xml", true},
		{"corrupt after save", x, s, "/bad.xml", true},
		{"different deflated", x, z, "/a.xml", false},
		{"different corrupt", x, z, "/bad.xml", false},
		{"missing", x, y, "/none.xml", false},
		{"case-insensitive name", x, y, "/A.XML", true},
	} {
		got, err := c.p.SameStored(c.q, c.part)
		if err != nil || got != c.want {
			t.Errorf("%s: SameStored = %v, %v; want %v", c.name, got, err, c.want)
		}
	}

	// An edited part is not its stored form, even when its new bytes are
	// the old ones.
	pt, err := y.Part("/a.xml")
	if err != nil {
		t.Fatal(err)
	}
	pt.SetBytes([]byte("<a>one</a>"))
	if got, err := x.SameStored(y, "/a.xml"); err != nil || got {
		t.Errorf("edited part: SameStored = %v, %v; want false", got, err)
	}
}
