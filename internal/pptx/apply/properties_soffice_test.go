package apply

import (
	"archive/zip"
	"io"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/jhnoel/documentdriver/internal/soffice"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// odpMeta converts the deck at path to ODP with LibreOffice headless and
// returns the ODP's meta.xml, where LibreOffice writes the document
// properties it imported.
func odpMeta(t *testing.T, so, path string) string {
	t.Helper()
	work := t.TempDir()
	src := filepath.Join(work, "deck.pptx")
	b, err := os.ReadFile(path) //nolint:gosec // G304: the test's own output
	if err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(src, b, 0o600); err != nil {
		t.Fatal(err)
	}
	out, err := soffice.Run(soffice.Within(t, 3*time.Minute), work, so, "-env:UserInstallation=file://"+filepath.Join(work, "profile"),
		"--headless", "--norestore", "--nolockcheck", "--nodefault", "--nologo", "--convert-to", "odp", "--outdir", work, src)
	if err != nil {
		t.Fatalf("soffice: %v: %s", err, out)
	}
	zr, err := zip.OpenReader(filepath.Join(work, "deck.odp"))
	if err != nil {
		t.Fatalf("no ODP (%v): %s", err, out)
	}
	defer zr.Close()
	for _, f := range zr.File {
		if f.Name != "meta.xml" {
			continue
		}
		rc, err := f.Open()
		if err != nil {
			t.Fatal(err)
		}
		m, err := io.ReadAll(rc)
		if cerr := rc.Close(); err == nil {
			err = cerr
		}
		if err != nil {
			t.Fatal(err)
		}
		return string(m)
	}
	t.Fatal("the ODP has no meta.xml")
	return ""
}

// TestSetPropertiesLibreOffice: LibreOffice imports the core properties
// document.set_properties adds to a deck that had none, and those it
// changes in a deck that had them: the ODP it converts the output to
// carries the title, subject, creator, keywords and description. This
// is an import check, not a validity check (PowerPoint is the only
// proof that the output opens without repair; it is not run here).
func TestSetPropertiesLibreOffice(t *testing.T) {
	so := soffice.Find(os.Getenv("PPTX_SOFFICE"), "soffice", soffice.DefaultPaths...)
	if so == "" {
		t.Skip("no LibreOffice")
	}
	first := filepath.Join(t.TempDir(), "first.pptx")
	if _, err := runProps(t, testdeck.Minimal(t), first, propsOp(map[string]string{"title": "DD title &lt; one", "subject": "DD subject", "creator": "DD creator", "keywords": "DDkey1 DDkey2", "description": "DD description"})); err != nil {
		t.Fatal(err)
	}
	second := filepath.Join(t.TempDir(), "second.pptx")
	if _, err := runProps(t, first, second, propsOp(map[string]string{"title": "DD second title"})); err != nil {
		t.Fatal(err)
	}
	for _, c := range []struct {
		path string
		want []string
	}{
		{first, []string{"<dc:title>DD title &amp;lt; one</dc:title>", "<dc:subject>DD subject</dc:subject>", "DD creator", "DDkey1", "<dc:description>DD description</dc:description>"}},
		{second, []string{"<dc:title>DD second title</dc:title>", "<dc:subject>DD subject</dc:subject>"}},
	} {
		meta := odpMeta(t, so, c.path)
		for _, w := range c.want {
			if !strings.Contains(meta, w) {
				t.Errorf("%s: meta.xml lacks %s:\n%s", filepath.Base(c.path), w, meta)
			}
		}
	}
}
