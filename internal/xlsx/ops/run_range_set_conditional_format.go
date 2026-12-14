package ops

import (
	"errors"
	"slices"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/xlsx/cellfmt"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/formula"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// RangeSetConditionalFormat is range.set_conditional_format. Its fields
// are those of an entry of read's conditional_formats.
type RangeSetConditionalFormat struct {
	At    SqrefAddress `json:"at" doc:"The cells the conditional format covers: Budget!B2:B20, or several areas with the sheet once, Budget!B2:B20 D2 (as read lists it in conditional_formats)."`
	Rules []CondRule   `json:"rules" doc:"The rules, in order, as read lists them: [{\"type\":\"cell_is\",\"operator\":\"greater_than\",\"formulas\":[\"=100\"],\"dxf\":{\"fill\":\"FFC7CE\",\"color\":\"9C0006\"}}]. A rule has type (cell_is, expression, contains_text, not_contains_text, begins_with, ends_with, contains_blanks, not_contains_blanks, top10, above_average, duplicate_values, unique_values), and as its type takes them operator (cell_is), formulas (= and a formula: cell_is's one or two values, expression's test, relative to the top-left cell of at), text (the text rules, matched without regard to case), rank, percent, bottom (top10), above_average (false: below), equal_average, std_dev (above_average); and priority (unique on the sheet, 1 first; left out: the replaced rule's at the same place, else after the sheet's last), dxf ({bold, italic, underline, color, fill, border, border_color} as range.format takes them; false turns a font property off), stop_if_true."`
}

// CondRule is one rule of a conditional format.
type CondRule struct {
	Type         string   `json:"type" doc:"cell_is, expression, contains_text, not_contains_text, begins_with, ends_with, contains_blanks, not_contains_blanks, top10, above_average, duplicate_values or unique_values (color_scale, data_bar, icon_set, time_period, contains_errors and not_contains_errors are read-only)."`
	Priority     *int     `json:"priority" doc:"The rule's precedence on the sheet, 1 first; unique on the sheet. Left out: the replaced rule's at the same place in the same areas, else after the sheet's last."`
	Operator     *string  `json:"operator" doc:"For cell_is: less_than, less_than_or_equal, equal, not_equal, greater_than_or_equal, greater_than, between or not_between."`
	Formulas     []string `json:"formulas" plan:"optional" doc:"= and a formula: cell_is's value (two for between and not_between), expression's test (=$A2>B2). References are relative to the top-left cell of at."`
	Text         *string  `json:"text" doc:"For contains_text, not_contains_text, begins_with and ends_with: the text, matched without regard to case."`
	Rank         *int     `json:"rank" doc:"For top10: how many items (1 to 1000), or with percent the percentage (1 to 100)."`
	Percent      *bool    `json:"percent" doc:"For top10: rank is a percentage."`
	Bottom       *bool    `json:"bottom" doc:"For top10: the lowest instead of the highest."`
	AboveAverage *bool    `json:"above_average" doc:"For above_average: false selects the values below the average. Left out: above."`
	EqualAverage *bool    `json:"equal_average" doc:"For above_average: the average itself is included."`
	StdDev       *int     `json:"std_dev" doc:"For above_average: 1 to 3 standard deviations above (or below) the average."`
	Dxf          *CondDxf `json:"dxf" doc:"The format the rule applies: {\"bold\", \"italic\", \"underline\", \"color\", \"fill\", \"border\", \"border_color\"} as range.format takes them; false turns a font property off."`
	StopIfTrue   *bool    `json:"stop_if_true" doc:"true: rules after this one are not applied to a cell it matches."`
}

// CondDxf is a rule's differential format: range.format's font, fill
// and border fields.
type CondDxf struct {
	Bold        *bool   `json:"bold" doc:"Bold on (true) or off (false)."`
	Italic      *bool   `json:"italic" doc:"Italic on or off."`
	Underline   *bool   `json:"underline" doc:"Single underline on or off."`
	Color       *string `json:"color" doc:"Font colour, RRGGBB."`
	Fill        *string `json:"fill" doc:"Solid fill colour, RRGGBB."`
	Border      *string `json:"border" doc:"Line style of all four edges (thin, medium, dashed, ...)."`
	BorderColor *string `json:"border_color" doc:"Edge colour, RRGGBB; with border."`
}

// opRangeSetConditionalFormat is range.set_conditional_format's entry
// in the operation table.
var opRangeSetConditionalFormat = OpDef{
	Name: "range.set_conditional_format", New: func() Spec { return &RangeSetConditionalFormat{} },
	Summary: "Sets the conditional format of one or more areas of a sheet, replacing the conditional formats inside them. Cell values and cell formats are not changed.",
	Rules:   setCondFormatRules,
	Refuses: []string{
		"a range that cuts a conditional format (one that covers cells inside and outside it)",
		"a range with cells of an extension-list (x14) conditional format, which is read-only",
		"replacing a rule that is read-only (a color scale, data bar or icon set, or one holding markup the tool does not model) or a pivot table's conditional format",
		"a priority another rule on the sheet has",
	},
}

// Run writes one <conditionalFormatting sqref=at> holding the plan's
// rules, replacing every block whose areas lie inside at's
// (CondFormatsInside; one crossing at is operation_failed), placed
// where the first replaced one was (or after the sheet's last). A rule
// that shows as the rule at the same place of the block at at's areas
// (sheet.SameRuleView, the same priority when given and the same dxf
// as cellfmt.OfDxf shows it) keeps its bytes; when every rule does and
// no other block is inside at, nothing is written. A new rule's dxf is
// a dxfs entry with its bytes (reused when one exists); its formulas
// are stored through formula.Store unless equal, as read shows them,
// to the replaced rule's; a text or blank rule's formula is the one
// Excel stores for it (sheet.RuleFormula). Priorities: AssignPriorities.
// Changed: each area.
func (o *RangeSetConditionalFormat) Run(env *Env) error {
	a := o.At
	s, err := env.Sheet(a.Sheet, "at")
	if err != nil {
		return err
	}
	xml, blocks, err := sheetCondFormats(s)
	if err != nil {
		return err
	}
	inside, err := CondFormatsInside(blocks, s.Name(), a.Areas, false)
	if err != nil {
		return err
	}
	old := -1
	for _, i := range inside {
		if slices.Equal(blocks[i].Areas, a.Areas) {
			old = i
			break
		}
	}
	dx := &dxfLookup{env: env}
	row, col := sheet.TopLeft(a.Areas)
	kept := make([]bool, len(o.Rules))
	same := old >= 0 && len(inside) == 1 && len(blocks[old].Rules) == len(o.Rules)
	for i := range o.Rules {
		if old >= 0 && i < len(blocks[old].Rules) && o.Rules[i].keeps(blocks[old].Rules[i], row, col, dx) {
			kept[i] = true
			continue
		}
		same = false
	}
	if same {
		return nil
	}
	if err := x14CheckOf(s, a.Areas, sheet.X14ConditionalFormatSqrefs, "conditional format"); err != nil {
		return err
	}
	if err := replacedWritable(blocks, inside, old, kept, s.Name()); err != nil {
		return err
	}
	given, own := make([]*int, len(o.Rules)), make([]bool, len(o.Rules))
	for i, r := range o.Rules {
		var was *sheet.CFRule
		if old >= 0 && i < len(blocks[old].Rules) && blocks[old].Rules[i].HasPriority {
			was = &blocks[old].Rules[i]
		}
		switch {
		case kept[i] || (r.Priority == nil && was != nil):
			p := was.Priority
			given[i] = &p
		case r.Priority != nil:
			given[i] = r.Priority
		}
		own[i] = given[i] != nil && was != nil && *given[i] == was.Priority
	}
	x14, err := x14Priorities(s)
	if err != nil {
		return err
	}
	priorities, err := AssignPriorities(given, own, RulePriorities(blocks, nil, x14), RulePriorities(blocks, inside, x14))
	if err != nil {
		return err
	}
	rules := make([]CondRuleSource, len(o.Rules))
	for i, r := range o.Rules {
		if kept[i] {
			rules[i].Kept = xml[blocks[old].Rules[i].Start:blocks[old].Rules[i].End]
			continue
		}
		var was []string
		oldDxf := -1
		if old >= 0 && i < len(blocks[old].Rules) {
			o := blocks[old].Rules[i]
			was = o.Formulas
			if o.HasDxf && r.Dxf != nil && dx.shown(o.DxfID).Key() == r.Dxf.format().Key() {
				oldDxf = o.DxfID
			}
		}
		stored, err := r.stored(i, priorities[i], was, oldDxf, row, col, env)
		if err != nil {
			return err
		}
		rules[i].Rule = stored
	}
	var elem string
	if old >= 0 {
		elem, err = CondBlockElement(s.Prefix(), sheet.SqrefText(a.Areas), rules, xml, blocks[old].Tag, blocks[old].End, true)
	} else {
		elem, err = CondBlockElement(s.Prefix(), sheet.SqrefText(a.Areas), rules, "", xmlscan.Token{}, 0, false)
	}
	if err != nil {
		return err
	}
	out, err := SpliceCondFormats(xml, blocks, inside, elem)
	if err != nil {
		return err
	}
	if err := s.SetElement("conditionalFormatting", out); err != nil {
		return err
	}
	changedAreas(env, a)
	return nil
}

// keeps reports whether r writes old, a rule of a block whose areas'
// top-left cell is (row, col), as it is: it shows the same
// (sheet.ShowRule, sheet.SameRuleView), with the same priority when r
// gives one and the same dxf as read shows it.
func (r *CondRule) keeps(old sheet.CFRule, row, col int, dx *dxfLookup) bool {
	v, _, ok := sheet.ShowRule(old, row, col)
	if !ok || !sheet.SameRuleView(r.view(), v) || (r.Priority != nil && *r.Priority != v.Priority) {
		return false
	}
	var shown cellfmt.Format
	if v.HasDxf {
		shown = dx.shown(v.DxfID)
	}
	return r.Dxf.format().Key() == shown.Key()
}

// view is r as sheet.RuleView shows a rule (its priority and dxf
// aside).
func (r *CondRule) view() sheet.RuleView {
	v := sheet.RuleView{Type: r.Type, Operator: deref(r.Operator), Formulas: r.Formulas, Text: deref(r.Text),
		Rank: r.Rank, StdDev: r.StdDev, Percent: derefBool(r.Percent), Bottom: derefBool(r.Bottom),
		EqualAverage: derefBool(r.EqualAverage), StopIfTrue: derefBool(r.StopIfTrue)}
	if r.AboveAverage != nil && !*r.AboveAverage {
		v.AboveAverage = new(bool)
	}
	return v
}

// format is d in range.format's fields as cellfmt shows them; the zero
// Format for nil.
func (d *CondDxf) format() cellfmt.Format {
	if d == nil {
		return cellfmt.Format{}
	}
	return cellfmt.Format{Bold: d.Bold, Italic: d.Italic, Underline: d.Underline, Color: upper(d.Color), Fill: upper(d.Fill), Border: d.Border, BorderColor: upper(d.BorderColor)}
}

// upper returns *p in upper case, nil for nil (RRGGBB colours compare
// as cellfmt shows them).
func upper(p *string) *string {
	if p == nil {
		return nil
	}
	u := strings.ToUpper(*p)
	return &u
}

// stored converts r, rule i of the plan, to its stored form at
// priority: the type and operator through sheet.StoredEnum, formulas
// through storeValidationFormula (was the replaced rule's stored
// texts), a text or blank rule's formula from sheet.RuleFormula at
// (row, col), the dxf through edit.Styles.WithDxf. oldDxf, when not
// -1, is the replaced rule's dxf, which shows as r's: the rule keeps
// it (as a kept rule keeps its bytes), so that changing a rule's
// other settings leaves the styles part alone.
func (r *CondRule) stored(i, priority int, was []string, oldDxf, row, col int, env *Env) (sheet.CFRule, error) {
	field := "rules[" + strconv.Itoa(i) + "]"
	out := sheet.CFRule{Priority: priority, HasPriority: true, AboveAverage: r.AboveAverage == nil || *r.AboveAverage,
		StopIfTrue: derefBool(r.StopIfTrue), Percent: derefBool(r.Percent), Bottom: derefBool(r.Bottom), EqualAverage: derefBool(r.EqualAverage)}
	out.Type, _ = sheet.StoredEnum(sheet.CFTypeEnum, r.Type)
	if r.Operator != nil {
		out.Operator, _ = sheet.StoredEnum(sheet.CFOperatorEnum, *r.Operator)
	}
	if r.Rank != nil {
		out.Rank, out.HasRank = *r.Rank, true
	}
	if r.StdDev != nil {
		out.StdDev, out.HasStdDev = *r.StdDev, true
	}
	for k, f := range r.Formulas {
		w := ""
		if k < len(was) {
			w = was[k]
		}
		s, err := storeValidationFormula(&f, w, field+".formulas["+strconv.Itoa(k)+"]")
		if err != nil {
			return sheet.CFRule{}, err
		}
		out.Formulas = append(out.Formulas, s)
	}
	if f, ok := sheet.RuleFormula(out.Type, deref(r.Text), row, col); ok {
		if err := formula.Validate(f); err != nil {
			return sheet.CFRule{}, Refuse(cli.CodeInvalidOperation, field+".text", "the text does not make a formula Excel can store: %v", err)
		}
		out.Text, out.Operator, out.Formulas = deref(r.Text), sheet.TextRuleOperator[out.Type], []string{f}
	}
	if oldDxf >= 0 {
		out.DxfID, out.HasDxf = oldDxf, true
		return out, nil
	}
	if r.Dxf != nil {
		st, err := env.WS.Styles()
		if errors.Is(err, edit.ErrNoStyles) {
			return sheet.CFRule{}, &Rejection{Code: cli.CodeUnreadableTarget, Field: field + ".dxf", Msg: "the workbook has no styles part", Detail: err.Error()}
		}
		if err != nil {
			return sheet.CFRule{}, FromEdit(err, field+".dxf")
		}
		f := r.Dxf.format()
		id, err := st.WithDxf(edit.CellFormat{Bold: f.Bold, Italic: f.Italic, Underline: f.Underline, Color: f.Color, Fill: f.Fill, Border: f.Border, BorderColor: f.BorderColor})
		if errors.Is(err, edit.ErrDxfsOther) {
			return sheet.CFRule{}, &Rejection{Code: cli.CodeUnreadableTarget, Field: field + ".dxf", Msg: err.Error()}
		}
		if err != nil {
			return sheet.CFRule{}, Refuse(cli.CodeInvalidOperation, field+".dxf", "%v", err)
		}
		out.DxfID, out.HasDxf = id, true
	}
	return out, nil
}

// replacedWritable refuses replacing a rule the tool cannot write back:
// every rule of the blocks inside at that the new block does not keep
// (kept, for the block old at at's areas) must show in full
// (sheet.ShowRule without a read-only reason).
func replacedWritable(blocks []sheet.CFBlock, inside []int, old int, kept []bool, sheetName string) error {
	for _, bi := range inside {
		b := blocks[bi]
		row, col := sheet.TopLeft(b.Areas)
		for j, r := range b.Rules {
			if bi == old && j < len(kept) && kept[j] {
				continue
			}
			if _, readOnly, ok := sheet.ShowRule(r, row, col); !ok || readOnly != "" {
				return &Rejection{Code: cli.CodeOperationFailed, Field: "at", Msg: "a rule inside the range is read-only (a color scale, data bar or icon set, or one holding what the tool does not model); the tool does not replace it, but range.delete_conditional_format removes it", Detail: sqrefText(sheetName, b.Areas)}
			}
		}
	}
	return nil
}

// dxfLookup shows dxfs entries for comparison, opening the styles part
// on first use; an entry it cannot find (or a workbook without a
// readable styles part) shows as nothing.
type dxfLookup struct {
	env *Env
	st  *edit.Styles
	err error
}

// shown returns dxfs entry id as cellfmt.OfDxf shows it.
func (d *dxfLookup) shown(id int) cellfmt.Format {
	if d.st == nil && d.err == nil {
		d.st, d.err = d.env.WS.Styles()
	}
	if d.err != nil {
		return cellfmt.Format{}
	}
	x, ok := d.st.Dxf(id)
	if !ok {
		return cellfmt.Format{}
	}
	f, _ := cellfmt.OfDxf(x)
	return f
}

// sheetCondFormats returns s's conditionalFormatting elements as they
// stand ("" for none) and their blocks. Bytes sheet.ReadConditionalFormats
// cannot read make the op's target unreadable.
func sheetCondFormats(s *edit.Sheet) (string, []sheet.CFBlock, error) {
	xml, ok, err := s.Element("conditionalFormatting")
	if err != nil {
		return "", nil, FromEdit(err, "at")
	}
	if !ok || xml == "" {
		return "", nil, nil
	}
	blocks, err := sheet.ReadConditionalFormats(xml)
	if err != nil {
		return "", nil, &Rejection{Code: cli.CodeUnreadableTarget, Field: "at", Msg: model.SheetID(s.Name()) + " conditional formats cannot be edited safely", Detail: err.Error()}
	}
	return xml, blocks, nil
}

// x14Priorities returns the priorities of s's extension-list (x14)
// rules (sheet.X14RulePriorities); an extension list that cannot be
// lexed makes the target unreadable.
func x14Priorities(s *edit.Sheet) ([]int, error) {
	ext, ok, err := s.Element("extLst")
	if err != nil {
		return nil, FromEdit(err, "at")
	}
	if !ok || ext == "" {
		return nil, nil
	}
	ps, err := sheet.X14RulePriorities(ext)
	if err != nil {
		return nil, &Rejection{Code: cli.CodeUnreadableTarget, Field: "at", Msg: model.SheetID(s.Name()) + " extension list cannot be read", Detail: err.Error()}
	}
	return ps, nil
}
