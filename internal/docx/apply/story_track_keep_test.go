package apply

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/ops"
)

// TestStoryTrackKeepsPlaceholder (lead ruling on R9 and B40): header.set
// in track mode refuses a story keeping a placeholder only when the
// story cannot be paired paragraph by paragraph; read's markup of a
// header holding an image with a word changed beside the image pairs,
// so track mode applies it, the drawing's bytes unchanged, and direct
// mode leaves what track mode followed by revision.accept leaves.
func TestStoryTrackKeepsPlaceholder(t *testing.T) {
	in := imageDocx(t, imageStory)
	header := storyMarkups(t, in)[1]["header default"]
	edited := strings.Replace(header, "start line", "start row", 1)
	if edited == header {
		t.Fatalf("read shows no start line:\n%s", header)
	}
	drawing := drawingXML.FindString(partOf(t, in, "word/header1.xml"))
	at := ops.SectionAddress("section:1")
	spec := &ops.SetHeader{At: &at, HTML: edited}
	direct, settled, err := directTrackAcceptRuns(t, "a word beside an image", in, spec)
	if err != nil {
		t.Fatalf("refused: %v", err)
	}
	for mode, path := range map[string]string{"direct": direct, "track then accept": settled} {
		if out := partOf(t, path, "word/header1.xml"); !strings.Contains(out, drawing) || !strings.Contains(out, "row") {
			t.Errorf("%s: want the word changed and the drawing's bytes as they were:\n%s", mode, out)
		}
	}
}
