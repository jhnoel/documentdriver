package apply

import (
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// TestStoryRefsDelete (R4): a header field in a paragraph read
// addresses shows as 1A2B3C4D/opaque:1; header.set's delete names it by
// its story-wide address opaque:1 (the form the plan takes for a
// story), the field goes, and the result's deleted lists it as read
// showed it. Sending it back by that story-wide address is refused: the
// html takes back what read shows.
func TestStoryRefsDelete(t *testing.T) {
	in := storyKeepDocx(t, `<w:p w14:paraId="1A2B3C4D"><w:r><w:t xml:space="preserve">Page </w:t></w:r><w:fldSimple w:instr=" PAGE "><w:r><w:t>1</w:t></w:r></w:fldSimple></w:p>`)
	header := storyMarkups(t, in)[1]["header default"]
	if !strings.Contains(header, `data-ref="1A2B3C4D/opaque:1"`) {
		t.Fatalf("read does not address the field by its paragraph:\n%s", header)
	}
	for _, mode := range []string{laws.Direct, laws.Track} {
		path := laws.Private(t, in)
		op := `[{"op":"header.set","at":"section:1","html":"<p>Page</p><p>end</p>","delete":["opaque:1"]}]`
		r, err := runText(path, opsText(t, path, mode, op), Options{View: viewOpt})
		if err != nil {
			t.Fatal(err)
		}
		if r.Outcome == Rejected {
			t.Fatalf("%s: delete refused: %+v", mode, r.Diagnostic)
		}
		if !slices.Contains(r.Deleted, "1A2B3C4D/opaque:1") {
			t.Errorf("%s: deleted %v, want 1A2B3C4D/opaque:1", mode, r.Deleted)
		}
		out := string(zipEntries(t, r.Snapshot)["word/header1.xml"])
		if mode == laws.Direct && strings.Contains(out, "PAGE") {
			t.Errorf("%s: the field stayed:\n%s", mode, out)
		}

		path = laws.Private(t, in)
		wide := strings.Replace(header, `data-ref="1A2B3C4D/opaque:1"`, `data-ref="opaque:1"`, 1)
		r, err = runText(path, opsText(t, path, mode, setStoryOp("header", "1", "default", wide)), Options{View: viewOpt})
		if err != nil {
			t.Fatal(err)
		}
		if r.Outcome != Rejected {
			t.Errorf("%s: the field sent back as opaque:1 %v, want refused", mode, r.Outcome)
		}
	}
}
