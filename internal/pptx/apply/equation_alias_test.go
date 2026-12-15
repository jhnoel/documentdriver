package apply

import (
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ids"
	"github.com/jhnoel/documentdriver/internal/pptx/pptxtest"
)

// eqAliasRun applies the ops as one plan to src with a fixed id source,
// writing out (a dry run when out is ""), and returns the result.
func eqAliasRun(t *testing.T, src, out string, ops ...map[string]any) (*Result, error) {
	t.Helper()
	b, err := json.Marshal(map[string]any{"ops": ops})
	if err != nil {
		t.Fatal(err)
	}
	return Run(src, b, Options{Out: out, DryRun: out == "", IDs: ids.Fixed(1, testClock)})
}

// TestEquationAlias: the equations of an object the plan made are named
// through its alias, $d/equation:n, in text.set's delete and in the
// html's data-ref, as table cells are ($t/row:2/cell:1), and deleting
// them lists nothing in deleted, which lists only what the input had
// (hunt5 #6). The laws for the alias form: identity (the copy's html
// sent back through the alias writes nothing beyond the copy), read
// after write (the deleted equation is gone from the copy, the
// original keeps both), atomicity (a later failure writes nothing) and
// sequencing (one plan equals the copy and the delete as two plans,
// the second naming the copy's address).
func TestEquationAlias(t *testing.T) {
	src := pptxtest.Deck(t, eqSlide())
	dir := t.TempDir()
	dup := map[string]any{"op": "object.duplicate", "at": "slide1/s3", "as": "d"}
	res, err := eqAliasRun(t, src, "", dup)
	if err != nil {
		t.Fatal(err)
	}
	cp := res.Aliases["d"]
	h3 := eqHTMLOf(t, src, "slide1/s3")
	under := func(addr string) string { return strings.ReplaceAll(h3, `data-ref="slide1/s3/`, `data-ref="`+addr+`/`) }
	drop := func(h, addr string) string {
		return strings.Replace(h, `<p style="margin-left:0pt;text-indent:0pt" data-bullet="none"><opaque data-ref="`+addr+`/equation:2" data-kind="equation"></opaque></p>`, "", 1)
	}
	if drop(h3, "slide1/s3") == h3 {
		t.Fatalf("fixture: no second equation paragraph in %s", h3)
	}

	// The finding: equations of the copy deleted by their real address
	// are not the input's, so deleted is empty.
	res, err = eqAliasRun(t, src, "", dup, map[string]any{"op": "text.set", "at": "$d", "html": "<p>x</p>", "delete": []string{cp + "/equation:1", cp + "/equation:2"}})
	if err != nil || len(res.Deleted) != 0 {
		t.Errorf("deleting a copy's equations: deleted %v, err %v; want none", res, err)
	}

	// Identity: the copy's html through the alias writes what the copy
	// alone writes.
	alone, withID := filepath.Join(dir, "alone.pptx"), filepath.Join(dir, "identity.pptx")
	if _, err := eqAliasRun(t, src, alone, dup); err != nil {
		t.Fatal(err)
	}
	if _, err := eqAliasRun(t, src, withID, dup, map[string]any{"op": "text.set", "at": "$d", "html": under("$d")}); err != nil {
		t.Fatalf("identity through the alias: %v", err)
	}
	if eqSlideXML(t, alone) != eqSlideXML(t, withID) {
		t.Errorf("identity through the alias wrote")
	}

	// Read after write, through the alias in delete and in data-ref.
	one := filepath.Join(dir, "one.pptx")
	res, err = eqAliasRun(t, src, one, dup, map[string]any{"op": "text.set", "at": "$d", "html": drop(under("$d"), "$d"), "delete": []string{"$d/equation:2"}})
	if err != nil {
		t.Fatalf("delete through the alias: %v", err)
	}
	if len(res.Deleted) != 0 {
		t.Errorf("deleted lists what the plan made: %v", res.Deleted)
	}
	if got, want := eqHTMLOf(t, one, cp), drop(under(cp), cp); got != want {
		t.Errorf("read after write:\n got %s\nwant %s", got, want)
	}
	if got := eqHTMLOf(t, one, "slide1/s3"); got != h3 {
		t.Errorf("the original changed: %s", got)
	}

	// Sequencing: the same as the copy, then the delete by the copy's
	// address, as two plans.
	two := filepath.Join(dir, "two.pptx")
	if _, err := eqAliasRun(t, alone, two, map[string]any{"op": "text.set", "at": cp, "html": drop(under(cp), cp), "delete": []string{cp + "/equation:2"}}); err != nil {
		t.Fatal(err)
	}
	if eqSlideXML(t, one) != eqSlideXML(t, two) {
		t.Errorf("one plan and two plans differ")
	}

	// Atomicity: a later failure writes nothing.
	failed := filepath.Join(dir, "failed.pptx")
	if _, err := eqAliasRun(t, src, failed, dup, map[string]any{"op": "text.set", "at": "$d", "html": drop(under("$d"), "$d"), "delete": []string{"$d/equation:2"}},
		map[string]any{"op": "object.move", "at": "slide1/s999", "dx": 1}); err == nil {
		t.Errorf("a failing plan applied")
	}
	if _, err := os.Stat(failed); err == nil {
		t.Errorf("a failing plan wrote")
	}

	// An alias address naming no equation is not_found at its entry,
	// worded with the address as given and the text's own.
	_, err = eqAliasRun(t, src, "", dup, map[string]any{"op": "text.set", "at": "$d", "html": drop(under("$d"), "$d"), "delete": []string{"$d/equation:3"}})
	var ce *cli.Error
	if !lawRefusal(err, &ce) || ce.Code != cli.CodeNotFound || ce.Path != "ops[1].delete[0]" ||
		!strings.Contains(ce.Message, `"$d/equation:3"`) || !strings.Contains(ce.Message, cp) {
		t.Errorf("an alias naming no equation: %v", err)
	}
	// Nor are a duplicated slide's, or those of a shape inside a copied
	// group.
	res, err = eqAliasRun(t, src, "", map[string]any{"op": "slide.duplicate", "at": "slide1"},
		map[string]any{"op": "text.set", "at": "slide2/s3", "html": drop(under("slide2/s3"), "slide2/s3"), "delete": []string{"slide2/s3/equation:2"}})
	if err != nil || len(res.Deleted) != 0 {
		t.Errorf("a duplicated slide's equation: %v, %v", res, err)
	}
	res, err = eqAliasRun(t, src, "", map[string]any{"op": "group.create", "at": []string{"slide1/s2", "slide1/s3"}, "name": "G", "as": "g"},
		map[string]any{"op": "object.duplicate", "at": "$g", "as": "c"})
	if err != nil {
		t.Fatal(err)
	}
	var inner string
	for _, o := range res.Changed {
		var v struct{ ID, Parent, HTML string }
		if json.Unmarshal(o, &v) == nil && v.Parent == res.Aliases["c"] && strings.Contains(v.HTML, "equation:2") {
			inner = v.ID
		}
	}
	if inner == "" {
		t.Fatalf("no equation shape in the copied group: %s", res.Changed)
	}
	res, err = eqAliasRun(t, src, "", map[string]any{"op": "group.create", "at": []string{"slide1/s2", "slide1/s3"}, "name": "G", "as": "g"},
		map[string]any{"op": "object.duplicate", "at": "$g", "as": "c"},
		map[string]any{"op": "text.set", "at": inner, "html": drop(under(inner), inner), "delete": []string{inner + "/equation:2"}})
	if err != nil || len(res.Deleted) != 0 {
		t.Errorf("a copied group's equation: %v, %v", res, err)
	}
	// The input's equations are still listed when deleted.
	res, err = eqAliasRun(t, src, "", dup, map[string]any{"op": "text.set", "at": "slide1/s3", "html": drop(h3, "slide1/s3"), "delete": []string{"slide1/s3/equation:2"}})
	if err != nil || strings.Join(res.Deleted, " ") != "slide1/s3/equation:2" {
		t.Errorf("the input's equation: %v, %v", res, err)
	}
}
