package apply

import (
	"os"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
)

// TestResultParagraphs: Result.Paragraphs is ParagraphCount of the
// output after an edit (here one paragraph more), and of the input when
// the plan changed nothing, so the CLI's unchanged count needs no
// second pass over either document.
func TestResultParagraphs(t *testing.T) {
	body := `<w:p w14:paraId="0000000A"><w:r><w:t>a</w:t></w:r></w:p>` +
		`<w:p w14:paraId="0000000B"><w:r><w:t>b</w:t></w:r></w:p>`
	path := writeDocx(t, body)
	input, err := os.ReadFile(path) //nolint:gosec // G304: the test's own file
	if err != nil {
		t.Fatal(err)
	}
	in, err := model.OpenDocument(input)
	if err != nil {
		t.Fatal(err)
	}

	edit := commit(t, path, planOf(t, path, "direct", &ops.InsertParagraph{At: ops.InsertAnchor("0000000A"), Position: "after", HTML: ops.ParagraphContent{Items: []string{"new"}}}))
	if edit.Outcome != Committed || edit.Output == nil {
		t.Fatalf("edit: %s %+v", edit.Outcome, edit.Diagnostic)
	}
	if want := ParagraphCount(edit.Output); edit.Paragraphs != want || want != 3 {
		t.Errorf("after an insert: Paragraphs = %d, ParagraphCount(Output) = %d, want 3", edit.Paragraphs, want)
	}

	path = writeDocx(t, body)
	noop := commit(t, path, planText(t, path, "track", "all", "accept"))
	if noop.Outcome != Committed || len(noop.Parts) != 0 || noop.Output != nil {
		t.Fatalf("no-op: %s %v", noop.Outcome, noop.Parts)
	}
	if want := ParagraphCount(in); noop.Paragraphs != want || want != 2 {
		t.Errorf("a no-op plan: Paragraphs = %d, ParagraphCount(input) = %d, want 2", noop.Paragraphs, want)
	}
}
