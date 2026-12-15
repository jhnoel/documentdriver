package main

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// TestStylesCSSGoOnly: read --kind styles gives each paragraph and
// character style its resolved css (2c1e4ef), which docxdriver 0.5.2 does
// not list, so compare leaves it out of the Go side; every other member
// of a style still counts. The oracle output is the recorded baseline of
// docxdriver's blank template; the Go output is the docx CLI's on the
// same file.
func TestStylesCSSGoOnly(t *testing.T) {
	oracle, err := os.ReadFile(filepath.Join("baseline", "fixtures", "crates", "docxdriver-core", "assets", "blank.docx", "read-styles.stdout"))
	if err != nil {
		t.Fatal(err)
	}
	const goOut = `{"base":"sha256:4d6a71f9c876c76d7c890745ecbbdbec6fdfb495fea91fa01cda83761e5b933d","kind":"styles","notes":[],"styles":[{"css":"font-size:12pt;line-height:1.1625;margin-bottom:8pt;","default":true,"id":"Normal","name":"Normal","type":"paragraph"},{"css":"","default":true,"id":"DefaultParagraphFont","name":"Default Paragraph Font","type":"character"},{"default":true,"id":"TableNormal","name":"Normal Table","type":"table"},{"default":true,"id":"NoList","name":"No List","type":"numbering"}]}`
	for _, c := range []struct {
		name, out, want string
	}{
		{"css only", goOut, outIdentical},
		{"name differs", strings.Replace(goOut, `"name":"Normal"`, `"name":"Body"`, 1), outDiffer},
		{"style missing", strings.Replace(goOut, `,{"default":true,"id":"NoList","name":"No List","type":"numbering"}`, "", 1), outDiffer},
	} {
		got, note := contractCompare("read-styles", oracle, 0, result{stdout: []byte(c.out)})
		if got != c.want {
			t.Errorf("%s: %s %s, want %s", c.name, got, note, c.want)
		}
	}
}
