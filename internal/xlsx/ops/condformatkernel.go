package ops

import (
	"errors"
	"math"
	"slices"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/splice"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// The conditional formatting kernel: pure over the bytes of a sheet's
// conditionalFormatting elements (as edit.Sheet.Element gives them) and
// their sheet.ReadConditionalFormats blocks.

// CondRuleElement returns r, a rule in its stored form (sheet.CFRule:
// Type and Operator schema values, Formulas stored texts), as a
// <cfRule> element in the sheet's element prefix p: its attributes in
// CT_CfRule's order (type, dxfId, priority, stopIfTrue, aboveAverage,
// percent, bottom, operator, text, rank, stdDev, equalAverage; booleans
// written only when not their schema default, as "1", or "0" for
// aboveAverage, as Excel writes them), then a formula child per
// formula. Excel's forms: `<cfRule type="cellIs" dxfId="2" priority="3"
// operator="greaterThan"><formula>2</formula></cfRule>` and
// `<cfRule type="top10" dxfId="1" priority="1" bottom="1" rank="4"/>`
// (open-xml-sdk basicspreadsheet.xlsx and FilterByCF.xlsx, written by
// Excel).
func CondRuleElement(p string, r sheet.CFRule) (string, error) {
	var w splice.Writer
	writeCondRule(&w, p, r)
	return w.String()
}

// writeCondRule writes r to w as CondRuleElement describes.
func writeCondRule(w *splice.Writer, p string, r sheet.CFRule) {
	w.Start(p + "cfRule")
	w.Attr("type", r.Type)
	if r.HasDxf {
		w.Attr("dxfId", strconv.Itoa(r.DxfID))
	}
	w.Attr("priority", strconv.Itoa(r.Priority))
	for _, a := range []struct {
		name, val string
		on        bool
	}{{"stopIfTrue", "1", r.StopIfTrue}, {"aboveAverage", "0", !r.AboveAverage}, {"percent", "1", r.Percent}, {"bottom", "1", r.Bottom}} {
		if a.on {
			w.Attr(a.name, a.val)
		}
	}
	if r.Operator != "" {
		w.Attr("operator", r.Operator)
	}
	if r.Text != "" {
		w.Attr("text", r.Text)
	}
	if r.HasRank {
		w.Attr("rank", strconv.Itoa(r.Rank))
	}
	if r.HasStdDev {
		w.Attr("stdDev", strconv.Itoa(r.StdDev))
	}
	if r.EqualAverage {
		w.Attr("equalAverage", "1")
	}
	for _, f := range r.Formulas {
		w.Start(p + "formula")
		w.Text(f)
		w.End()
	}
	w.End()
}

// CondRuleSource is one rule of the block CondBlockElement writes:
// Kept, the stored bytes of a rule kept as it is, or else Rule, written
// as CondRuleElement writes it.
type CondRuleSource struct {
	Kept string
	Rule sheet.CFRule
}

// CondBlockElement returns a <conditionalFormatting> element holding
// rules in order. When old is the start tag in xml of the block it
// replaces at the same areas (ending at oldEnd), the element keeps
// that block's start and end tags, so its attributes and namespace
// declarations stay as stored; when old is that block as an empty tag
// (no rules, so none kept), a new element in its name copies its
// attributes; else a new one in prefix p has sqref. A kept rule needs
// an old start tag.
func CondBlockElement(p, sqref string, rules []CondRuleSource, xml string, old xmlscan.Token, oldEnd int, hasOld bool) (string, error) {
	if hasOld && old.Kind == xmlscan.StartTag {
		contentEnd, end, err := xmlscan.ElementEnd(xml[:oldEnd], old)
		if err != nil {
			return "", err
		}
		var b strings.Builder
		b.WriteString(xml[old.Start:old.End])
		for _, r := range rules {
			if r.Kept != "" {
				b.WriteString(r.Kept)
				continue
			}
			x, err := CondRuleElement(p, r.Rule)
			if err != nil {
				return "", err
			}
			b.WriteString(x)
		}
		b.WriteString(xml[contentEnd:end])
		return b.String(), nil
	}
	var w splice.Writer
	if hasOld && old.Kind == xmlscan.EmptyTag {
		w.Start(old.Name(xml))
		for a := range xmlscan.Attrs(xml, old) {
			w.Attr(a.Name(xml), a.Value(xml))
		}
	} else {
		w.Start(p + "conditionalFormatting")
		w.Attr("sqref", sqref)
	}
	for _, r := range rules {
		if r.Kept != "" {
			return "", errors.New("conditional formatting: a kept rule without its block")
		}
		writeCondRule(&w, p, r.Rule)
	}
	w.End()
	return w.String()
}

// SpliceCondFormats returns xml (the sheet's conditionalFormatting
// elements, blocks their sheet.ReadConditionalFormats) with the blocks
// at the indexes remove taken out and add ("" for none) put in where
// the first removed one was, or after the last block when none is
// removed. Every other block keeps its bytes; the result is "" when no
// block is left.
func SpliceCondFormats(xml string, blocks []sheet.CFBlock, remove []int, add string) (string, error) {
	if len(remove) == 0 {
		return xml + add, nil
	}
	edits := make([]xmlscan.Edit, 0, len(remove))
	for k, i := range remove {
		text := ""
		if k == 0 {
			text = add
		}
		edits = append(edits, xmlscan.Edit{Start: blocks[i].Start, End: blocks[i].End, Text: text})
	}
	out, err := xmlscan.Apply(xml, edits)
	if err != nil {
		return "", err
	}
	if strings.TrimSpace(out) == "" {
		return "", nil
	}
	return out, nil
}

// CondFormatsInside returns the indexes of the blocks that lie inside
// at (each of a block's areas inside one of at's areas), in order. One
// with a cell in at that does not lie inside it is a Rejection
// (operation_failed at at, detail its range): the tool does not cut a
// conditional format's range. A pivot table's block inside at is a
// Rejection too (the pivot table names its rules), and with opaqueOK
// false so is one holding markup the tool does not model. A block whose
// sqref does not parse is left alone (a defect the input had).
func CondFormatsInside(blocks []sheet.CFBlock, sheetName string, at []sheet.Box, opaqueOK bool) ([]int, error) {
	var in []int
	for i, b := range blocks {
		if !b.AreasOK || !boxesMeet(b.Areas, at) {
			continue
		}
		if !boxesInside(b.Areas, at) {
			return nil, &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: "the range cuts a conditional format: give a range that holds all of its cells, or none of them", Detail: sqrefText(sheetName, b.Areas)}
		}
		if err := CondBlockReplaceable(b, sheetName, opaqueOK); err != nil {
			return nil, err
		}
		in = append(in, i)
	}
	return in, nil
}

