package ops

import (
	"errors"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/sheet"
)

// RangeSetHyperlink is range.set_hyperlink.
type RangeSetHyperlink struct {
	At       RangeAddress `json:"at" doc:"The cell or area the link covers: Budget!A1, Budget!B2:C3 (as read lists it in hyperlinks)."`
	URL      *string      `json:"url" doc:"An http, https, mailto or tel URL: https://example.com/docs. The url the link at at already stores is kept as read shows it, whatever its scheme."`
	Location *string      `json:"location" doc:"Without url, a place in the workbook: a sheet-qualified cell or range (Budget!A1) or a defined name. With url, a place in the target (a fragment)."`
	Display  *string      `json:"display" doc:"The link's display text attribute; the cell's value is not changed."`
	Tooltip  *string      `json:"tooltip" doc:"The text shown when the pointer rests on the link."`
}

// opRangeSetHyperlink is range.set_hyperlink's entry in the operation table.
var opRangeSetHyperlink = OpDef{
	Name: "range.set_hyperlink", New: func() Spec { return &RangeSetHyperlink{} },
	Summary: "Links a cell or area to a URL or to a place in the workbook, replacing the hyperlinks inside it. The cells' values are not changed.",
	Rules:   setHyperlinkRules,
	Refuses: []string{
		"a range that cuts a hyperlink (one that covers cells inside and outside it)",
		"a url on a Strict workbook",
		"a location naming a sheet or defined name the workbook does not have",
	},
}

// Run writes one <hyperlink ref=at> to the sheet's hyperlinks element
// (created where the schema puts it), replacing every hyperlink whose
// range lies inside at; one whose range crosses at is operation_failed
// (LinksInside). With url it names an external hyperlink relationship:
// the replaced link's own when that already targets url, else a new
// one. A url other than the one the link at at's range already
// targets is new and must pass SafeLinkURL (invalid_operation at url,
// rulings F3 and R5); the stored one is kept whatever it is (R4). A
// relationship a replaced link named that nothing else in the
// sheet names any more is removed. Writing the hyperlink read shows
// (one link with at's range and the same fields) is a no-op. Without
// url, a new location must name a sheet the workbook has or a defined
// name; the location the link at at's range already stores is kept as
// it is, whatever it names (contract section 10: a dangling link the
// input had never blocks a change to its display or tooltip).
// Changed: the range.
func (o *RangeSetHyperlink) Run(env *Env) error {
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
	if err != nil {
		return err
	}
	want := LinkSpec{Ref: model.CellKey(a.R1, a.C1), Location: deref(o.Location), Display: deref(o.Display), Tooltip: deref(o.Tooltip)}
	if !a.Single {
		want.Ref += ":" + model.CellKey(a.R2, a.C2)
	}
	url := deref(o.URL)
	exact := -1
	for _, i := range inside {
		r1, c1, r2, c2 := list.Links[i].Area.Bounds()
		if r1 == a.R1 && c1 == a.C1 && r2 == a.R2 && c2 == a.C2 {
			exact = i
			break
		}
	}
	reuse := false
	if exact >= 0 {
		h := list.Links[exact]
		target, ok, err := linkTarget(s, h.RID)
		if err != nil {
			return err
		}
		reuse = h.RID != "" && ok && target == url
		same := h.Location == want.Location && h.Display == want.Display && h.Tooltip == want.Tooltip &&
			(url == "" && h.RID == "" || reuse)
		if same && len(inside) == 1 {
			return nil
		}
	}
	if url != "" && !reuse && !SafeLinkURL(url) {
		return Refuse(cli.CodeInvalidOperation, "url", "url %q: a new link target must be an absolute http, https, mailto or tel URL without spaces or control characters (a target with no scheme, such as a relative or drive path, is refused); the url the link at at already stores is kept", url)
	}
	kept := exact >= 0 && list.Links[exact].Location == want.Location
	if url == "" && !kept {
		if err := checkLocation(env, want.Location); err != nil {
			return err
		}
	} else if url != "" && s.Strict() {
		return Refuse(cli.CodeOperationFailed, "url", "the tool does not write URL hyperlinks in a Strict workbook")
	}
	switch {
	case reuse:
		want.RID = list.Links[exact].RID
	case url != "":
		if want.RID, err = s.AddHyperlinkRel(url); err != nil {
			return linkRelsErr(err)
		}
	}
	head := ""
	if xml != "" {
		if t, err := xmlscan.Next(xml, 0); err == nil {
			head = xml[t.Start:t.End]
		}
	}
	relPrefix, relNS := RelPrefix("<w"+s.RootDeclarations()+">", head)
	elem, err := LinkElement(s.Prefix(), relPrefix, relNS, want, false)
	if err != nil {
		return err
	}
	wrapped, err := LinkElement(s.Prefix(), relPrefix, relNS, want, true)
	if err != nil {
		return err
	}
	out, err := SpliceLinks(xml, list, inside, elem, wrapped)
	if err != nil {
		return err
	}
	if err := s.SetElement("hyperlinks", out); err != nil {
		return err
	}
	if err := dropUnusedLinkRels(s, list, inside, want.RID); err != nil {
		return err
	}
	env.ChangedRange(a.Sheet, a.R1, a.C1, a.R2, a.C2)
	return nil
}

