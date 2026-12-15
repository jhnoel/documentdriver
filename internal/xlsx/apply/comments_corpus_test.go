package apply

import (
	"errors"
	"maps"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
)

// TestCommentsCorpus: on every corpus workbook,
//
//   - read --kind comments succeeds (or the workbook is invalid);
//   - every legacy comment it shows is sent back as comment.set in one
//     plan, which writes nothing;
//   - a comment is added to the first sheet, on the first cell of
//     column A from row 1 down that has none, and reads back; every
//     part other than the sheet, its relationships, its comments part,
//     its VML drawing and the content types is left byte for byte; or
//     it is refused with a code a broken file or the op's rules explain
//     (VML that is not well-formed, a Strict workbook);
//   - a workbook with comments runs the comments law suite.
//
// It logs the counts.
func TestCommentsCorpus(t *testing.T) {
	dir := xlsxCorpus(t)
	if dir == "" {
		t.Skip("no xlsx corpus (set XLSX_CORPUS)")
	}
	files := corpustest.Files(xlsxFiles(dir), dir)
	res := corpustest.Run(t, files, func(t *testing.T, f corpustest.File, r *map[string]int) {
		*r = map[string]int{}
		data, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		wb, err := read.Workbook(data, read.Options{})
		if err != nil || len(wb.Sheets) == 0 {
			(*r)["no summary"]++
			return
		}
		c, err := read.Comments(data, "", read.Options{})
		if err != nil {
			t.Errorf("read --kind comments: %v", err)
			(*r)["read BUG"]++
			return
		}
		var back []ops.Spec
		taken := map[string]bool{}
		for _, e := range c.Comments {
			taken[e.At] = true
			(*r)["comments read"]++
			if e.Threaded {
				(*r)["threaded comments read"]++
				continue
			}
			back = append(back, &ops.CommentSet{At: ops.AtCell(e.At), Text: e.Text})
		}
		if len(back) > 0 {
			(*r)["identity plans"]++
			out := filepath.Join(t.TempDir(), "same.xlsx")
			got, err := Run(f.Path, ops.NewPlan(back...), Options{Out: out})
			var e *cli.Error
			switch {
			case errors.As(err, &e) && e.Code == cli.CodeUnreadableTarget:
				(*r)["identity unreadable_target: "+classify(e)]++
			case err != nil:
				t.Errorf("identity plan of %d comments: %v", len(back), err)
			case got.Saved != "" || len(got.Parts) != 0:
				t.Errorf("identity plan of %d comments wrote %v", len(back), got.Parts)
			default:
				(*r)["comments sent back as no-ops"] += len(back)
			}
		}
		sh := wb.Sheets[0].Name
		at := ""
		for row := 1; at == "" && row < 1000; row++ {
			if a := model.Cell(sh, row, 1); !taken[a] {
				at = a
			}
		}
		add := ops.NewPlan(&ops.CommentAdd{At: ops.AtCell(at), Text: "dd corpus <&>\nline two", Author: "dd corpus"})
		out := filepath.Join(t.TempDir(), "add.xlsx")
		got, err := Run(f.Path, add, Options{Out: out})
		if err != nil {
			var e *cli.Error
			if !errors.As(err, &e) || !corpusRefusals[e.Code] {
				t.Errorf("add at %s: %v", at, err)
				(*r)["add BUG"]++
				return
			}
			(*r)["add "+e.Code+": "+classify(e)]++
			t.Logf("add at %s: %s: %s (%s)", at, e.Code, e.Message, e.Detail)
			return
		}
		(*r)["add ok"]++
		written, err := os.ReadFile(out) //nolint:gosec // test output
		if err != nil {
			t.Fatal(err)
		}
		if zipReadable(data) {
			checkUntouched(t, data, written, got.Parts)
		}
		sheetParts, _, _, err := lawSheetLinks(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		for _, p := range got.Parts {
			if !strings.HasSuffix(p, ".rels") && !strings.Contains(p, "comments") && !strings.HasSuffix(p, ".vml") &&
				p != sheetParts[sh] && p != "/[Content_Types].xml" {
				t.Errorf("add changed %s", p)
			}
		}
		after, err := read.Comments(written, sh, read.Options{})
		if err != nil {
			t.Fatalf("read after add: %v", err)
		}
		found := false
		for _, e := range after.Comments {
			found = found || e.At == at && e.Text == "dd corpus <&>\nline two" && e.Author == "dd corpus"
		}
		if !found {
			t.Errorf("the added comment at %s does not read back: %+v", at, after.Comments)
		}
		if len(back) > 0 {
			var rep laws.Report
			commentsSuite().Check(t, f.Path, 61, &rep)
			(*r)["laws inverse read back"] += rep.InverseOK
			(*r)["laws undo pairs"] += rep.UndoPlans
			(*r)["laws sequence pairs"] += rep.SequencePairs
			(*r)["laws atomic plans"] += rep.AtomicPlans
		}
	})
	if corpustest.Sharded() {
		return
	}
	total := map[string]int{}
	for _, r := range res {
		for k, n := range r.Value {
			total[k] += n
		}
	}
	for _, k := range slices.Sorted(maps.Keys(total)) {
		t.Logf("%-60s %d", k, total[k])
	}
	if total["comments sent back as no-ops"] == 0 || total["add ok"] == 0 {
		t.Error("the corpus exercised no comment")
	}
}
