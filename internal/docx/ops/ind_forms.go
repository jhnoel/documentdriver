package ops

import (
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	core "github.com/jhnoel/documentdriver/internal/ooxml/edit"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// otherIndentForms names, for each w:ind attribute an operation writes,
// the attributes that state the same indent another way: the other side
// of a first-line or hanging offset, the margin's other name (w:start
// beside w:left, w:end beside w:right: a Strict part writes the first,
// a Transitional one the second, model.Side) and, for a length, the
// character-unit forms, which Word lets override the twips ones.
// Writing one form removes the others, so a paragraph never says two
// things about one indent. A character unit (data-indent-chars) removes
// only its other character-unit names: the twips beside it are the
// length Word falls back on, and stay.
var otherIndentForms = map[string][]string{
	"firstLine":      {"hanging", "firstLineChars", "hangingChars"},
	"hanging":        {"firstLine", "firstLineChars", "hangingChars"},
	"left":           {"start", "leftChars", "startChars"},
	"right":          {"end", "rightChars", "endChars"},
	"start":          {"left", "leftChars", "startChars"},
	"end":            {"right", "rightChars", "endChars"},
	"firstLineChars": {"hangingChars"},
	"hangingChars":   {"firstLineChars"},
	"leftChars":      {"startChars"},
	"startChars":     {"leftChars"},
	"rightChars":     {"endChars"},
	"endChars":       {"rightChars"},
}

// removeOtherIndentForms removes from w:ind element ind each attribute
// that states the indent local (an attribute just written) another way
// (otherIndentForms).
func removeOtherIndentForms(h *core.Handle, ind *tree.Node, local string) error {
	for _, other := range otherIndentForms[local] {
		for _, a := range ind.Attrs() {
			if a.Name == other || strings.HasSuffix(a.Name, ":"+other) {
				if err := h.RemoveNodeAttr(ind, a.Name); err != nil {
					return err
				}
				break
			}
		}
	}
	return nil
}

// overridingChars names, for each twips attribute of w:ind an operation
// writes, the character-unit attributes that override it when nonzero
// (ECMA-376 Part 1 §17.3.1.12), in the names read resolves them under
// (view.Styles.InheritedIndentChars: the Transitional ones).
var overridingChars = map[string][]string{
	"left":      {"leftChars"},
	"right":     {"rightChars"},
	"start":     {"leftChars"},
	"end":       {"rightChars"},
	"firstLine": {"firstLineChars", "hangingChars"},
	"hanging":   {"firstLineChars", "hangingChars"},
}

// writtenIndentForm finishes the write of twips attribute local (just
// set on w:ind element ind): it removes the attributes that state the
// same indent another way (otherIndentForms), then sets to zero each
// character-unit attribute overriding local that the paragraph
// inherits nonzero (inherited, from view.InheritedIndentChars), as
// Word does, so the twips written take effect; the zero is named as the
// part's conformance class spells it (model.Side: w:startChars in a
// Strict part).
func writtenIndentForm(h *core.Handle, ind *tree.Node, local string, inherited []string) error {
	if err := removeOtherIndentForms(h, ind, local); err != nil {
		return err
	}
	for _, c := range overridingChars[local] {
		if slices.Contains(inherited, c) {
			if err := h.SetNodeAttr(ind, qname(ind, model.Side(ind, c)), "0"); err != nil {
				return err
			}
		}
	}
	return nil
}
