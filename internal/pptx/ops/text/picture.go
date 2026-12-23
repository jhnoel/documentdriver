package text

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/pptx/derive"
)

// PictureFallback reports whether another mc:AlternateContent version of
// the object is a picture of its text, for programs that cannot show its
// equations: PowerPoint fills the fallback shape, or the table cell, with
// the picture and leaves its text one transparent space. The text
// operations leave such a version alone, so after an edit its picture
// shows the text as it was.
func PictureFallback(o Object) bool {
	for _, p := range pictureBranches(o) {
		if p {
			return true
		}
	}
	return false
}

// pictureBranches reports, for each branch of the object, whether it is a
// picture of the projected branch's text: that text holds an equation, and
// the branch is a picture, or filled with one, and shows no text itself.
func pictureBranches(o Object) []bool {
	out := make([]bool, o.Branches())
	if len(out) == 1 || len(heldIn(o.TextBody(0)).eqs) == 0 || pictured(o, 0) {
		return out
	}
	for i := 1; i < len(out); i++ {
		out[i] = pictured(o, i) && blank(o.TextBody(i))
	}
	return out
}

// pictured reports whether branch i of the object is a picture (p:pic), or
// a shape or table cell with a picture fill of its own.
func pictured(o Object, i int) bool {
	body := o.TextBody(i)
	if body == nil {
		return derive.Is(o.Elem(i), derive.PML, "pic")
	}
	e := body.Parent()
	if e == nil {
		return false
	}
	props := derive.Child(e, derive.PML, "spPr")
	if props == nil {
		props = derive.Child(e, derive.DML, "tcPr")
	}
	return props != nil && derive.Child(props, derive.DML, "blipFill") != nil
}

// blank reports whether a text body (or nil) holds nothing but spaces.
func blank(body *tree.Node) bool {
	if body == nil {
		return true
	}
	for _, p := range ReadBody(body).Paras {
		for _, r := range p.Runs {
			if r.held() || strings.TrimSpace(r.Text) != "" {
				return false
			}
		}
	}
	return true
}
