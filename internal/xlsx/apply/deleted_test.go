package apply

import (
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestDeletedMadeByPlan: for every unit kind a plan can both make and
// delete, the result follows docs/contract.md §4: deleted lists only
// what the input had, each once (something an earlier op made and a
// later one deleted is not listed), and changed does not list what is
// gone. Each pair runs alone (noOp: it writes nothing, as the parts row
// says of an object made and deleted again) and with an edit elsewhere
// (Data!F9), so that the result's changed is built.
func TestDeletedMadeByPlan(t *testing.T) {
	cases := []struct {
		name    string
		specs   []ops.Spec
		deleted []string
		gone    []string // ids changed must not list
		noOp    bool
	}{
		{"table", []ops.Spec{&ops.TableAdd{At: ops.AtRange("Data!A1:D4"), Name: "Tmp"}, &ops.TableDelete{At: ops.AtTable("table:Tmp")}},
			nil, []string{"table:Tmp"}, true},
		{"input table deleted, made again, deleted", []ops.Spec{&ops.NameDelete{At: ops.AtName("name:UsesT3")}, &ops.TableDelete{At: ops.AtTable("table:T3")},
			&ops.TableAdd{At: ops.AtRange("Third!A1:A2"), Name: "t3"}, &ops.TableDelete{At: ops.AtTable("table:T3")}},
			[]string{"name:UsesT3", "table:T3"}, []string{"table:T3", "table:t3"}, false},
		{"sheet", []ops.Spec{&ops.SheetAdd{Name: "New"}, &ops.SheetDelete{At: ops.AtSheet("sheet:New")}},
			nil, []string{"sheet:New"}, true},
		{"sheet renamed", []ops.Spec{&ops.SheetAdd{Name: "New"}, &ops.SheetRename{At: ops.AtSheet("sheet:New"), Name: "Newer"}, &ops.SheetDelete{At: ops.AtSheet("sheet:Newer")}},
			nil, []string{"sheet:New", "sheet:Newer"}, true},
		{"sheet duplicate", []ops.Spec{&ops.SheetDuplicate{At: ops.AtSheet("sheet:Data"), Name: "Copy"}, &ops.SheetDelete{At: ops.AtSheet("sheet:Copy")}},
			nil, []string{"sheet:Copy"}, true},
		{"name", []ops.Spec{&ops.NameAdd{Name: "Tmp", RefersTo: "=Data!$A$1"}, &ops.NameDelete{At: ops.AtName("name:Tmp")}},
			nil, []string{"name:Tmp"}, true},
		{"sheet name, sheet renamed", []ops.Spec{&ops.NameAdd{Name: "Loc", RefersTo: "=Data!$A$1", Scope: &ops.NameScope{Raw: "sheet:Data", Sheet: "Data"}},
			&ops.SheetRename{At: ops.AtSheet("sheet:Data"), Name: "Dx"}, &ops.NameDelete{At: ops.AtName("name:Dx!Loc")},
			&ops.SheetRename{At: ops.AtSheet("sheet:Dx"), Name: "Data"}},
			nil, []string{"name:Data!Loc", "name:Dx!Loc"}, true},
		{"comment", []ops.Spec{&ops.CommentAdd{At: ops.AtCell("Data!H1"), Text: "c", Author: "me"}, &ops.CommentDelete{At: ops.AtCell("Data!H1")}},
			nil, nil, true},
		{"validation", []ops.Spec{&ops.RangeSetValidation{At: ops.AtSqref("Data!H1:H3"), Type: "whole", Operator: ops.Ptr("between"), Formula1: ops.Ptr("=1"), Formula2: ops.Ptr("=9")},
			&ops.RangeDeleteValidation{At: ops.AtSqref("Data!H1:H3")}},
			nil, nil, true},
		{"conditional format", []ops.Spec{&ops.RangeSetConditionalFormat{At: ops.AtSqref("Data!H1:H3"), Rules: []ops.CondRule{{Type: "cell_is", Operator: ops.Ptr("greater_than"), Formulas: []string{"=1"}, Dxf: &ops.CondDxf{Bold: ops.Ptr(true)}}}},
			&ops.RangeDeleteConditionalFormat{At: ops.AtSqref("Data!H1:H3")}},
			nil, nil, false}, // the rule's new dxfs entry stays (range.delete_conditional_format)
		{"hyperlink", []ops.Spec{&ops.RangeSetHyperlink{At: ops.AtRange("Data!H1"), URL: ops.Ptr("https://example.com/")}, &ops.RangeDeleteHyperlink{At: ops.AtRange("Data!H1")}},
			nil, nil, true},
		{"hyperlink, sheet with relationships", []ops.Spec{&ops.RangeSetHyperlink{At: ops.AtRange("Other!H5"), URL: ops.Ptr("https://example.com/")}, &ops.RangeDeleteHyperlink{At: ops.AtRange("Other!H5")}},
			nil, nil, true},
		// The filter's _xlnm._FilterDatabase name is kept, as Excel
		// keeps it (range.delete_auto_filter): the plan writes it.
		{"auto filter", []ops.Spec{&ops.RangeSetAutoFilter{At: ops.AtRange("Data!A1:D4")}, &ops.RangeDeleteAutoFilter{At: ops.AtText("sheet:Data")}},
			nil, nil, false},
		{"rows", []ops.Spec{&ops.RowInsert{At: ops.AtRows("Data!2:2"), Position: ops.Before, Count: ops.Ptr(2)}, &ops.RowDelete{At: ops.AtRows("Data!2:3")}},
			nil, nil, true},
		{"columns", []ops.Spec{&ops.ColumnInsert{At: ops.AtCols("Data!B:B"), Position: ops.After, Count: ops.Ptr(1)}, &ops.ColumnDelete{At: ops.AtCols("Data!C:C")}},
			nil, nil, true},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			xlsxtest.Skip(t, func() {
				for _, extra := range []bool{false, true} {
					specs := c.specs
					if extra {
						specs = append(slices.Clone(specs), &ops.CellSet{At: ops.AtCell("Data!F9"), Value: ops.Str("x")})
					}
					res, _, _, err := tbRun(t, tbBook(), specs...)
					if err != nil {
						t.Fatalf("extra %v: %v", extra, err)
					}
					if strings.Join(res.Deleted, " ") != strings.Join(c.deleted, " ") {
						t.Errorf("extra %v: deleted %q, want %q", extra, res.Deleted, c.deleted)
					}
					for _, id := range res.ChangedIDs {
						if slices.ContainsFunc(c.gone, func(g string) bool { return strings.EqualFold(g, id) }) {
							t.Errorf("extra %v: changed %v lists %s, which the plan deleted", extra, res.ChangedIDs, id)
						}
					}
					if extra {
						if !slices.Contains(res.ChangedIDs, "Data!F9") {
							t.Errorf("changed %v lacks Data!F9", res.ChangedIDs)
						}
					} else if c.noOp && (len(res.Parts) != 0 || res.Saved != "" || res.NewBase != res.Base || len(res.ChangedIDs) != 0) {
						t.Errorf("made and deleted again wrote %v (changed %v)", res.Parts, res.ChangedIDs)
					}
				}
			})
		})
	}
}
