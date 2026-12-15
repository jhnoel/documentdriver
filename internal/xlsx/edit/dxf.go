package edit

import (
	"errors"
	"slices"
	"strings"

	"github.com/jhnoel/documentdriver/internal/ooxml/schema"
	"github.com/jhnoel/documentdriver/internal/ooxml/splice"
)

// Differential formats: the styles part's dxfs list, which conditional
// formats name by dxfId. Entries are only appended (an existing one is
// reused when its bytes are the new one's), so every dxfId keeps its
// meaning.

// errDxfField is DxfXML's error for a CellFormat field a dxf does not
// take.
var errDxfField = errors.New("edit: a differential format takes bold, italic, underline, color, fill, border and border_color only")

// DxfXML returns f as the <dxf> element Excel writes for a conditional
// format, unprefixed, children in CT_Dxf order (font, fill, border):
//   - font: <b/> or <b val="0"/>, <i/> or <i val="0"/>, <u/> or
//     <u val="none"/>, <color rgb="FFRRGGBB"/>, in CT_Font order
//     (apache-poi 56274.xlsx, written by Excel: <font><b/><i val="0"/></font>;
//     open-xml-sdk missingcalcchainpart.xlsx: <u val="none"/>);
//   - fill: <fill><patternFill><bgColor rgb="FFRRGGBB"/></patternFill></fill>,
//     the bgColor a dxf's solid fill takes (apache-poi
//     NewStyleConditionalFormattings.xlsx, Excel's "Light red fill with
//     dark red text": <font><color rgb="FF9C0006"/></font><fill><patternFill><bgColor rgb="FFFFC7CE"/></patternFill></fill>);
//   - border: left, right, top and bottom of style Border, each with
//     <color rgb="FFRRGGBB"/> (BorderColor) or <color auto="1"/>
//     (openpyxl conditional-formatting.xlsx, saved by Excel; apache-poi
//     StructuredRefs-lots-with-lookups.xlsx for the automatic colour).
//
// Colours are written upper case. A field a dxf does not take
// (NumberFormat, Align, Valign, Wrap), a colour that is not RRGGBB, a
// border style the schema does not list or "none", border_color
// without border, and an f that sets nothing are errors.
func DxfXML(f CellFormat) (string, error) {
	if f.NumberFormat != nil || f.Align != nil || f.Valign != nil || f.Wrap != nil {
		return "", errDxfField
	}
	for _, c := range []*string{f.Color, f.Fill, f.BorderColor} {
		if c != nil && (len(*c) != 6 || schema.CheckAttr("x:CT_Color", "rgb", "FF"+*c) != nil) {
			return "", errors.New("edit: a colour must be six hex digits, RRGGBB")
		}
	}
	if f.Border != nil && (*f.Border == "none" || !slices.Contains(schema.Enum("x:ST_BorderStyle"), *f.Border)) {
		return "", errors.New("edit: a differential format's border must be a line style other than none")
	}
	if f.BorderColor != nil && f.Border == nil {
		return "", errors.New("edit: border_color comes with border")
	}
	if f.Bold == nil && f.Italic == nil && f.Underline == nil && f.Color == nil && f.Fill == nil && f.Border == nil {
		return "", errors.New("edit: a differential format sets nothing")
	}
	var w splice.Writer
	w.Start("dxf")
	if f.Bold != nil || f.Italic != nil || f.Underline != nil || f.Color != nil {
		w.Start("font")
		flag := func(name string, v *bool, off string) {
			if v == nil {
				return
			}
			w.Start(name)
			if !*v {
				w.Attr("val", off)
			}
			w.End()
		}
		flag("b", f.Bold, "0")
		flag("i", f.Italic, "0")
		flag("u", f.Underline, "none")
		if f.Color != nil {
			w.Start("color")
			w.Attr("rgb", "FF"+strings.ToUpper(*f.Color))
			w.End()
		}
		w.End()
	}
	if f.Fill != nil {
		w.Start("fill")
		w.Start("patternFill")
		w.Start("bgColor")
		w.Attr("rgb", "FF"+strings.ToUpper(*f.Fill))
		w.End()
		w.End()
		w.End()
	}
	if f.Border != nil {
		w.Start("border")
		for _, side := range []string{"left", "right", "top", "bottom"} {
			w.Start(side)
			w.Attr("style", *f.Border)
			w.Start("color")
			if f.BorderColor != nil {
				w.Attr("rgb", "FF"+strings.ToUpper(*f.BorderColor))
			} else {
				w.Attr("auto", "1")
			}
			w.End()
			w.End()
		}
		w.End()
	}
	w.End()
	return w.String()
}

// PlanDxf returns the dxfId of dxf in t: an existing entry whose bytes
// are dxf's (the first), else len(t.Dxfs), the entry to append (add
// true).
func PlanDxf(t StyleTable, dxf string) (id int, add bool) {
	if i := slices.Index(t.Dxfs, dxf); i >= 0 {
		return i, false
	}
	return len(t.Dxfs), true
}

// Dxf returns the bytes of dxfs entry i, false when there is none.
func (st *Styles) Dxf(i int) (string, bool) {
	if i < 0 || i >= len(st.table.Dxfs) {
		return "", false
	}
	return st.table.Dxfs[i], true
}

// ErrDxfsOther is WithDxf's error on a styles part whose dxfs list
// holds an mc:AlternateContent whose branches differ in entries
// (cellfmt.Lists.DxfsAmbiguous), for a format it would append: the id
// the new entry would take is not derived.
var ErrDxfsOther = errors.New("the styles part's dxfs list holds an mc:AlternateContent whose branches differ in entries; the tool does not add a conditional format's format to it")

// WithDxf returns the dxfId of the differential format f (DxfXML):
// an existing entry with the same bytes, else one appended to dxfs
// (created where CT_Stylesheet puts it, count kept right). A bad f is
// an error that changes nothing; so are ErrDxfsOther (an entry would be
// appended past an mc:AlternateContent whose branches differ) and
// *DxfTaken (a reference the workbook already holds names the index the
// entry would take, ruling C13: dxfNamedAt).
func (st *Styles) WithDxf(f CellFormat) (int, error) {
	x, err := DxfXML(f)
	if err != nil {
		return 0, err
	}
	id, add := PlanDxf(st.table, x)
	if !add {
		return id, nil
	}
	if st.table.DxfsAmbiguous {
		return 0, ErrDxfsOther
	}
	if err := st.dxfNamedAt(id); err != nil {
		return 0, err
	}
	if err := st.open(); err != nil {
		return 0, err
	}
	st.recordDxfs()
	if err := st.appendMember("dxfs", "x:CT_Dxfs", "dxf", x); err != nil {
		return 0, err
	}
	st.table.Dxfs = append(st.table.Dxfs, x)
	return id, nil
}
