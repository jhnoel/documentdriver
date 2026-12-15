package ops

import (
	"errors"
	"slices"
	"testing"
)

// TestReadTables: the outermost tables of read's markup, a nested table
// inside its outer one, and no "<tablex" or "<tbody>".
func TestReadTables(t *testing.T) {
	outer := `<table><tbody><tr><td><table style="x"><tr><td><p>in</p></td></tr></table></td></tr></tbody></table>`
	second := "<table\nstyle=\"y\"><tr><td><p>b</p></td></tr></table>"
	s := `<p>a</p>` + outer + `<p>b</p><tablex></tablex>` + second + `<p>c</p>`
	if got := readTables(s); !slices.Equal(got, []string{outer, second}) {
		t.Errorf("readTables = %q", got)
	}
	if got := readTables(`<p>no table</p>`); got != nil {
		t.Errorf("readTables of no table = %q", got)
	}
}

// TestSplitStoryTables (ruling B40): read's tables sent back byte for
// byte are cut out and the paragraphs before each counted; a table
// changed, left out, added (in any case of the tag) is refused at html
// with the op's name; without a table read shows, the html is parsed
// whole, and a table in it is refused the same way.
func TestSplitStoryTables(t *testing.T) {
	table := `<table style="width:100%;"><tbody><tr><td><p>cell</p></td></tr></tbody></table>`
	read := "<p>a</p>\n" + table + "\n<p>b</p>\n<p>c</p>"
	paras, tables, err := splitStoryTables("footer.set", read, read)
	if err != nil || len(paras) != 3 || !slices.Equal(tables.gaps, []int{1}) {
		t.Fatalf("read's markup: %d paragraphs, %+v, %v; want 3, gaps [1]", len(paras), tables, err)
	}
	for name, src := range map[string]string{
		"changed":   "<p>a</p>" + `<table style="width:50%;"><tbody><tr><td><p>cell</p></td></tr></tbody></table>`,
		"left out":  "<p>a</p><p>b</p>",
		"added":     read + table,
		"added TAB": read + `<TABLE><tr><td><p>x</p></td></tr></TABLE>`,
	} {
		_, _, err := splitStoryTables("footer.set", read, src)
		var r *Rejection
		if !errors.As(err, &r) || r.Code != "operation_failed" || r.Field != "html" ||
			r.Msg != "footer.set does not change a table: send the table back as read shows it, with the same paragraphs before it" {
			t.Errorf("%s: %v, want the table refusal at html", name, err)
		}
	}
	if paras, tables, err := splitStoryTables("header.set", "<p>a</p>", "<p>x</p><p>y</p>"); err != nil || len(paras) != 2 || tables.gaps != nil {
		t.Errorf("no table: %d paragraphs, %+v, %v", len(paras), tables, err)
	}
	// A table in html for a story read shows no table in (or no story)
	// is a table added, refused with the same message.
	for _, readHTML := range []string{"<p>a</p>", ""} {
		_, _, err := splitStoryTables("header.set", readHTML, "<p>x</p>"+table)
		var r *Rejection
		if !errors.As(err, &r) || r.Code != "operation_failed" || r.Field != "html" ||
			r.Msg != "header.set does not change a table: send the table back as read shows it, with the same paragraphs before it" {
			t.Errorf("a table added to a story of none (read %q): %v, want the table refusal at html", readHTML, err)
		}
	}
}
