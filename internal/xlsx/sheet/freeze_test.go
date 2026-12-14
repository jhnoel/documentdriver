package sheet

import "testing"

// TestFreeze: the freeze cell from the first view's pane. Rows whose
// file is named are copied from corpus files.
func TestFreeze(t *testing.T) {
	for _, c := range []struct {
		name       string
		h          HeadInfo
		want       string
		frozen, ok bool
	}{
		{"no pane", HeadInfo{View: true}, "", false, true},
		{"split, not frozen", HeadInfo{View: true, Pane: true, XSplit: "2000", YSplit: "600"}, "", false, true},
		// apache-poi NumberFormatApproxTests.xlsx: the lower pane is scrolled.
		{"top row, scrolled pane", HeadInfo{View: true, Pane: true, YSplit: "1", PaneState: "frozen"}, "A2", true, true},
		// libreoffice freezePaneStartCell.xlsx.
		{"both", HeadInfo{View: true, ViewTopLeft: "A1", Pane: true, XSplit: "5", YSplit: "10", PaneState: "frozen"}, "F11", true, true},
		// libreoffice tdf152037.xlsx: scrolled to column B, rows frozen only.
		{"rows only, view scrolled right", HeadInfo{View: true, ViewTopLeft: "B1", Pane: true, YSplit: "10", PaneState: "frozen"}, "A11", true, true},
		{"columns only, view scrolled down", HeadInfo{View: true, ViewTopLeft: "A40", Pane: true, XSplit: "2", PaneState: "frozenSplit"}, "C1", true, true},
		{"both, view scrolled", HeadInfo{View: true, ViewTopLeft: "C5", Pane: true, XSplit: "1", YSplit: "2", PaneState: "frozen"}, "D7", true, true},
		{"zero splits", HeadInfo{View: true, Pane: true, PaneState: "frozen"}, "", false, true},
		{"fractional split", HeadInfo{View: true, Pane: true, YSplit: "1.5", PaneState: "frozen"}, "", true, false},
		{"bad top-left", HeadInfo{View: true, ViewTopLeft: "1A", Pane: true, YSplit: "1", PaneState: "frozen"}, "", true, false},
		{"past the grid", HeadInfo{View: true, Pane: true, YSplit: "1048576", PaneState: "frozen"}, "", true, false},
	} {
		t.Run(c.name, func(t *testing.T) {
			cell, frozen, ok := Freeze(c.h)
			got := ""
			if frozen && ok {
				got = cell.String()
			}
			if got != c.want || frozen != c.frozen || ok != c.ok {
				t.Errorf("got %q frozen %v ok %v, want %q %v %v", got, frozen, ok, c.want, c.frozen, c.ok)
			}
		})
	}
}
