package integrity

import (
	"io/fs"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/repo"
)

// docxCorpus returns the .docx corpus (DOCX_CORPUS), or "" when it is
// unset; make corpus sets it.
func docxCorpus(t *testing.T) string {
	t.Helper()
	return corpustest.Dir(t, "DOCX_CORPUS")
}

// docxFiles returns the .docx files under dir, skipping build output and
// agent worktrees.
func docxFiles(t *testing.T, dir string) []string {
	t.Helper()
	var out []string
	err := filepath.WalkDir(dir, func(path string, d fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		if d.IsDir() {
			switch d.Name() {
			case "target", ".git", ".claude", "node_modules", ".worktrees":
				return filepath.SkipDir
			}
			return nil
		}
		if strings.HasSuffix(strings.ToLower(path), ".docx") {
			out = append(out, path)
		}
		return nil
	})
	if err != nil {
		t.Fatal(err)
	}
	return out
}

// checkedFiles returns the committed documents (testdata/docx) and the
// corpus's, each named by its path relative to the repository or to the
// corpus.
func checkedFiles(t *testing.T) []corpustest.File {
	t.Helper()
	root, err := repo.Root()
	if err != nil {
		t.Fatal(err)
	}
	roots := []string{root}
	paths := docxFiles(t, filepath.Join(root, "testdata", "docx"))
	if c := docxCorpus(t); c != "" {
		paths = append(paths, docxFiles(t, c)...)
		roots = []string{c, root}
	}
	return corpustest.Files(paths, roots...)
}

// TestCorpus checks every committed document and every one of the corpus
// without panicking, and every sixteenth twice, for determinism. The
// documents run in parallel; which are checked twice goes by their place
// in the full list, whatever the shard.
func TestCorpus(t *testing.T) {
	ran := corpustest.Each(t, checkedFiles(t), func(t *testing.T, f corpustest.File) {
		data, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		a := Check(data)
		if f.Index%16 != 0 {
			return
		}
		if b := Check(data); !slices.Equal(a.Kinds(), b.Kinds()) {
			t.Errorf("%s: findings differ between runs", f.Name)
		}
	})
	t.Logf("%d documents", len(ran))
}
