package laws

import (
	"bytes"
	"errors"
	"fmt"
	"math/rand/v2"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/corpustest"
	harness "github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/pptx/model"
	"github.com/jhnoel/documentdriver/internal/pptx/ops"
	"github.com/jhnoel/documentdriver/internal/pptx/ops/edit"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// The slide operations' laws. slide.reorder is a harness suite: each
// slide's value is its place in the slide list, "after slide2" (or
// "before slide2" for the first slide), set by a slide.reorder, so the
// five laws hold as for any property (the presentation part has no
// units and changes as a whole; every other part stays byte for byte).
// slide.delete removes parts, which the harness does not model, so its
// laws are checked beside it (checkSlideDelete): read after write,
// untargeted parts, no part over- or under-deleted, no new dangling
// relationship, atomicity under injected failures, and sequencing.

// deckSlides returns the deck's presentation part and slide addresses
// in presentation order.
func deckSlides(path string) (string, []string, error) {
	p, err := opc.Open(path)
	if err != nil {
		return "", nil, err
	}
	defer p.Close()
	d, err := model.OpenDeck(p)
	if err != nil {
		return "", nil, err
	}
	var out []string
	for _, s := range d.Slides {
		out = append(out, model.ShortName(s))
	}
	return d.PresPart, out, nil
}

// slidePlan compiles slide operations, written in full.
func slidePlan(specs ...map[string]any) []ops.Op { return plan("slide1", specs...) }

// refusedSlideOp reports whether err is a refusal the slide operations
// document: operation_failed or unreadable_target.
func refusedSlideOp(err error) bool {
	var e *cli.Error
	return errors.As(err, &e) && (e.Code == cli.CodeOperationFailed || e.Code == cli.CodeUnreadableTarget)
}

// slideOrderSuite is the slide order law suite on one deck: a slide's
// place in the slide list, written by slide.reorder. Vary needs the
// deck's slides, which the suite keeps from its first Read (the set of
// slides never changes under a reorder, and every varied value is
// applied to the deck as first read).
func slideOrderSuite(budget int) *harness.Suite[string] {
	var first []string
	return &harness.Suite[string]{
		Name: "slide order",
		Read: func(path string) ([]harness.Value[string], error) {
			pres, slides, err := deckSlides(path)
			if err != nil || len(slides) < 2 {
				return nil, err
			}
			if first == nil {
				first = slides
			}
			var out []harness.Value[string]
			for i, s := range slides {
				v := "before " + slides[1]
				if i > 0 {
					v = "after " + slides[i-1]
				}
				out = append(out, harness.Value[string]{Target: harness.Target{Part: pres, Addr: s}, V: v})
			}
			return out, nil
		},
		Show: func(v string) string { return v },
		Set: func(t harness.Target, v string) harness.Op {
			pos, other, _ := strings.Cut(v, " ")
			return slidePlan(map[string]any{"op": "slide.reorder", "at": t.Addr, "to": other, "position": pos})
		},
		// The candidates read back as set: after any slide but itself and
		// its predecessor, or, when it is not first, before the first.
		Vary: func(rng *rand.Rand, t harness.Target, cur string) string {
			var cands []string
			for _, s := range first {
				if s != t.Addr && "after "+s != cur {
					cands = append(cands, "after "+s)
				}
			}
			if !strings.HasPrefix(cur, "before ") {
				cands = append(cands, "before "+first[0])
			}
			return cands[rng.IntN(len(cands))]
		},
		Apply:   applyPlan,
		Refused: refusedSlideOp,
		Units:   edit.Units(),
		Owns:    func(harness.Target, *tree.Node) bool { return false },
		Fail:    failing,
		Budget:  budget,
	}
}

// slideCounts tallies the slide delete laws over decks.
type slideCounts struct {
	decks, deletes, ok, atomic, sequenced int
	refused                               map[string]int
}

// add sums o into c.
func (c *slideCounts) add(o slideCounts) {
	c.decks += o.decks
	c.deletes += o.deletes
	c.ok += o.ok
	c.atomic += o.atomic
	c.sequenced += o.sequenced
	if c.refused == nil {
		c.refused = map[string]int{}
	}
	addInts(c.refused, o.refused)
}

// String summarizes the counts.
func (c slideCounts) String() string {
	return fmt.Sprintf("decks %d; slide.delete %d: %d deleted (laws checked), refused %v; atomicity %d plans; sequencing %d pairs",
		c.decks, c.deletes, c.ok, c.refused, c.atomic, c.sequenced)
}

// refusalKind names a refusal for the counts: its code and the start of
// its message, without the slide's own name.
var slideName = regexp.MustCompile(`slide\d+`)

// refusalKind returns a short, deck-independent name of a refusal.
func refusalKind(err error) string {
	var e *cli.Error
	if !errors.As(err, &e) {
		return "other"
	}
	msg := slideName.ReplaceAllString(e.Message, "slideN")
	if i := strings.IndexAny(msg, ";("); i > 0 {
		msg = msg[:i]
	}
	return e.Code + ": " + strings.TrimSpace(msg)
}

// relsOf returns, by source part key, the internal relationships of every
// relationships part of the package as id -> target part.
func relsOf(path string) (map[string]map[string]string, error) {
	p, err := opc.Open(path)
	if err != nil {
		return nil, err
	}
	defer p.Close()
	out := map[string]map[string]string{}
	for _, n := range p.Names() {
		dir, file := filepath.Split(n)
		if !strings.HasSuffix(dir, "/_rels/") || !strings.HasSuffix(file, ".rels") {
			continue
		}
		src := strings.TrimSuffix(dir, "_rels/") + strings.TrimSuffix(file, ".rels")
		rels, err := p.Rels(src)
		if err != nil {
			continue // unreadable before and after: not this law's
		}
		m := map[string]string{}
		for _, r := range rels.All() {
			if r.External() {
				continue
			}
			if tp, err := rels.TargetPart(r); err == nil {
				m[r.ID] = opc.PartKey(tp)
			}
		}
		out[opc.PartKey(src)] = m
	}
	return out, nil
}

// checkSlideDelete checks the slide.delete laws on one deck, deleting
// its first and its last slide (one plan each), and with second its
// second slide too.
func checkSlideDelete(t *testing.T, src string, second bool, c *slideCounts) {
	path := private(t, src)
	pres, slides, err := deckSlides(path)
	if err != nil || len(slides) == 0 {
		t.Logf("unreadable or no slides: %v", err)
		return
	}
	c.decks++
	if c.refused == nil {
		c.refused = map[string]int{}
	}
	targets := []string{slides[0]}
	if second && len(slides) > 2 {
		targets = append(targets, slides[1])
	}
	if len(slides) > 1 {
		targets = append(targets, slides[len(slides)-1])
	}
	var done []string
	for _, s := range targets {
		c.deletes++
		dst := filepath.Join(t.TempDir(), "out.pptx")
		err := applyPlan(path, dst, []harness.Op{slidePlan(map[string]any{"op": "slide.delete", "at": s})})
		switch {
		case err != nil && refusedSlideOp(err):
			c.refused[refusalKind(err)]++
			t.Logf("%s: refused: %v", s, err)
			continue
		case err != nil:
			t.Errorf("%s: %v", s, err)
			continue
		}
		if err := deleteLaws(path, dst, pres, s, slides); err != nil {
			t.Errorf("%s: %v", s, err)
			continue
		}
		c.ok++
		done = append(done, s)
	}
	if len(done) == 0 {
		return
	}
	// Atomicity: a failure after the delete, and faults at each save
	// stage, leave the file as it was.
	c.atomic += checkAtomic(t, path, slidePlan(map[string]any{"op": "slide.delete", "at": done[0]}))
	// Sequencing: [a, b] equals [a] then [b].
	if len(done) >= 2 && len(slides) > 2 {
		a := slidePlan(map[string]any{"op": "slide.delete", "at": done[0]})
		b := slidePlan(map[string]any{"op": "slide.delete", "at": done[1]})
		dir := t.TempDir()
		one, two := filepath.Join(dir, "one.pptx"), filepath.Join(dir, "two.pptx")
		errAB := applyPlan(path, one, []harness.Op{a, b})
		errA := applyPlan(path, two, []harness.Op{a})
		var errB error
		if errA == nil {
			errB = applyPlan(two, two, []harness.Op{b})
		}
		switch {
		case errAB != nil || errA != nil || errB != nil:
			if !refusedSlideOp(errAB) {
				t.Errorf("sequencing: %v / %v / %v", errAB, errA, errB)
			}
		default:
			if err := harness.SameParts(one, two, ""); err != nil {
				t.Errorf("sequencing: [a, b] and [a] then [b]: %v", err)
			}
			c.sequenced++
		}
	}
}

// checkAtomic checks that a plan of op followed by a failing operation,
// and op alone under a fault at each save stage, leave the deck at path
// as it was, and returns the number of plans checked.
func checkAtomic(t *testing.T, path string, op []ops.Op) int {
	t.Helper()
	before, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	info, err := os.Stat(path)
	if err != nil {
		t.Fatal(err)
	}
	same := func(what string) {
		b, _ := os.ReadFile(path)
		i, _ := os.Stat(path)
		if !bytes.Equal(b, before) || !i.ModTime().Equal(info.ModTime()) {
			t.Errorf("%s: the deck changed", what)
		}
		if es, _ := os.ReadDir(filepath.Dir(path)); len(es) != 1 {
			t.Errorf("%s: %d files beside the deck", what, len(es))
		}
	}
	n := 0
	if err := applyPlan(path, path, []harness.Op{op, failing()}); err == nil {
		t.Errorf("a plan failing after %s succeeded", op[0].Name())
	}
	same("failing operation")
	n++
	for _, stage := range []string{opc.StageCreate, opc.StageWrite, opc.StageSync, opc.StageRename} {
		restore := opc.SetFaultHookFor(path, func(st, _ string) error {
			if st == stage {
				return errors.New("injected at " + st)
			}
			return nil
		})
		err := applyPlan(path, path, []harness.Op{op})
		restore()
		if err == nil {
			t.Errorf("a fault at %s was not reported", stage)
		}
		same("fault at " + stage)
		n++
	}
	return n
}

// deleteLaws checks one delete of slide s from src, written to dst:
//
//   - read after write: dst's slide list is src's without s, in order,
//     and every slide left reads;
//   - untargeted: every part in both is byte for byte the same, except
//     the presentation part, its relationships, the content types and
//     relationships parts that lost only relationships to s's part; a
//     view properties part loses the entries of s folded in outline
//     view, and nothing else;
//   - no over-deletion: every part src reaches without passing through
//     s's part is still there;
//   - no under-deletion: no part survives that a relationship referred
//     to in src and none does in dst (a part only s reached is gone
//     unless a part outside, such as an unreached one, still refers to
//     it);
//   - no new dangling relationship: every internal relationship of dst
//     targets a part dst has, unless it dangled in src already.
func deleteLaws(src, dst, pres, s string, slides []string) error {
	_, got, err := deckSlides(dst)
	if err != nil {
		return err
	}
	want := slices.DeleteFunc(slices.Clone(slides), func(x string) bool { return x == s })
	if strings.Join(got, " ") != strings.Join(want, " ") {
		return fmt.Errorf("slides %v, want %v", got, want)
	}
	if err := readAll(dst); err != nil {
		return err
	}
	pa, err := harness.Parts(src)
	if err != nil {
		return err
	}
	pb, err := harness.Parts(dst)
	if err != nil {
		return err
	}
	ra, err := relsOf(src)
	if err != nil {
		return err
	}
	rb, err := relsOf(dst)
	if err != nil {
		return err
	}
	p, err := opc.Open(src)
	if err != nil {
		return err
	}
	defer p.Close()
	d, err := model.OpenDeck(p)
	if err != nil {
		return err
	}
	part, err := d.ResolveSlide(s)
	if err != nil {
		return err
	}
	key := opc.PartKey(part)
	alive, complete := p.Reach("/", func(n string) bool { return opc.PartKey(n) == key }, nil)
	mine, _ := p.Reach(part, func(n string) bool { _, ok := alive[opc.PartKey(n)]; return ok }, nil)
	var errs []error
	may := map[string]bool{opc.PartKey(pres): true, opc.PartKey(opc.RelsName(pres)): true, opc.PartKey(opc.ContentTypesName): true}
	for n, a := range pa {
		k := opc.PartKey(n)
		b, ok := pb[n]
		switch {
		case !ok:
			if _, live := alive[k]; live {
				errs = append(errs, fmt.Errorf("part %s, which the deck reaches without %s, is gone", n, s))
			}
		case bytes.Equal(a, b) || may[k]:
		case strings.HasSuffix(k, ".rels"):
			srcKey := opc.PartKey(strings.Replace(strings.TrimSuffix(n, ".rels"), "/_rels/", "/", 1))
			for id, tp := range ra[srcKey] {
				if _, kept := rb[srcKey][id]; !kept && tp != key {
					errs = append(errs, fmt.Errorf("%s lost relationship %s to %s", n, id, tp))
				}
			}
			if len(rb[srcKey]) >= len(ra[srcKey]) {
				errs = append(errs, fmt.Errorf("%s changed without losing a relationship", n))
			}
		case string(b) == unfolded(string(a), ra[k], key):
		default:
			errs = append(errs, fmt.Errorf("untargeted part %s changed", n))
		}
	}
	ka, kb := keySet(pa), keySet(pb)
	targeted := func(rs map[string]map[string]string) map[string]bool {
		out := map[string]bool{}
		for _, m := range rs {
			for _, tp := range m {
				out[tp] = true
			}
		}
		return out
	}
	ta, tb := targeted(ra), targeted(rb)
	if complete {
		for k, n := range mine {
			if kb[k] && !tb[k] {
				errs = append(errs, fmt.Errorf("part %s, which only %s reached, survived with nothing referring to it", n, s))
			}
		}
	}
	for k := range kb {
		if ta[k] && !tb[k] {
			errs = append(errs, fmt.Errorf("part %s lost every relationship to it but survived", k))
		}
	}
	for srcKey, m := range rb {
		for id, tp := range m {
			if kb[tp] {
				continue
			}
			if old, ok := ra[srcKey][id]; ok && old == tp && !ka[tp] {
				continue // dangled before
			}
			errs = append(errs, fmt.Errorf("%s relationship %s targets %s, which is gone", srcKey, id, tp))
		}
	}
	return errors.Join(errs...)
}

// foldedEntry matches the entry of a slide folded in outline view.
var foldedEntry = regexp.MustCompile(`<p:sld r:id="([^"]*)" collapse="1"/>`)

// unfolded is a view properties part without the entries of folded slides
// that one of its relationships rels, id to target, leads to the slide
// part key.
func unfolded(view string, rels map[string]string, key string) string {
	return foldedEntry.ReplaceAllStringFunc(view, func(e string) string {
		if rels[foldedEntry.FindStringSubmatch(e)[1]] == key {
			return ""
		}
		return e
	})
}

// keySet returns the part keys of parts.
func keySet(parts map[string][]byte) map[string]bool {
	out := make(map[string]bool, len(parts))
	for n := range parts {
		out[opc.PartKey(n)] = true
	}
	return out
}

// readAll reads every slide of the deck through the read model.
func readAll(path string) error {
	p, err := opc.Open(path)
	if err != nil {
		return err
	}
	defer p.Close()
	d, err := model.OpenDeck(p)
	if err != nil {
		return err
	}
	for _, s := range d.Slides {
		if _, err := d.ReadSlide(s); err != nil {
			return fmt.Errorf("%s does not read after the delete: %w", s, err)
		}
	}
	return nil
}

// slideFixtures are the fixture decks the slide laws run on: the
// committed fixtures, the four-slide deck and its variants with a chart
// and with slides folded in outline view.
func slideFixtures(t *testing.T) map[string]string {
	all := testdeck.All(t)
	all["slides"] = testdeck.Slides(t)
	all["slides-chart"] = testdeck.SlidesChart(t)
	all["slides-folded"] = testdeck.SlidesFolded(t)
	return all
}

func TestSlideLawsFixtures(t *testing.T) {
	rep := &harness.Report{}
	c := &slideCounts{}
	for name, path := range slideFixtures(t) {
		t.Run(name, func(t *testing.T) {
			slideOrderSuite(1000).Check(t, path, uint64(len(name)), rep)
			checkSlideDelete(t, path, true, c)
		})
	}
	t.Logf("slide order: %v", rep)
	t.Log(c)
	if rep.IdentityPlans == 0 || rep.InverseOK == 0 || rep.AtomicStages == 0 || rep.SequencePairs == 0 || c.ok == 0 || c.atomic == 0 || c.sequenced == 0 {
		t.Fatalf("slide laws exercised nothing: %v; %v", rep, c)
	}
}

func TestSlideLawsCorpus(t *testing.T) {
	t.Parallel() // beside the other corpus suites (corpus_test.go)
	files, missing := nativeFiles(t)
	type deck struct {
		rep harness.Report
		c   slideCounts
	}
	rep := &harness.Report{}
	c := &slideCounts{}
	for _, r := range corpustest.Run(t, files, func(t *testing.T, f corpustest.File, d *deck) {
		slideOrderSuite(3).Check(t, f.Path, uint64(len(f.Name)), &d.rep)
		checkSlideDelete(t, f.Path, false, &d.c)
	}) {
		rep.Add(r.Value.rep)
		c.add(r.Value.c)
	}
	t.Logf("slide order: %v; %d manifest decks missing on disk", rep, missing)
	t.Log(c)
}
