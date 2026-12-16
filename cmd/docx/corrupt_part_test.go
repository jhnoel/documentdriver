package main

import (
	"archive/zip"
	"bytes"
	"hash/crc32"
	"io"
	"os"
	"path/filepath"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// corruptName is the zip name of the member writeCorrupt stores with a
// wrong checksum, like the docxdriver write baseline's dirty/write:lazy
// fixtures.
const corruptName = "word/unused.xml"

// writeCorrupt writes the package writePackage writes for document plus
// a member, corruptName, holding body stored uncompressed with a central
// directory checksum that does not match it: reading it fails with
// zip.ErrChecksum, copying it compressed does not.
func writeCorrupt(t *testing.T, path, document, body string) {
	t.Helper()
	writePackage(t, path, document)
	src, err := zip.OpenReader(path)
	if err != nil {
		t.Fatal(err)
	}
	defer src.Close() //nolint:errcheck // read only
	var buf bytes.Buffer
	zw := zip.NewWriter(&buf)
	for _, f := range src.File {
		if err := zw.Copy(f); err != nil {
			t.Fatal(err)
		}
	}
	w, err := zw.CreateRaw(&zip.FileHeader{
		Name:               corruptName,
		Method:             zip.Store,
		CRC32:              crc32.ChecksumIEEE([]byte(body)) ^ 0xffffffff,
		CompressedSize64:   uint64(len(body)),
		UncompressedSize64: uint64(len(body)),
	})
	if err != nil {
		t.Fatal(err)
	}
	if _, err := w.Write([]byte(body)); err != nil {
		t.Fatal(err)
	}
	if err := zw.Close(); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(path, buf.Bytes(), 0o644); err != nil {
		t.Fatal(err)
	}
}

// storedMember returns the header and the stored (compressed) bytes of
// member name of the zip at path.
func storedMember(t *testing.T, path, name string) (zip.FileHeader, []byte) {
	t.Helper()
	zr, err := zip.OpenReader(path)
	if err != nil {
		t.Fatal(err)
	}
	defer zr.Close() //nolint:errcheck // read only
	for _, f := range zr.File {
		if f.Name != name {
			continue
		}
		r, err := f.OpenRaw()
		if err != nil {
			t.Fatal(err)
		}
		b, err := io.ReadAll(r)
		if err != nil {
			t.Fatal(err)
		}
		return f.FileHeader, b
	}
	t.Fatalf("%s: no member %s", path, name)
	return zip.FileHeader{}, nil
}

// TestApplyCorruptUntouchedPart: a member no operation touches whose
// stored checksum is wrong never blocks an edit elsewhere or the save
// (docs/contract.md, section 10). In direct and in track mode, apply
// edits document.xml, copies the corrupt member byte for byte, and
// counts it unchanged.
func TestApplyCorruptUntouchedPart(t *testing.T) {
	doc := filepath.Join(t.TempDir(), "corrupt.docx")
	writeCorrupt(t, doc, threeDoc, `<x/>`)
	inHeader, inStored := storedMember(t, doc, corruptName)
	for _, mode := range []string{"direct", "track"} {
		t.Run(mode, func(t *testing.T) {
			plan := `{"author":"Ed","change_mode":"` + mode + `","ops":[{"op":"text.revise","all":true,"edits":[{"select":"acme corp","with":"Globex Ltd","all":true}]}]}`
			out := filepath.Join(t.TempDir(), "out.docx")
			code, res, errs := applyPlan(t, doc, plan, "-o", out, "--changed", "ids")
			if code != 0 {
				t.Fatalf("apply: %d %+v", code, errs)
			}
			parts, _ := res["parts"].([]any)
			for _, p := range parts {
				if p == "/"+corruptName {
					t.Errorf("parts lists the untouched corrupt member: %v", parts)
				}
			}
			if got := int(unchangedOf(t, res)["parts"].(float64)) + len(parts); got != partCount(t, out) {
				t.Errorf("unchanged.parts + parts = %d, want the output's %d parts", got, partCount(t, out))
			}
			h, stored := storedMember(t, out, corruptName)
			if !bytes.Equal(stored, inStored) || h.CRC32 != inHeader.CRC32 || h.Method != inHeader.Method {
				t.Errorf("corrupt member not copied as stored: crc %08x method %d %q, want %08x %d %q",
					h.CRC32, h.Method, stored, inHeader.CRC32, inHeader.Method, inStored)
			}
			// diff of the input and its edited copy: the corrupt member
			// is the same stored form on both sides, so it is unchanged.
			d := diffCLI(t, doc, out, "--changed", "ids")
			if int(unchangedOf(t, d)["parts"].(float64)) != int(unchangedOf(t, res)["parts"].(float64)) {
				t.Errorf("diff unchanged.parts %v, apply %v", unchangedOf(t, d)["parts"], unchangedOf(t, res)["parts"])
			}
		})
	}
}

// TestDiffCorruptDifferingPart: diff of two files whose stored forms of a
// part differ, one of them unreadable, cannot say whether the part
// changed and refuses with invalid_document.
func TestDiffCorruptDifferingPart(t *testing.T) {
	a := filepath.Join(t.TempDir(), "a.docx")
	b := filepath.Join(t.TempDir(), "b.docx")
	writeCorrupt(t, a, threeDoc, `<x/>`)
	writeCorrupt(t, b, threeDoc, `<y/>`)
	code, _, errs := runCLI(t, "diff", a, b)
	if code == 0 || len(errs) != 1 || errs[0].Code != cli.CodeInvalidDocument {
		t.Errorf("diff with a differing unreadable part: %d %+v, want invalid_document", code, errs)
	}
}
