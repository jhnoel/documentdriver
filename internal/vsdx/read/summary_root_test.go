package read

import (
	"os"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// TestDocumentPageNotPageContents checks that the summary counts the
// objects of a page only in a PageContents part: fixture V1 with its
// page's relationship pointing back at pages.xml (the cycle of
// libvisio's recursion-cycle.vsdx) lists page0 with no object count
// and the detail read --page gives, "vsdx: /visio/pages/pages.xml is not a
// PageContents part", never a count of 0 taken from the Pages part
// (a reader returns an absent value, not zero).
func TestDocumentPageNotPageContents(t *testing.T) {
	path := vsdxtest.Patched(t, "v1-minimal", map[string][2]string{
		"visio/pages/_rels/pages.xml.rels": {`Target="page1.xml"`, `Target="pages.xml"`},
	})
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	sum, err := Document(data, "B")
	if err != nil {
		t.Fatalf("Document: %v", err)
	}
	if len(sum.Pages) != 1 || sum.Pages[0].Objects != nil {
		t.Fatalf("pages %+v, want page0 with no object count", sum.Pages)
	}
	var got []string
	for _, n := range sum.Notes {
		if n.At == "page0" && strings.HasPrefix(n.Reason, "unreadable: ") {
			got = append(got, n.Reason)
		}
	}
	want := "unreadable: vsdx: /visio/pages/pages.xml is not a PageContents part"
	if len(got) != 1 || got[0] != want {
		t.Errorf("page0 unreadable notes %q, want [%q]", got, want)
	}
}
