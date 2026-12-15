package apply

import (
	"errors"
	"maps"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ascii"
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/linkurl"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/read"
)

// TestHyperlinksCorpus: on every corpus workbook,
//
//   - every link read shows on every worksheet that range.set_hyperlink
//     can take back (lawSendable: not a file: or relative URL, not two
//     links on one cell) is sent back in one plan, which writes nothing;
//   - a URL link is added to A1 of the first sheet, which reads back,
//     leaves every part but that sheet and its relationships byte for
//     byte, or is refused with a code a broken file or the op's rule
//     explains (a link already crossing A1, a Strict workbook);
//   - a workbook with links runs the hyperlinks law suite.
//
// It logs the counts: links read, sent back, not sendable and why.
func TestHyperlinksCorpus(t *testing.T) {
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
		parts, links, order, err := lawSheetLinks(f.Path)
		if err != nil {
			(*r)["unreadable"]++
			return
		}
		var back []ops.Spec
		for _, name := range order {
			all := links[name]
			for k, h := range all {
				(*r)["links read"]++
				if h.URL != "" {
					(*r)["stored url: "+linkurlClass(h.URL)]++
				}
				if lawSendable(all, k) {
					back = append(back, sendBack(h))
					continue
				}
				switch {
				case h.URL == "" && h.Location == "":
					(*r)["not sendable: no url or location"]++
				case h.URL != "" && !ops.SafeLinkURL(h.URL):
					(*r)["not sendable: url refused ("+urlScheme(h.URL)+")"]++
				default:
					(*r)["not sendable: shares cells or text refused"]++
				}
			}
		}
		if len(back) > 0 {
			(*r)["identity plans"]++
			out := filepath.Join(t.TempDir(), "same.xlsx")
			got, err := Run(f.Path, ops.NewPlan(back...), Options{Out: out})
			switch {
			case err != nil:
				t.Errorf("identity plan of %d links: %v", len(back), err)
			case got.Saved != "" || len(got.Parts) != 0:
				t.Errorf("identity plan of %d links wrote %v", len(back), got.Parts)
			default:
				(*r)["links sent back as no-ops"] += len(back)
			}
		}

		sh := wb.Sheets[0].Name
		add := ops.NewPlan(&ops.RangeSetHyperlink{At: ops.AtRange(model.Cell(sh, 1, 1)), URL: ops.Ptr("https://example.com/dd?a=1&b=<2>"), Tooltip: ops.Ptr("dd corpus")})
		out := filepath.Join(t.TempDir(), "add.xlsx")
		got, err := Run(f.Path, add, Options{Out: out})
		if err != nil {
			var e *cli.Error
			if !errors.As(err, &e) || !corpusRefusals[e.Code] {
				t.Errorf("add: %v", err)
				(*r)["add BUG"]++
				return
			}
			(*r)["add "+e.Code+": "+classify(e)]++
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
		for _, p := range got.Parts {
			if k := opc.PartKey(p); k != opc.PartKey(parts[sh]) && k != opc.PartKey(opc.RelsName(parts[sh])) && k != opc.PartKey(opc.ContentTypesName) {
				t.Errorf("add changed %s (sheet %s)", p, parts[sh])
			}
		}
		at, _ := cli.Marshal(model.Cell(sh, 1, 1))
		if l := linksOf(t, written, model.Cell(sh, 1, 1)); !strings.Contains(l, `{"at":`+string(at)+`,"url":"https://example.com/dd?a=1&b=<2>","tooltip":"dd corpus"}`) {
			t.Errorf("add reads back %s", l)
		}
		if (*r)["links read"] > 0 {
			var rep laws.Report
			hyperlinksSuite().Check(t, f.Path, 41, &rep)
			(*r)["laws inverse read back"] += rep.InverseOK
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
	if total["links sent back as no-ops"] == 0 || total["add ok"] == 0 {
		t.Error("the corpus exercised no link")
	}
}

// urlScheme is the scheme of u as typed, lower-cased ("" for none), for
// the counts.
func urlScheme(u string) string {
	if i := strings.IndexByte(u, ':'); i > 0 && !strings.ContainsAny(u[:i], `/\.`) {
		return strings.ToLower(u[:i])
	}
	return "no scheme"
}

// linkurlClass is the class of a stored link target under rulings F3,
// for the counts: "allowed" (linkurl.Allowed), "other scheme" (with its
// scheme, lower-cased) or "no scheme".
func linkurlClass(u string) string {
	if linkurl.Allowed(u) {
		return "allowed"
	}
	if s, ok := linkurl.Scheme(strings.Trim(u, " ")); ok {
		return "other scheme " + ascii.Lower(s)
	}
	return "no scheme"
}
