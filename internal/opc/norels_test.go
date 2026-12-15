package opc

import (
	"errors"
	"testing"
)

// TestAddWithoutPackageRels: in a package with no /_rels/.rels, adding a
// relationship to the package, or to a part that has no relationships
// part yet, fails with ErrNoPackageRels (errors.Is), with the messages it
// always had, and adds no part.
func TestAddWithoutPackageRels(t *testing.T) {
	data, err := BuildZip(
		ZipMember{Name: "[Content_Types].xml", Body: `<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">` +
			`<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/></Types>`},
		ZipMember{Name: "word/document.xml", Body: `<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"/>`},
	)
	if err != nil {
		t.Fatal(err)
	}
	for _, tc := range []struct{ source, msg string }{
		{"/", "opc: package has no /_rels/.rels"},
		{"/word/document.xml", "opc: cannot create a relationships part: package has no /_rels/.rels to model it on"},
	} {
		p, err := OpenBytes(data, DefaultLimits())
		if err != nil {
			t.Fatal(err)
		}
		before := len(p.Names())
		rels, err := p.Rels(tc.source)
		if err != nil {
			t.Fatalf("%s: %v", tc.source, err)
		}
		_, err = rels.Add("http://example.com/t", "x.xml", false)
		if !errors.Is(err, ErrNoPackageRels) || err.Error() != tc.msg {
			t.Errorf("%s: Add = %v, want ErrNoPackageRels %q", tc.source, err, tc.msg)
		}
		if got := len(p.Names()); got != before {
			t.Errorf("%s: %d parts after the failed Add, want %d", tc.source, got, before)
		}
	}
}
