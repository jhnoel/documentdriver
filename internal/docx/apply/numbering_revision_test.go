package apply

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/math"
	"github.com/jhnoel/documentdriver/internal/docx/read"
)

// annInserted is a run Ann inserted, with the revision id.
func annInserted(id, text string) string {
	return `<w:ins w:id="` + id + `" w:author="Ann" w:date="2026-01-02T03:04:05Z"><w:r><w:t>` + text + `</w:t></w:r></w:ins>`
}

// readObject is what read says of kind about the document at path.
func readObject(t *testing.T, path, kind string) read.Object {
	t.Helper()
	d, err := read.Read(mustRead(t, path), kind, "", read.Options{Equation: math.OMMLToLaTeX})
	if err != nil {
		t.Fatal(err)
	}
	return d.Object()
}

// TestInsertedNumbering: the numbering a paragraph was given is in the
// list of revisions, and is settled by its id and by its author.
func TestInsertedNumbering(t *testing.T) {
	mark := `<w:ins w:id="51" w:author="Bob" w:date="2026-01-02T03:04:05Z"/>`
	numbering := `<w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/>`
	path := writeDocx(t, `<w:p w14:paraId="00000001"><w:pPr>`+numbering+mark+`</w:numPr></w:pPr><w:r><w:t>one</w:t></w:r></w:p>`+
		boxPara("00000002", "two ", annInserted("52", "new")))
	revisions, _ := readObject(t, path, "revisions")["revisions"].([]any)
	if len(revisions) != 2 {
		t.Fatalf("%d revisions, want 2: %v", len(revisions), revisions)
	}
	o := revisions[0].(read.Object)
	if o["id"] != "revision:51" || o["kind"] != "ins" || o["author"] != "Bob" || o["locator"] != "numbering" || o["paragraph_index"] != 1 {
		t.Errorf("listed as %v", o)
	}
	for _, c := range []struct{ op, want string }{
		{`{"op":"revision.accept","at":"revision:51"}`, numbering + `</w:numPr>`},
		{`{"op":"revision.accept","all":true,"author":"Bob"}`, numbering + `</w:numPr>`},
		{`{"op":"revision.convert_to_formatting","at":"revision:51"}`, numbering + `</w:numPr>`},
		{`{"op":"revision.reject","at":"revision:51"}`, `<w:p w14:paraId="00000001"><w:r>`},
	} {
		r, err := runText(path, opsText(t, path, "direct", "["+c.op+"]"), Options{View: viewOpt})
		if err != nil || r.Outcome == Rejected {
			t.Errorf("%s: %v %+v", c.op, err, r)
			continue
		}
		out := string(zipEntries(t, r.Snapshot)["word/document.xml"])
		if !strings.Contains(out, c.want) || strings.Contains(out, `w:id="51"`) || !strings.Contains(out, `w:id="52"`) {
			t.Errorf("%s wrote %s", c.op, out)
		}
	}
}
