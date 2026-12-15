package opc

import (
	"archive/zip"
	"bytes"
	"fmt"
	"io"
)

// SameStored reports whether part name is the same stored zip member in p
// and in other: in both it is an original member not edited since the
// package was opened, with the same compression method, checksum and
// sizes in its header and the same compressed bytes. Equal stored forms
// are equal contents, so a caller compares a part without decompressing
// it, and a member Save copies through compressed (a corrupt one
// included) compares equal to its source. Only compressed bytes are
// read, never decompressed. false says only that the stored forms differ
// or that a side has no such original member; the contents may still be
// equal.
func (p *Package) SameStored(other *Package, name string) (bool, error) {
	a, b := p.storedMember(name), other.storedMember(name)
	if a == nil || b == nil {
		return false, nil
	}
	if a.Method != b.Method || a.CRC32 != b.CRC32 ||
		a.CompressedSize64 != b.CompressedSize64 || a.UncompressedSize64 != b.UncompressedSize64 {
		return false, nil
	}
	same, err := sameRaw(a, b)
	if err != nil {
		return false, fmt.Errorf("opc: %s: %w", name, err)
	}
	return same, nil
}

// storedMember returns the zip entry of part name when the part is an
// original member whose content is still the stored one, or nil.
func (p *Package) storedMember(name string) *zip.File {
	m, ok := p.byName[PartKey(name)]
	if !ok || m.zf == nil || m.deleted || m.replaced || m.patch != nil || (m.doc != nil && m.doc.Modified()) {
		return nil
	}
	return m.zf
}

// sameRaw reports whether two zip entries of equal compressed size hold
// the same compressed bytes, comparing them in chunks as they stream.
func sameRaw(a, b *zip.File) (bool, error) {
	ra, err := a.OpenRaw()
	if err != nil {
		return false, err
	}
	rb, err := b.OpenRaw()
	if err != nil {
		return false, err
	}
	const chunk = 32 << 10
	x, y := make([]byte, chunk), make([]byte, chunk)
	for left := a.CompressedSize64; left > 0; {
		n := min(uint64(chunk), left)
		if _, err := io.ReadFull(ra, x[:n]); err != nil {
			return false, err
		}
		if _, err := io.ReadFull(rb, y[:n]); err != nil {
			return false, err
		}
		if !bytes.Equal(x[:n], y[:n]) {
			return false, nil
		}
		left -= n
	}
	return true, nil
}
