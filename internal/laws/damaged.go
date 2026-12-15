package laws

import (
	"archive/zip"
	"bytes"
	"encoding/binary"
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// Damage is how Damaged breaks a zip member.
type Damage int

const (
	// DamagedCRC gives the member a wrong checksum in the central
	// directory: reading it fails, copying its raw entry does not (as
	// libreoffice ofz35597-1.pptx's ppt/slides/slide1.xml).
	DamagedCRC Damage = iota
	// DamagedHeader breaks the signature of the member's local header:
	// neither reading nor copying it works (as libreoffice
	// ofz46160-1.pptx's slide layout relationships).
	DamagedHeader
)

// Damaged returns the path of a copy of the zip at src, in a new
// temporary directory, with the member name (a zip name, such as
// "ppt/slides/slide2.xml") broken as how says. Every other byte is
// src's.
func Damaged(t testing.TB, src, name string, how Damage) string {
	t.Helper()
	b, err := os.ReadFile(src) //nolint:gosec // G304: a test fixture the caller built
	if err != nil {
		t.Fatal(err)
	}
	found := false
	for i := 0; ; {
		j := bytes.Index(b[i:], []byte("PK\x01\x02"))
		if j < 0 || i+j+46 > len(b) {
			break
		}
		h := b[i+j:]
		n := int(binary.LittleEndian.Uint16(h[28:]))
		if 46+n <= len(h) && string(h[46:46+n]) == name {
			found = true
			switch how {
			case DamagedCRC:
				binary.LittleEndian.PutUint32(h[16:], binary.LittleEndian.Uint32(h[16:])^0xFFFFFFFF)
			case DamagedHeader:
				off := int(binary.LittleEndian.Uint32(h[42:]))
				if off+4 > len(b) {
					t.Fatalf("Damaged: %s: local header offset %d is out of range", name, off)
				}
				copy(b[off:], "XXXX")
			}
			break
		}
		i += j + 4
	}
	if !found {
		t.Fatalf("Damaged: %s has no member %s", src, name)
	}
	out := filepath.Join(t.TempDir(), filepath.Base(src))
	if err := os.WriteFile(out, b, 0o600); err != nil { //nolint:gosec // G703: out is in the test's own temporary directory
		t.Fatal(err)
	}
	return out
}

// DamagedMemberSave checks contract sections 2 and 10 for a zip member
// of the package at src that the plan file plan does not touch, through
// a tool's command line: with the member's checksum wrong, apply saves
// and copies the member through as it was; with its local header broken,
// so that it cannot be copied either, apply (and its dry run) is
// invalid_document naming the member, writes nothing, and carries no
// internal error prefix.
func DamagedMemberSave(t *testing.T, run CLI, src, plan, member string) {
	t.Helper()
	for _, how := range []Damage{DamagedCRC, DamagedHeader} {
		in := Damaged(t, src, member, how)
		out := filepath.Join(t.TempDir(), "out"+filepath.Ext(src))
		for _, args := range [][]string{{"apply", in, plan, "--dry-run"}, {"apply", in, plan, "-o", out}} {
			var stdout, stderr bytes.Buffer
			code := run(args, &stdout, &stderr)
			if how == DamagedCRC {
				if code != 0 {
					t.Errorf("checksum: %v: exit %d %s", args[2:], code, stderr.String())
				}
				continue
			}
			var e struct {
				Errors []struct{ Code, Path, Message, Detail string } `json:"errors"`
			}
			if err := json.Unmarshal(stderr.Bytes(), &e); err != nil || code != 1 || len(e.Errors) != 1 {
				t.Fatalf("header: %v: exit %d %s", args[2:], code, stderr.String())
			}
			got := e.Errors[0]
			if got.Code != "invalid_document" || !strings.Contains(got.Message, member) {
				t.Errorf("header: %v: %+v, want invalid_document naming %s", args[2:], got, member)
			}
			if p := Unexplained(got.Message + " " + got.Detail); p != "" {
				t.Errorf("header: %v: the error carries %q: %+v", args[2:], p, got)
			}
		}
		_, err := os.Stat(out)
		switch {
		case how == DamagedHeader && !os.IsNotExist(err):
			t.Errorf("header: a failed apply wrote %s", out)
		case how == DamagedCRC && err != nil:
			t.Errorf("checksum: %v", err)
		case how == DamagedCRC:
			raw := func(path string) []byte {
				b, err := os.ReadFile(path) //nolint:gosec // G304: test files
				if err != nil {
					t.Fatal(err)
				}
				return b
			}
			if !bytes.Contains(raw(out), rawEntry(t, raw(in), member)) {
				t.Errorf("checksum: the output does not keep %s's damaged entry", member)
			}
		}
	}
}

// rawEntry returns the compressed bytes of member in the zip b, as its
// central directory sizes them.
func rawEntry(t testing.TB, b []byte, member string) []byte {
	t.Helper()
	r, err := zip.NewReader(bytes.NewReader(b), int64(len(b)))
	if err != nil {
		t.Fatal(err)
	}
	for _, f := range r.File {
		if f.Name == member {
			off, err := f.DataOffset()
			if err != nil {
				t.Fatal(err)
			}
			return b[off : off+int64(f.CompressedSize64)] //nolint:gosec // G115: a test fixture's sizes
		}
	}
	t.Fatalf("no member %s", member)
	return nil
}
