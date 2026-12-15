package ops

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/docx/html"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/view"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// keptImages checks the src of the images an html sends back in a part
// (ruling B41 and the lead's ruling on other srcs): read shows an image
// as <img src="assets/iN.<ext>">, a name it gives the image within the
// document (model.Assets), and an <img data-ref> keeps that image only
// with that src. The name is resolved in the document only, never
// opened as a file, and no other src (a data: or http: URL, a package
// path, none) stands for it.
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

// check refuses atom a, a placeholder sent back for ph, when it is
// written as an <img> (or <image>) whose src is not the one read shows
// for ph's image, or ph is no image read shows as an <img>:
// invalid_operation at html, naming the src sent and read's. A
// placeholder written another way (a span) is not an image sent back
// and is not checked here.
func (k *keptImages) check(a html.Atom, ph model.Placeholder) error {
	if a.Kind != html.AtomOpaque || a.AtomObject == nil || !a.Image {
		return nil
	}
	if k.of == nil {
		k.of = view.ImageSources(k.env.ReadModel(), strings.TrimPrefix(k.part, "/"))
	}
	want, ok := k.of(ph.Key)
	const rule = "an image is sent back with the src read gave it, a name the tool resolves in the document, never as a file or URL; to remove the image, leave it out of html and list its address in delete"
	switch {
	case ok && a.Src == want:
		return nil
	case ok && a.Src == "":
		return reject("invalid_operation", "html", `<img data-ref="%s"> has no src, and read shows that image as src="%s": %s`, a.Ref, want, rule)
	case ok:
		return reject("invalid_operation", "html", `<img src="%s"> is not the image at %s, which read shows as src="%s": %s`, a.Src, a.Ref, want, rule)
	}
	return reject("invalid_operation", "html", `<img src="%s"> names no image at %s, which read shows as no image: %s`, a.Src, a.Ref, rule)
}
