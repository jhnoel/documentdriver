package shift

import (
	"fmt"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// OtherExtLst rewrites the formulas of another worksheet's extension
// list (xml its extLst element as edit.Sheet.Element returns it; sh.Own
// its name) for e (ruling C9): every xm:f of its x14 conditional
// formats, validations and sparklines (sheet.ExtLstFormulas) is
// shifted with sh, as OtherElements shifts the sheet's own conditional
// formatting and validation formulas. No cell of that sheet moves, so
// the xm:sqref ranges stay. Stats.Adjusted counts the texts changed;
// Stats.RefErrors are the first area (no sheet, as RewriteFormulas
// gives them) of the sqref of each block (an x14 conditional format,
// validation or sparkline) whose formula gained #REF!, once per block;
// a block with no sqref, which the x14 schema does not allow, gives
// none. A formula that does not lex and may name
// e.Sheet is an *Unlexed. It returns xml itself when nothing changes.
func OtherExtLst(xml string, sh formula.Sheets, e formula.Edit) (string, Stats, error) {
	if !mayName(xml, e.Sheet) {
		return xml, Stats{}, nil
	}
	var stats Stats
	var gained []bool // per edit, in order: whether its text gained #REF!
	edits, err := sheet.ExtLstFormulas(xml, func(text string) (string, error) {
		if formula.Validate(text) != nil {
			if mayName(text, e.Sheet) {
				u := blockFormula("extLst", sh.Own)
				u.Text = text
				return "", &u
			}
			return text, nil
		}
		out, err := formula.Shift(text, sh, e)
		if err != nil {
			return "", err
		}
		if out != text {
			stats.Adjusted++
			gained = append(gained, strings.Count(out, "#REF!") > strings.Count(text, "#REF!"))
		}
		return out, nil
	})
	if err != nil {
		return "", Stats{}, err
	}
	if len(edits) == 0 {
		return xml, stats, nil
	}
	var refStarts []int
	for i, g := range gained {
		if g {
			refStarts = append(refStarts, edits[i].Start)
		}
	}
	if len(refStarts) > 0 {
		areas, err := extBlockAreas(xml, refStarts)
		if err != nil {
			return "", Stats{}, err
		}
		for _, area := range areas {
			if area != "" {
				stats.RefErrors = append(stats.RefErrors, area)
			}
		}
	}
	out, err := xmlscan.Apply(xml, edits)
	if err != nil {
		return "", Stats{}, err
	}
	return out, stats, nil
}

// extFrame is one open element of an extension list in extBlockAreas.
type extFrame struct {
	local   string
	pending bool   // a flagged formula is inside it, not yet reported
	sqref   string // the text of its sqref child, if any
}

// extBlockAreas returns the first area of the block of each formula
// text of xml (an extLst element) that starts at one of starts (in
// increasing order, as sheet.ExtLstFormulas edits give them), once per
// block, in document order: a block is the nearest element around the
// formula with an sqref child (an x14 conditionalFormatting,
// dataValidation or sparkline); "" for a formula with no such element.
func extBlockAreas(xml string, starts []int) ([]string, error) {
	var areas []string
	var stack []extFrame
	next := 0
	for pos := 0; pos < len(xml); {
		t, err := xmlscan.Next(xml, pos)
		if err != nil {
			return nil, err
		}
		pos = t.End
		switch t.Kind {
		case xmlscan.StartTag:
			stack = append(stack, extFrame{local: t.Local(xml)})
		case xmlscan.EndTag:
			if len(stack) == 0 {
				return nil, fmt.Errorf("extLst: mismatched tag")
			}
			f := stack[len(stack)-1]
			stack = stack[:len(stack)-1]
			if !f.pending {
				continue
			}
			switch {
			case f.sqref != "":
				areas = append(areas, firstField(f.sqref))
			case len(stack) > 0:
				stack[len(stack)-1].pending = true
			default:
				areas = append(areas, "")
			}
		case xmlscan.Text, xmlscan.CData:
			if len(stack) == 0 {
				continue
			}
			top := &stack[len(stack)-1]
			if next < len(starts) && t.Start == starts[next] {
				top.pending = true
				next++
			}
			if top.local == "sqref" && len(stack) > 1 {
				text := xml[t.Start:t.End]
				if t.Kind == xmlscan.CData {
					text = text[9 : len(text)-3]
				} else {
					text = xmlscan.DecodeText(text)
				}
				stack[len(stack)-2].sqref += text
			}
		}
	}
	return areas, nil
}
