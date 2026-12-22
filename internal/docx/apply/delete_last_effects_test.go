package apply

import (
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/opc"
)

// deleteLastEffects are run properties with w14 text effects, as Word
// writes them after the schema's own.
const deleteLastEffects = `<w:sz w:val="40"/><w14:textOutline w14:w="9525"><w14:noFill/></w14:textOutline><w14:ligatures w14:val="standardContextual"/>`

// deleteLastEffectsDoc is deleteLastDoc with the mark run properties of
// 3C000001 set to first and those of 3C000002 to last.
func deleteLastEffectsDoc(t *testing.T, first, last string) string {
	t.Helper()
	src, err := os.ReadFile(deleteLastDoc(t))
	if err != nil {
		t.Fatal(err)
	}
	entries := zipEntries(t, src)
	doc := string(entries["word/document.xml"])
	open := `<w:p w14:paraId="3C000001"` + deleteLastWord + `>`
	const mark = `<w:rPr><w:b/></w:rPr>`
	if !strings.Contains(doc, open+`<w:r>`) || !strings.Contains(doc, mark) {
		t.Fatalf("unexpected body: %s", doc)
	}
	doc = strings.Replace(doc, mark, `<w:rPr>`+last+`</w:rPr>`, 1)
	doc = strings.Replace(doc, open, open+`<w:pPr><w:rPr>`+first+`</w:rPr></w:pPr>`, 1)
	if !strings.Contains(doc[:strings.Index(doc, "<w:body>")], "xmlns:w14=") {
		doc = strings.Replace(doc, "<w:document ", `<w:document xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" `, 1)
	}
	members := []opc.ZipMember{{Name: "[Content_Types].xml", Body: string(entries["[Content_Types].xml"])}}
	for name, b := range entries {
		switch name {
		case "[Content_Types].xml":
		case "word/document.xml":
			members = append(members, opc.ZipMember{Name: name, Body: doc})
		default:
			members = append(members, opc.ZipMember{Name: name, Body: string(b)})
		}
	}
	b, err := opc.BuildZip(members...)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "effects.docx")
	if err := os.WriteFile(path, b, 0o600); err != nil {
		t.Fatal(err)
	}
	return path
}

// markOf returns the content of the mark run properties of the last body
// paragraph of the document at path.
func markOf(t *testing.T, path string) string {
	t.Helper()
	b, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	doc := string(zipEntries(t, b)["word/document.xml"])
	p := doc[strings.LastIndex(doc, "<w:p "):]
	m := regexp.MustCompile(`(?s)<w:pPr>.*?<w:rPr>(.*)</w:rPr>.*?</w:pPr>`).FindStringSubmatch(p)
	if m == nil {
		t.Fatalf("no mark run properties: %s", p)
	}
	return m[1]
}

// TestDeleteLastMarkEffects checks that deleting the body's last
// paragraph gives what remains the previous mark's run properties whole,
// text effects included and in their order, whichever of the two marks
// has them; tracked, accepting gives the same and rejecting gives back the
// last paragraph's own.
func TestDeleteLastMarkEffects(t *testing.T) {
	const plain = `<w:b/>`
	for _, tc := range []struct{ name, first, last string }{
		{"previous", deleteLastEffects, plain},
		{"last", plain, deleteLastEffects},
		{"both", deleteLastEffects, `<w:b/><w14:ligatures w14:val="none"/>`},
		{"only effects", `<w14:ligatures w14:val="none"/><w14:cntxtAlts/>`, plain},
	} {
		t.Run(tc.name, func(t *testing.T) {
			src := deleteLastEffectsDoc(t, tc.first, tc.last)
			dir := t.TempDir()
			del := &ops.DeleteParagraphs{At: []ops.ParagraphAddress{"3C000002"}}
			direct := filepath.Join(dir, "direct.docx")
			if _, err := commitPlan(t, src, direct, "direct", del); err != nil {
				t.Fatal(err)
			}
			if got := markOf(t, direct); got != tc.first {
				t.Errorf("direct: mark %s, want %s", got, tc.first)
			}
			tracked := filepath.Join(dir, "tracked.docx")
			if _, err := commitPlan(t, src, tracked, "track", del); err != nil {
				t.Fatal(err)
			}
			for _, s := range []struct {
				name, want string
				op         ops.Spec
			}{
				{"accept", tc.first, &ops.AcceptRevisions{All: true}},
				{"reject", tc.last, &ops.RejectRevisions{All: true}},
			} {
				out := filepath.Join(dir, s.name+".docx")
				if _, err := commitPlan(t, tracked, out, "direct", s.op); err != nil {
					t.Fatal(err)
				}
				if got := markOf(t, out); got != s.want {
					t.Errorf("%s: mark %s, want %s", s.name, got, s.want)
				}
			}
		})
	}
}