// sheetLinks returns s's hyperlinks element as it stands ("" for none)
// and its links. One that sheet.ReadHyperlinks cannot read (two
// elements, a child other than hyperlink) makes the op's target
// unreadable.
func sheetLinks(s *edit.Sheet) (string, sheet.HyperlinkList, error) {
	xml, ok, err := s.Element("hyperlinks")
	if err != nil {
		return "", sheet.HyperlinkList{}, FromEdit(err, "at")
	}
	if !ok || xml == "" {
		return "", sheet.HyperlinkList{}, nil
	}
	list, err := sheet.ReadHyperlinks(xml, s.RootDeclarations())
	if err != nil {
		return "", sheet.HyperlinkList{}, &Rejection{Code: cli.CodeUnreadableTarget, Field: "at", Msg: model.SheetID(s.Name()) + " hyperlinks cannot be edited safely", Detail: err.Error()}
	}
	return xml, list, nil
}

// linkTarget returns the target of relationship rid when it is an
// external hyperlink relationship (ok false otherwise, and for rid "").
func linkTarget(s *edit.Sheet, rid string) (string, bool, error) {
	if rid == "" {
		return "", false, nil
	}
	r, ok, err := s.Rel(rid)
	if err != nil {
		return "", false, linkRelsErr(err)
	}
	if !ok || !r.External() || !ctypes.Is(r.Type, ctypes.RelHyperlink) {
		return "", false, nil
	}
	return r.Target, true, nil
}

// linkRelsErr is the sheet's relationships failing to parse, or a new
// relationships part that the content types cannot register: the op's
// target cannot be edited safely.
func linkRelsErr(err error) error {
	if _, ok := errors.AsType[*opc.ContentTypesError](err); ok {
		return FromEdit(err, "at")
	}
	return &Rejection{Code: cli.CodeUnreadableTarget, Field: "at", Msg: "the sheet's relationships cannot be read", Detail: err.Error()}
}

// dropUnusedLinkRels removes the relationship of each link at the
// indexes removed from list that no link left and no other element of
// the sheet names (keep is the id the new link uses, "" for none). A
// relationship of another type, or one the sheet does not have, is
// left. Cost: one pass over the links and one over the sheet's other
// elements, whatever the number removed.
func dropUnusedLinkRels(s *edit.Sheet, list sheet.HyperlinkList, removed []int, keep string) error {
	if len(removed) == 0 {
		return nil
	}
	gone := map[int]bool{}
	for _, i := range removed {
		gone[i] = true
	}
	left := map[string]bool{keep: true, "": true}
	for j, h := range list.Links {
		if !gone[j] {
			left[h.RID] = true
		}
	}
	var outside map[string]bool
	for _, i := range removed {
		rid := list.Links[i].RID
		if left[rid] {
			continue
		}
		left[rid] = true // once per id
		if outside == nil {
			var err error
			if outside, err = s.AttrValuesOutside("hyperlinks"); err != nil {
				return nil // what names a relationship is unknown: keep them all
			}
		}
		if outside[rid] {
			continue
		}
		_, ok, err := linkTarget(s, rid)
		if err != nil {
			return err
		}
		if !ok {
			continue
		}
		if err := s.RemoveRel(rid); err != nil {
			return linkRelsErr(err)
		}
	}
	return nil
}

// plainRange returns loc without the "$" of its range, the text after
// the last "!"; the sheet name keeps its own.
func plainRange(loc string) string {
	i := strings.LastIndexByte(loc, '!') + 1
	return loc[:i] + strings.ReplaceAll(loc[i:], "$", "")
}

// checkLocation checks a location written without a url: a reference
// to a range of a sheet the workbook has (model.ParseRef of it
// without the "$" of its range, which Excel stores), or the name of a
// defined name it has (ignoring case). A reference whose sheet is
// missing, or a name the workbook does not define, is not_found; a
// text with "!" that is not a reference is invalid_operation; both at
// location.
func checkLocation(env *Env, loc string) error {
	ref, err := model.ParseRef(plainRange(loc))
	if err == nil && ref.Kind == model.RefRange {
		if _, ok := env.WS.SheetRef(ref.Sheet); !ok {
			return Refuse(cli.CodeNotFound, "location", "the workbook has no sheet %q", ref.Sheet)
		}
		return nil
	}
	if strings.Contains(loc, "!") {
		return Refuse(cli.CodeInvalidOperation, "location", "location must be a sheet-qualified cell or range, such as Budget!A1, or a defined name")
	}
	names, err := env.WS.DefinedNames()
	if err != nil {
		return FromEdit(err, "location")
	}
	for _, n := range names {
		if strings.EqualFold(n.Name, loc) {
			return nil
		}
	}
	return Refuse(cli.CodeNotFound, "location", "the workbook has no sheet range or defined name %q", loc)
}
