package edit

import (
	"path"
	"strconv"

	"github.com/jhnoel/documentdriver/internal/ooxml/ctypes"
)

// DefaultStyles returns the minimal styles part in namespace ns: the
// one xlsx create's blank workbook carries (internal/xlsx/create
// Template, experiment E8's e8-blank.xlsx; provenance in
// internal/xlsx/experiments_test.go). One font (Calibri 11), the two
// fills every styles part needs (none, gray125), one empty border, one
// cell style xf, one cellXfs entry (0: General, font 0, fill 0, border
// 0) and the Normal cell style. Its cellXfs entry 0 is the format a
// workbook without a styles part gives every cell, so adding the part
// changes how no existing cell looks.
func DefaultStyles(ns string) string {
	return `<?xml version="1.0" encoding="UTF-8" standalone="yes"?>` + "\n" +
		`<styleSheet xmlns="` + ns + `">` +
		`<fonts count="1"><font><sz val="11"/><name val="Calibri"/><family val="2"/></font></fonts>` +
		`<fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills>` +
		`<borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders>` +
		`<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>` +
		`<cellXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/></cellXfs>` +
		`<cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles>` +
		`<dxfs count="0"/><tableStyles count="0" defaultTableStyle="TableStyleMedium2" defaultPivotStyle="PivotStyleLight16"/></styleSheet>`
}

// addStylesPart adds DefaultStyles in namespace ns beside the workbook
// part (styles.xml, or stylesN.xml with the first free N when a part of
// that name exists without being the workbook's styles), its content
// type override and a workbook relationship, all declared in the write
// set, and returns the part's name. Styles.apply calls it when a plan
// first needs a style the workbook without a styles part does not have.
func (w *Workspace) addStylesPart(ns string) (string, error) {
	dir := path.Dir(w.wb)
	base := "styles.xml"
	for n := 2; w.pkg.Has(path.Join(dir, base)); n++ {
		base = "styles" + strconv.Itoa(n) + ".xml"
	}
	name := path.Join(dir, base)
	if err := w.AddPart(name, []byte(DefaultStyles(ns)), ctypes.CTSpreadsheetmlStyles); err != nil {
		return "", err
	}
	rels, err := w.pkg.Rels(w.wb)
	if err != nil {
		return "", err
	}
	w.core.DeclarePart(rels.Name())
	if _, err := rels.Add(ctypes.RelStyles, base, false); err != nil {
		return "", err
	}
	return name, nil
}
