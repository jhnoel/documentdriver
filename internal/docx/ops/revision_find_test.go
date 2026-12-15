package ops

import (
	"os"
	"path/filepath"
	"strings"
	"testing"

	docxedit "github.com/jhnoel/documentdriver/internal/docx/edit"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// TestFindRevisionSharesTrees (T37 C3's precondition, DOCX_CORPUS): the
// read model the resolver renders (env.ReadModel) holds the workspace's
// own trees, so the notes it says read shows are the elements
// findRevision returns from the working tree: on tdf121784, revision:3
// resolves to footnote 2's insertion in the working footnotes tree, and
// ShownNotes holds it and that note is the working tree's.
func TestFindRevisionSharesTrees(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	b, err := os.ReadFile(filepath.Join(dir, "ooxmlexport", "tdf121784.docx"))
	if err != nil {
		t.Fatal(err)
	}
	pkg, err := opc.OpenBytes(b, opc.DefaultLimits())
	if err != nil {
		t.Fatal(err)
	}
	ws, err := docxedit.New(pkg, docxedit.Options{})
	if err != nil {
		t.Fatal(err)
	}
	env := &Env{WS: ws}
	main, x, err := env.Main()
	if err != nil {
		t.Fatal(err)
	}
	snap := env.ReadModel()
	got, err := env.findRevision(snap, main, x, "3")
	if err != nil {
		t.Fatal(err)
	}
	px, ok := env.part("word/footnotes.xml")
	if !ok {
		t.Fatal("no working footnotes tree")
	}
	if strings.TrimPrefix(got.part, "/") != "word/footnotes.xml" || got.x.Root() != px.Root() || !model.IsW(got.rev, "ins") {
		t.Fatalf("revision:3 resolved to %s %v", got.part, got.rev)
	}
	shown, err := env.noteFilter(snap)
	if err != nil {
		t.Fatal(err)
	}
	if !shown.Holds(got.rev) {
		t.Error("the rendered notes do not hold the working tree's revision")
	}
	inWorking := false
	for _, n := range shown.Order {
		var root *tree.Node
		for a := n.Note; a != nil; a = a.Parent() {
			root = a
		}
		inWorking = inWorking || root == px.Doc.Node()
	}
	if !inWorking {
		t.Error("no shown note is a node of the working footnotes tree")
	}
}
