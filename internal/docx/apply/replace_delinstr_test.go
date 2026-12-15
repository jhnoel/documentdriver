package apply

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/ops"
)

// delInstrBody holds a fully tracked-deleted PAGEREF field whose
// instruction is split over two w:delInstrText runs (corpus
// deleted_pageref.docx, tdf115212.docx) (0000005A), and a field with
// no instruction text at all (corpus tdf154478.docx 138EDD4D)
// (0000005B).
const delInstrBody = `<w:p w14:paraId="0000005A"><w:r><w:t xml:space="preserve">See </w:t></w:r>` +
	`<w:del w:id="1" w:author="A" w:date="2020-01-01T00:00:00Z"><w:r><w:fldChar w:fldCharType="begin"/></w:r>` +
	`<w:r><w:delInstrText xml:space="preserve"> PAGEREF </w:delInstrText></w:r><w:r><w:delInstrText xml:space="preserve">_Toc1 \h </w:delInstrText></w:r>` +
	`<w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:delText>7</w:delText></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:del>` +
	`<w:r><w:t xml:space="preserve"> here</w:t></w:r></w:p>` +
	`<w:p w14:paraId="0000005B"><w:r><w:t xml:space="preserve">Empty </w:t></w:r><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>`

// TestReplaceDeletedFieldIdentity checks B54's round trip: read shows the
// deleted field's instruction in data-field, and that markup (and the
// field without an instruction, shown without data-field) sent back
// through paragraph.replace writes nothing in tracked and direct mode (the
// deleted field's paragraph is refused, as before B54):
// the shown instruction never becomes an edit.
func TestReplaceDeletedFieldIdentity(t *testing.T) {
	path := runPropsDocx(t, delInstrBody, runPropsStyles)
	m, err := markupOf(mustRead(t, path))
	if err != nil {
		t.Fatal(err)
	}
	ids, els := paragraphElements(m)
	if len(ids) != 2 {
		t.Fatalf("paragraphs %v in %s", ids, m)
	}
	if !strings.Contains(els["0000005A"], `data-field="PAGEREF _Toc1 \h"`) || strings.Contains(els["0000005B"], "data-field") {
		t.Errorf("markup: %s", m)
	}
	before := mustRead(t, path)
	for _, mode := range []string{"track", "direct"} {
		for _, id := range ids {
			text := planOf(t, path, mode, &ops.ReplaceParagraph{At: ops.ParagraphAddress(id), HTML: els[id]})
			r, err := runText(path, text, Options{View: viewOpt})
			if err != nil {
				t.Fatal(err)
			}
			switch {
			case r.Outcome == Rejected && id == "0000005A" && strings.Contains(r.Diagnostic.Message, "tracked change that cannot be safely preserved"):
				// Refused before B54 too: replace keeps a paragraph's
				// tracked deletion only by refusing to replace it.
			case r.Outcome != Previewed:
				t.Errorf("%s %s identity: %s %+v", mode, id, r.Outcome, r.Diagnostic)
			default:
				if c := commit(t, path, text); c.Outcome != Committed || len(c.Parts) != 0 {
					t.Errorf("%s %s identity: %s %v", mode, id, c.Outcome, c.Parts)
				}
			}
		}
	}
	if string(mustRead(t, path)) != string(before) {
		t.Error("identity replaces changed the file")
	}
}
