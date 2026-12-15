package apply

import (
	"crypto/sha256"
	"encoding/hex"
	"maps"
	"os"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ascii"
	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/ops"
	"github.com/jhnoel/documentdriver/internal/linkurl"
	"github.com/jhnoel/documentdriver/internal/ooxml/xmlscan"
)

// linkHref matches a link of read's markup: href and, for a target a
// plan may not newly write, the stored target in data-href.
var linkHref = regexp.MustCompile(`<a href="([^"]*)"(?: data-href="([^"]*)")?`)

// TestLinkTargetsCorpus: on every DOCX_CORPUS document, every body
// paragraph whose markup read shows with a link is sent back as read
// shows it (paragraph.replace, direct mode), one paragraph per plan:
// none is refused for its link (rulings R4), whatever the stored
// target. It logs the outcomes and the stored targets by class under
// rulings F3 (internal #name links apart).
func TestLinkTargetsCorpus(t *testing.T) {
	dir := os.Getenv("DOCX_CORPUS")
	if dir == "" {
		t.Skip("DOCX_CORPUS is not set")
	}
	paths := scanCorpus(t, "all", dir, func([]byte) bool { return true })
	results := corpustest.Run(t, inputFiles(t, paths), func(t *testing.T, f corpustest.File, r *map[string]int) {
		*r = map[string]int{}
		b, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		if _, err := model.OpenDocument(b); err != nil {
			return
		}
		sum := sha256.Sum256(b)
		base := ops.SourceHash("sha256:" + hex.EncodeToString(sum[:]))
		ids, els := paragraphElements(readMarkup(t, f.Path))
		for _, id := range ids {
			links := linkHref.FindAllStringSubmatch(els[id], -1)
			if len(links) == 0 {
				continue
			}
			for _, m := range links {
				target := xmlscan.DecodeAttr(m[1])
				if m[2] != "" {
					target = xmlscan.DecodeAttr(m[2])
				}
				(*r)["stored target: "+docxTargetClass(target)]++
			}
			p, d := ops.NewPlan(base, "Ann", ops.ChangeMode("direct"), &ops.ReplaceParagraph{At: ops.ParagraphAddress(id), HTML: els[id]})
			if d != nil {
				(*r)["plan refused "+d.Code]++
				continue
			}
			res, err := Run(f.Path, p, Options{View: viewOpt})
			if err != nil {
				t.Fatalf("%s: %v", id, err)
			}
			switch {
			case res.Outcome == Rejected && strings.Contains(res.Diagnostic.Message, "hyperlink URL"):
				t.Errorf("%s: a stored link refused: %s %s", id, res.Diagnostic.Path, res.Diagnostic.Message)
				(*r)["link refusals"]++
			case res.Outcome == Rejected:
				msg := res.Diagnostic.Message
				(*r)["refused for another reason: "+res.Diagnostic.Code+" "+msgParaIDs.ReplaceAllString(msg[:min(len(msg), 60)], "P")]++
			case len(res.Parts) == 0:
				(*r)["linked paragraphs sent back writing nothing"]++
			default:
				(*r)["linked paragraphs sent back writing parts"]++
			}
		}
	})
	total := map[string]int{}
	for _, res := range results {
		for k, n := range res.Value {
			total[k] += n
		}
	}
	for _, k := range slices.Sorted(maps.Keys(total)) {
		t.Logf("%-60s %d", k, total[k])
	}
}

// docxTargetClass is a stored link target's class under rulings F3:
// internal (#name or none), allowed (linkurl.Allowed), another scheme
// (named) or no scheme.
func docxTargetClass(u string) string {
	u = strings.TrimSpace(u)
	switch {
	case u == "" || u[0] == '#':
		return "internal"
	case linkurl.Allowed(u):
		return "allowed"
	}
	if s, ok := linkurl.Scheme(u); ok {
		return "other scheme " + ascii.Lower(s)
	}
	return "no scheme"
}
