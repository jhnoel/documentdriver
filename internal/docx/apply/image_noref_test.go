package apply

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// TestImageWithoutRef (R6 nit): an <img src="assets/i1.png"> without
// data-ref in header.set or paragraph.replace html is refused
// invalid_operation at ops[0].html in the agent's terms: the message
// names the src and says to send the image back as read shows it, with
// its data-ref, and never names the internal <image/> syntax.
func TestImageWithoutRef(t *testing.T) {
	in := imageDocx(t, imageStory)
	for _, op := range []string{
		setStoryOp("header", "1", "default", `<p>x <img src="assets/i1.png"></p><p>end</p>`),
		`[{"op":"paragraph.replace","at":"` + imageParaID + `","html":"<p>x <img src=\"assets/i1.png\"></p>","delete":["` + imageParaID + `/opaque:1"]}]`,
	} {
		for _, mode := range []string{laws.Direct, laws.Track} {
			path := laws.Private(t, in)
			r, err := runText(path, opsText(t, path, mode, op), Options{View: viewOpt})
			if err != nil {
				t.Fatal(err)
			}
			d := r.Diagnostic
			if r.Outcome != Rejected || d.Code != "invalid_operation" || d.Path != "ops[0].html" ||
				strings.Contains(d.Message, "<image") || !strings.Contains(d.Message, `<img src="assets/i1.png">`) || !strings.Contains(d.Message, "data-ref") {
				t.Errorf("%s %s: %v %+v; want invalid_operation at ops[0].html naming the src and data-ref, not <image/>", mode, op, r.Outcome, d)
			}
		}
	}
}
