package ops

// RangeDeleteHyperlink is range.delete_hyperlink.
type RangeDeleteHyperlink struct {
	At RangeAddress `json:"at" doc:"The cell or area whose hyperlinks go: Budget!A1:D10."`
}

// opRangeDeleteHyperlink is range.delete_hyperlink's entry in the operation table.
var opRangeDeleteHyperlink = OpDef{
	Name: "range.delete_hyperlink", New: func() Spec { return &RangeDeleteHyperlink{} },
	Summary: "Removes the hyperlinks of a cell or area. The cells' values and formats are not changed; a range without hyperlinks is left as it is.",
	Rules:   deleteHyperlinkRules,
	Refuses: []string{"a range that cuts a hyperlink (one that covers cells inside and outside it)"},
}

// Run removes every hyperlink whose range lies inside at; one whose
// range crosses at is operation_failed (LinksInside), and a range with
// none inside is a no-op. An emptied hyperlinks element is removed. A
// relationship a removed link named that nothing else in the sheet
// names any more is removed. Changed: the range.
func (o *RangeDeleteHyperlink) Run(env *Env) error {
	a := o.At
	s, err := env.Sheet(a.Sheet, "at")
	if err != nil {
		return err
	}
	xml, list, err := sheetLinks(s)
	if err != nil {
		return err
	}
	inside, err := LinksInside(list.Links, s.Name(), a.R1, a.C1, a.R2, a.C2)
	if err != nil || len(inside) == 0 {
		return err
	}
	out, err := SpliceLinks(xml, list, inside, "", "")
	if err != nil {
		return err
	}
	if err := s.SetElement("hyperlinks", out); err != nil {
		return err
	}
	if err := dropUnusedLinkRels(s, list, inside, ""); err != nil {
		return err
	}
	env.ChangedRange(a.Sheet, a.R1, a.C1, a.R2, a.C2)
	return nil
}
