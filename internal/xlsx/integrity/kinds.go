package integrity

// KindDoc is one finding kind and what it says about a workbook, as
// `xlsx help hazards` lists it.
type KindDoc struct {
	Kind Kind
	Doc  string
}

// Kinds returns every finding kind with what it means, in the order
// findings.go declares them. `xlsx help hazards` is generated from it;
// internal/xlsx/cli's TestHelpHazards fails when a kind of findings.go is
// missing here.
func Kinds() []KindDoc {
	return []KindDoc{
		{PackageUnreadable, "the package cannot be opened as a zip of parts"},
		{PackageNoWorkbook, "the package names no workbook part"},
		{PackageRels, "a relationships part cannot be read"},
		{PackageContentTypes, "the content types stream cannot be read"},
		{PackageNoType, "a part has no content type"},
		{PackageTypeMismatch, "a part's content type is not the one its relationship needs"},
		{PackagePartMissing, "a relationship targets a part the package does not have"},
		{PackagePartRead, "a part cannot be read"},
		{PackageCalcChain, "a calculation chain part without its relationship, or a relationship without the part"},
		{PackageStrict, "the workbook is Strict OOXML, which the check does not cover"},
		{XMLMalformed, "a part is not well-formed XML"},

		{WorkbookRoot, "the workbook part's root is not a workbook"},
		{WorkbookNoSheets, "the workbook has no sheet"},
		{WorkbookNoVisible, "every sheet is hidden"},
		{SheetNameDuplicate, "two sheets have the same name, ignoring case"},
		{SheetNameInvalid, "a sheet name is empty or holds a character Excel refuses"},
		{SheetNameHistory, "a sheet is named History, which Excel reserves"},
		{SheetNameApostrophe, "a sheet name starts or ends with an apostrophe"},
		{SheetIDDuplicate, "two sheets have the same sheetId"},
		{SheetRIDDuplicate, "two sheets name the same relationship"},
		{SheetRIDUnresolved, "a sheet names a relationship the workbook does not have"},
		{NameDuplicate, "two defined names have the same name and scope"},
		{NameRefShaped, "a defined name looks like a cell reference"},
		{NameInvalid, "a defined name is not a valid name"},
		{NameLocalSheet, "a defined name is scoped to a sheet the workbook does not have"},
		{NameEmptyContainer, "definedNames has no defined name"},
		{LimitSheetName, "a sheet name is longer than 31 characters"},
		{LimitDefinedNameSize, "a defined name is longer than 255 characters"},

		{WorksheetRoot, "a sheet part's root is not a worksheet"},
		{WorksheetChildOrder, "a worksheet's elements are out of schema order"},
		{WorksheetChildCount, "a worksheet element occurs more often than the schema allows"},
		{WorksheetEmpty, "a worksheet element that needs children has none"},
		{WorksheetRowOrder, "rows are out of order or repeated"},
		{WorksheetCellOrder, "cells of a row are out of order or repeated"},
		{WorksheetCellRow, "a cell's reference is in another row than its row element"},
		{WorksheetCellRef, "a cell reference is not valid"},
		{WorksheetCellType, "a cell's type is not one the schema allows"},
		{WorksheetStyle, "a cell names a style the styles part does not have"},
		{WorksheetDxf, "a conditional format rule's dxfId names no entry of the styles part's dxfs list"},
		{WorksheetSST, "a cell names a shared string the workbook does not have"},
		{WorksheetSharedOrph, "a shared formula group has no master cell"},
		{WorksheetSharedDup, "a shared formula group has two master cells"},
		{WorksheetArrayRef, "an array or shared formula's range is not valid or does not hold its cell"},
		{WorksheetMergeRef, "a merged range is not valid or is outside the grid"},
		{WorksheetMergeOver, "two merged ranges overlap"},
		{WorksheetCols, "a column entry's range is not valid, or overlaps or follows an earlier one"},
		{WorksheetDimension, "the sheet's dimension is not a valid range"},
		{WorksheetTableRel, "a table part reference has no r:id"},
		{LimitRow, "a row number is past 1048576"},
		{LimitColumn, "a column is past XFD"},
		{LimitCellText, "a cell's text is longer than 32767 characters"},
		{LimitFormula, "a formula is longer than Excel allows"},

		{TableHeaderMismatch, "a table's header cell does not read as its column's name"},
		{TableHeaderMissing, "a table column has no header cell"},
		{TableHeaderRows, "a table's headerRowCount is not 0 or 1"},
		{TableRef, "a table's range is not valid or is outside the grid"},
		{TableColumnCount, "a table's column count is not its range's width"},
		{TableColumnDup, "two columns of a table have the same name, ignoring case"},
		{TableNameDuplicate, "two tables have the same name or display name, ignoring case"},
		{TableIDDuplicate, "two tables have the same id"},
		{TableFilter, "a table's filter range is not within the table"},

		{StylesMissing, "the styles part lacks a list cells need (cellXfs)"},
		{StylesRange, "a style entry names an entry another list does not have"},
		{StylesCount, "a styles list's count is not its number of entries"},
		{StylesEmpty, "a styles list that needs an entry has none"},
		{SSTUniqueCount, "the shared strings' uniqueCount is not their number of items"},
		{LimitSSTItemLen, "a shared string is longer than 32767 characters"},
	}
}
