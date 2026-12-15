package ops

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/docx/html"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/view"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// keptImages checks the src of the images an html sends back in a part
// (ruling B41): read shows an image as <img src="assets/iN.<ext>">, a
// name it gives the image within the document (model.Assets), and the
// html names the image it keeps by that name. The name is resolved in
// the document only, never opened as a file.
type keptImages struct {
	env  *Env
	part string
	// of gives the src read shows for a placeholder's key
	// (view.ImageSources), made at the first image checked.
	of func(*tree.Node) (string, bool)
}

// keptImagesIn returns the image check of the html sent back in part.
func (env *Env) keptImagesIn(part string) *keptImages {
	return &keptImages{env: env, part: part}
}

// check refuses atom a, a placeholder sent back for ph, when it is an
// <img> whose src is an asset name (assets/...) other than the one read
// shows for ph's image, or ph is no image read shows: invalid_operation
// at html, naming the src. Another src (none, a data: URL) is not an
// asset name and is not checked: the placeholder stands for the content
// by its data-ref alone, as before.
func (k *keptImages) check(a html.Atom, ph model.Placeholder) error {
	if a.Kind != html.AtomOpaque || a.AtomObject == nil || !strings.HasPrefix(a.Src, "assets/") {
		return nil
	}
	if k.of == nil {
		k.of = view.ImageSources(k.env.ReadModel(), strings.TrimPrefix(k.part, "/"))
	}
	want, ok := k.of(ph.Key)
	switch {
	case ok && a.Src == want:
		return nil
	case ok:
		return reject("invalid_operation", "html", `<img src="%s"> is not the image at %s, which read shows as src="%s": an image is sent back with the src read gave it, a name the tool resolves in the document, never as a file`, a.Src, a.Ref, want)
	}
	return reject("invalid_operation", "html", `<img src="%s"> names no image at %s, which read shows as no image: an image is sent back with the src read gave it, a name the tool resolves in the document, never as a file`, a.Src, a.Ref)
}
