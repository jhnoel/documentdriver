package shift

import (
	"fmt"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// ShiftSqref shifts an ST_Sqref value (space-separated cells and areas)
// for e on its own sheet (chunk K8c): each area moves or grows as Shift
// moves references; cells a delete removes leave the list; "" when none
// remains.
//
//nolint:revive // exported: the frozen API specifies this name.
func ShiftSqref(sqref string, e formula.Edit) (string, error) {
	var out []string
	for _, ref := range strings.Fields(sqref) {
		_, bad, ok := formula.ParseRefBody(ref)
		if !ok {
			return "", fmt.Errorf("invalid sqref %q", ref)
		}
		if bad {
			// #REF!, a defect the input already has: it names nothing
			// and is left as it is.
			out = append(out, ref)
			continue
		}
		// Whole rows and columns ("27:27", "C:E") shift as Shift moves
		// them.
		shifted, err := formula.Shift(ref, formula.Sheets{Own: e.Sheet}, e)
		if err != nil {
			return "", err
		}
		if shifted != "#REF!" {
			out = append(out, shifted)
		}
	}
	return strings.Join(out, " "), nil
}

// ShiftConditionalFormatting rewrites one <conditionalFormatting>
// element: its sqref (ShiftSqref) and every <formula> text of its rules
// (reanchor, then formula.Shift with sh); "" when its sqref empties.
//
//nolint:revive // exported: the frozen API specifies this name.
func ShiftConditionalFormatting(xml string, sh formula.Sheets, e formula.Edit) (string, Stats, error) {
	return rewriteSqXML(xml, e, false, true, anchored(sh, e))
}

// ShiftDataValidations rewrites a <dataValidations> element: each
// dataValidation's sqref and formula1/formula2 texts (reanchored, then
// shifted, as ShiftConditionalFormatting's); one whose sqref empties
// goes; count kept right; "" when none remains.
//
//nolint:revive // exported: the frozen API specifies this name.
func ShiftDataValidations(xml string, sh formula.Sheets, e formula.Edit) (string, Stats, error) {
	return rewriteSqXML(xml, e, true, true, anchored(sh, e))
}

// frame is one open element while rewriting an sqref element.
type frame struct {
	tag    xmlscan.Token
	remove bool
}

// anchor is what a block (a conditionalFormatting element, or one
// dataValidation) needs to rewrite its formulas: the distance from its
// top-left cell before the edit to the cell that is its top-left after
// it, where that cell was before the edit (reanchor), and its first area
// after the edit, which names it in a ref-error hazard.
type anchor struct {
	from, to formula.Cell
	first    string
}

// reanchor returns the anchor of a block whose sqref is old before e
// and shifted after it. Its formulas are relative to the top-left cell
// of its areas (sheet.TopLeft), as cell formulas are to their cell.
// When a delete removes that cell's row (column), the cell that becomes
// the top-left is one the block had further down (right), in another
// column (row) too when the areas differ in it: to keep the
// formula of every remaining cell, the formulas are first written for
// that cell's position before the edit (formula.Translate from the old
// top-left to it), and only then shifted, as Excel re-anchors them. An
// insert never moves the top-left away from its cell: from is to. A
// sqref that does not parse as areas (one with #REF!) keeps its anchor.
func reanchor(old, shifted string, e formula.Edit) anchor {
	a := anchor{first: firstField(shifted)}
	before, ok1 := sheet.SqrefBoxes(old)
	after, ok2 := sheet.SqrefBoxes(shifted)
	if !ok1 || !ok2 || len(before) == 0 || len(after) == 0 {
		return a
	}
	r, c := sheet.TopLeft(before)
	a.from = formula.Cell{Row: r, Col: c}
	r2, c2 := sheet.TopLeft(after)
	switch e.Kind {
	case formula.DeleteRows:
		if r2 >= e.At {
			r2 += e.Count
		}
		a.to = formula.Cell{Row: r2, Col: c2}
	case formula.DeleteCols:
		if c2 >= e.At {
			c2 += e.Count
		}
		a.to = formula.Cell{Row: r2, Col: c2}
	default:
		a.to = a.from
	}
	return a
}

// firstField is the first area of an sqref value ("" when it has none).
func firstField(sqref string) string {
	if f := strings.Fields(sqref); len(f) > 0 {
		return f[0]
	}
	return ""
}

// shiftAnchored rewrites one formula text of a block with anchor a for
// e: written for the block's new top-left (formula.Translate from a.from
// to a.to; when that would push a reference off the grid, the text as
// it is) and then shifted (formula.Shift with sh).
func shiftAnchored(text string, a anchor, sh formula.Sheets, e formula.Edit) (string, error) {
	if a.from != a.to {
		if moved, err := formula.Translate(text, a.from, a.to); err == nil {
			text = moved
		}
	}
	return formula.Shift(text, sh, e)
}

// anchored is shiftAnchored for sh and e, as rewriteSqXML takes it.
func anchored(sh formula.Sheets, e formula.Edit) func(string, anchor) (string, error) {
	return func(text string, a anchor) (string, error) {
		out, err := shiftAnchored(text, a, sh, e)
		return out, unlexed(err, Unlexed{Target: model.SheetID(sh.Own), Where: "a conditional format or data validation on " + sh.Own}, text)
	}
}

// rewriteSqXML rewrites one <conditionalFormatting> element (dv false)
// or one <dataValidations> element (dv true) of src for e: the root
// sqref (conditional formatting) or each dataValidation's sqref, and
// every formula text of a rule that stays (shiftAnchored), with the
// count kept right. A formula that gains a #REF! adds the block's first
// area after the edit to Stats.RefErrors, once per block.
//
// own is whether the element is on the edited sheet. On another sheet
// (own false) no cell moves: the sqrefs stay (e is not used), every
// block keeps its anchor, and only the formula texts are rewritten.
// rewrite is the formula rewrite, given the block's anchor (anchored
// for a shift).
func rewriteSqXML(src string, e formula.Edit, dv, own bool, rewrite func(text string, a anchor) (string, error)) (string, Stats, error) {
	local := "conditionalFormatting"
	if dv {
		local = "dataValidations"
	}
	var patches []xmlscan.Edit
	var stack []frame
	var stats Stats
	var root xmlscan.Token
	var removed []bool
	// anchors are the blocks' anchors: the root's (conditional
	// formatting, index 0) or each dataValidation's, by rule index.
	var anchors []anchor
	kept, rules := 0, 0
	rootSeen := false
	for pos := 0; pos < len(src); {
		t, err := xmlscan.Next(src, pos)
		if err != nil {
			return "", Stats{}, err
		}
		pos = t.End
		if !t.IsElement() && t.Kind != xmlscan.EndTag {
			continue
		}
		name := t.Local(src)
		if t.Kind == xmlscan.EndTag {
			if len(stack) == 0 || stack[len(stack)-1].tag.Local(src) != name {
				return "", Stats{}, fmt.Errorf("mismatched XML tag")
			}
			f := stack[len(stack)-1]
			stack = stack[:len(stack)-1]
			if f.remove && (len(stack) == 0 || !stack[len(stack)-1].remove) {
				patches = append(patches, xmlscan.Edit{Start: f.tag.Start, End: t.End, Text: ""})
			}
			continue
		}
		if len(stack) > 0 && stack[len(stack)-1].remove {
			if t.Kind != xmlscan.EmptyTag {
				stack = append(stack, frame{tag: t, remove: true})
			}
			continue
		}
		isRoot := len(stack) == 0
		if isRoot {
			if rootSeen {
				return "", Stats{}, fmt.Errorf("multiple XML roots")
			}
			rootSeen = true
			root = t
			if name != local {
				return "", Stats{}, fmt.Errorf("unexpected XML root")
			}
		}
		target := (!dv && isRoot) || (dv && len(stack) == 1 && name == "dataValidation")
		rule := -1
		if dv && len(stack) == 1 && name == "dataValidation" {
			rule = rules
			rules++
			removed = append(removed, false)
		}
		remove := false
		if target {
			a, ok := xmlscan.FindAttr(src, t, "sqref")
			if !ok {
				return "", Stats{}, fmt.Errorf("missing sqref")
			}
			val := xmlscan.DecodeAttr(a.Raw(src))
			shifted := val
			if own {
				shifted, err = ShiftSqref(val, e)
				if err != nil {
					return "", Stats{}, err
				}
			}
			switch {
			case !own:
				kept++
				anchors = append(anchors, anchor{first: firstField(val)})
			case shifted == "":
				anchors = append(anchors, anchor{})
				remove = true
				if rule >= 0 {
					removed[rule] = true
				}
			default:
				kept++
				anchors = append(anchors, reanchor(val, shifted, e))
				if shifted != val {
					patches = append(patches, xmlscan.Edit{Start: a.ValueStart, End: a.ValueEnd, Text: xmlscan.EscapeAttr(shifted, a.Quote(src))})
				}
			}
		}
		if t.Kind == xmlscan.EmptyTag {
			if remove {
				patches = append(patches, xmlscan.Edit{Start: t.Start, End: t.End, Text: ""})
			}
			continue
		}
		stack = append(stack, frame{tag: t, remove: remove})
	}
	if len(stack) != 0 || !rootSeen {
		return "", Stats{}, fmt.Errorf("incomplete XML")
	}
	if kept == 0 {
		return "", Stats{}, nil
	}
	reported := map[int]bool{}
	err := sheet.FormulaTexts(local, src, func(rule, start, end int, text string) error {
		if rule >= 0 && rule < len(removed) && removed[rule] {
			return nil
		}
		block := 0
		if dv {
			block = rule
		}
		a := anchor{}
		if block >= 0 && block < len(anchors) {
			a = anchors[block]
		}
		shifted, err := rewrite(text, a)
		if err != nil {
			return err
		}
		if shifted != text {
			patches = append(patches, xmlscan.Edit{Start: start, End: end, Text: sheet.EscapeFormula(src, start, shifted)})
			stats.Adjusted++
		}
		if strings.Count(shifted, "#REF!") > strings.Count(text, "#REF!") && a.first != "" && !reported[block] {
			reported[block] = true
			stats.RefErrors = append(stats.RefErrors, a.first)
		}
		return nil
	})
	if err != nil {
		return "", Stats{}, err
	}
	if dv {
		if a, ok := xmlscan.FindAttr(src, root, "count"); ok && a.Raw(src) != strconv.Itoa(kept) {
			tag, err := xmlscan.EditTag(src, root, xmlscan.AttrEdit{Name: "count", Value: strconv.Itoa(kept)})
			if err != nil {
				return "", Stats{}, err
			}
			patches = append(patches, xmlscan.Edit{Start: root.Start, End: root.End, Text: tag})
		}
	}
	out, err := xmlscan.Apply(src, patches)
	if err != nil {
		return "", Stats{}, err
	}
	return out, stats, nil
}
