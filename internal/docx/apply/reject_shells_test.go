package apply

import (
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/laws"
)

// inputShells are paragraphs whose marks hold empty property containers
// as the input stored them: an empty w:rPr in a w:pPr (both spellings)
// and an empty w:pPr. Settling a revision elsewhere never drops them
// (R4: what the input stored stays).
var inputShells = []string{
	`<w:p w14:paraId="5C000001"` + deleteLastWord + `><w:pPr><w:rPr></w:rPr></w:pPr><w:r><w:t>x</w:t></w:r></w:p>`,
	`<w:p w14:paraId="5C000002"` + deleteLastWord + `><w:pPr><w:rPr/></w:pPr><w:r><w:t>y</w:t></w:r></w:p>`,
	`<w:p w14:paraId="5C000003"` + deleteLastWord + `><w:pPr/><w:r><w:t>z</w:t></w:r></w:p>`,
}

// TestRejectShellsRows: a tracked paragraph.delete then revision.reject
// all gives the input's story part back byte for byte (R2), in the body,
// a header and a footer: deleting a middle paragraph (its mark gets a
// w:del in containers created for it) and deleting the story's last
// paragraph (P's mark gets a w:del, L's mark a w:rPrChange in containers
// created for it, ruling B37, and a w:pPrChange when L had no paragraph
// properties). The input's own empty mark containers,
// in other paragraphs, are kept after reject, after accept and in
// direct mode, which reads as track then accept.
func TestRejectShellsRows(t *testing.T) {
	shells := strings.Join(inputShells, "")
	for _, row := range []struct {
		name, inner, target string
	}{
		{"a middle paragraph", shells + joinPara(joinPID, "", "a") + joinPara(joinLID, "", "b"), joinPID},
		{"the last paragraph, mark formatting swapped", shells + joinPara(joinPID, `<w:rPr><w:b/></w:rPr>`, "a") + joinPara(joinLID, "", "b"), joinLID},
		{"the last paragraph, its mark formatting removed", shells + joinPara(joinPID, "", "a") + joinPara(joinLID, `<w:rPr><w:i/></w:rPr>`, "b"), joinLID},
		{"the last paragraph, without properties, takes P's", shells + joinPara(joinPID, `<w:jc w:val="center"/>`, "a") + joinPara(joinLID, "", ""), joinLID},
	} {
		for _, story := range []string{"body", "header", "footer"} {
			name := story + ": " + row.name
			src := joinDoc(t, story, row.inner)
			part := joinStoryPart[story]
			in := string(zipEntries(t, mustRead(t, src))[part])
			del := &ops.DeleteParagraphs{At: []ops.ParagraphAddress{ops.ParagraphAddress(row.target)}}
			dir := t.TempDir()
			track, rejected := filepath.Join(dir, "track.docx"), filepath.Join(dir, "rejected.docx")
			if err := applySpecs(t, src, track, laws.Track, del); err != nil {
				t.Fatalf("%s: %v", name, err)
			}
			if err := settleFile(track, rejected, false); err != nil {
				t.Fatalf("%s: rejecting: %v", name, err)
			}
			if out := string(zipEntries(t, mustRead(t, rejected))[part]); out != in {
				t.Errorf("%s: track then reject changed %s:\n%s", name, part, firstDifference(in, out))
			}
			direct, settled, err := directTrackAccept(t, name, src, del)
			if err != nil {
				t.Fatalf("%s: refused: %v", name, err)
			}
			for kind, path := range map[string]string{"direct": direct, "track then accept": settled} {
				out := string(zipEntries(t, mustRead(t, path))[part])
				for _, p := range inputShells {
					if !strings.Contains(out, p) {
						t.Errorf("%s, %s: the input's paragraph %s is not kept:\n%s", name, kind, p, out)
					}
				}
			}
		}
	}
}
