package apply

import "github.com/jhnoel/documentdriver/internal/xlsx/ops"

// onlyGrows is the place of the first of list's operations after which
// every other one inserts rows or columns: from there on no operation
// makes a worksheet smaller, so one that is too large stays so.
func onlyGrows(list []ops.Op) int {
	for i := len(list) - 1; i > 0; i-- {
		switch list[i].Spec.(type) {
		case *ops.RowInsert, *ops.ColumnInsert:
		default:
			return i
		}
	}
	return 0
}

// writesOnce reports whether spec is an operation that writes no cell
// twice, so that every formula it takes out of a shared group stays: a
// range may go on to write over the cells it did that for.
func writesOnce(spec ops.Spec) bool {
	switch spec.(type) {
	case *ops.CellSet, *ops.RowInsert, *ops.RowDelete, *ops.ColumnInsert, *ops.ColumnDelete:
		return true
	}
	return false
}
