package create

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// TestCreateEmptyRunCorpus (ruling B17): read of fdo73550.docx, whose
// second paragraph is one run with a font and no content, shows that
// paragraph with no font-family, and create accepts the markup. Needs
// DOCX_CORPUS.
func TestCreateEmptyRunCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	doc, err := os.ReadFile(filepath.Join(dir, "ooxmlexport", "fdo73550.docx"))
	if err != nil {
		t.Fatal(err)
	}
	m := markupOf(t, doc)
	if strings.Count(m, `style="font-family:Segoe UI;"`) != 2 || !strings.Contains(m, `"></p>`) {
		t.Fatalf("read shows the empty paragraph with an empty run's font, or the others without theirs:\n%s", m)
	}
	created(t, m)
}