// CondBlockReplaceable returns nil when a set or delete may take out
// block b: a pivot table's block is a Rejection (operation_failed at
// at, detail its range; the pivot table names its rules), and with
// opaqueOK false so is one holding markup the tool does not model.
func CondBlockReplaceable(b sheet.CFBlock, sheetName string, opaqueOK bool) error {
	switch {
	case b.Pivot:
		return &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: "a pivot table's conditional format is inside the range; the tool does not write it", Detail: sqrefText(sheetName, b.Areas)}
	case b.Opaque && !opaqueOK:
		return &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: "a conditional format inside the range holds markup the tool does not model; it can be deleted but not replaced", Detail: sqrefText(sheetName, b.Areas)}
	}
	return nil
}

// NamedCondBlocks returns, in order, the indexes of the blocks whose
// areas are areas (in the same order, as read shows them) and one of
// whose rules has one of the priorities given: the blocks an entry of
// read's conditional_formats, sent back, names. Read shows each rule's
// priority, so an entry sent back names the block it was read from
// (and every block at the same areas that shares one of its
// priorities).
func NamedCondBlocks(blocks []sheet.CFBlock, areas []sheet.Box, given []int) []int {
	var out []int
	for i, b := range blocks {
		if !b.AreasOK || !slices.Equal(b.Areas, areas) {
			continue
		}
		if slices.ContainsFunc(b.Rules, func(r sheet.CFRule) bool { return r.HasPriority && slices.Contains(given, r.Priority) }) {
			out = append(out, i)
		}
	}
	return out
}

// RulePriorities returns the priorities of the rules of blocks, those
// of the blocks at the indexes skip left out, and extra after them.
func RulePriorities(blocks []sheet.CFBlock, skip []int, extra []int) []int {
	var out []int
	for i, b := range blocks {
		if slices.Contains(skip, i) {
			continue
		}
		for _, r := range b.Rules {
			if r.HasPriority {
				out = append(out, r.Priority)
			}
		}
	}
	return append(out, extra...)
}

// AssignPriorities returns the priority of each rule of a new block:
// given[i] when set (a priority the plan names, or the one a rule keeps
// from the rule it replaces), else the next after the largest of all
// (every priority the sheet has, and every given one). used are the
// priorities rules left on the sheet hold. A priority given twice, or
// one used holds, is a Rejection at rules[i].priority; so is a next
// priority past the largest int (2,147,483,647). own[i] (own may be
// nil) marks given[i] as the priority the replaced rule at the same
// index already held: it is not checked against used, nor against the
// other rules given it that are own too, since a duplicate the input
// already had (LibreOffice writes blocks sharing priorities, ClosedXML
// rules of one block sharing one) is not one the write introduces.
func AssignPriorities(given []*int, own []bool, all, used []int) ([]int, error) {
	next := 0
	for _, p := range all {
		next = max(next, p)
	}
	for _, g := range given {
		if g != nil {
			next = max(next, *g)
		}
	}
	out := make([]int, len(given))
	// seen maps each priority given so far to whether every rule that
	// took it keeps its replaced rule's (own).
	seen := map[int]bool{}
	for i, g := range given {
		field := "rules[" + strconv.Itoa(i) + "].priority"
		if g != nil {
			out[i] = *g
		} else {
			if next >= math.MaxInt32 {
				return nil, Refuse(cli.CodeOperationFailed, field, "the sheet's largest priority leaves no room for a new rule; give priority")
			}
			next++
			out[i] = next
		}
		mine := i < len(own) && own[i]
		allOwn, dup := seen[out[i]]
		if (dup && !(allOwn && mine)) || (!mine && slices.Contains(used, out[i])) {
			return nil, Refuse(cli.CodeOperationFailed, field, "priority %d is another rule's on the sheet; priorities are unique", out[i])
		}
		seen[out[i]] = mine && (!dup || allOwn)
	}
	return out, nil
}
