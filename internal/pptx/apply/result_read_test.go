package apply

import (
	"encoding/json"
	"fmt"
	"maps"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/pptx/model"
	"github.com/jhnoel/documentdriver/internal/pptx/pptxtest"
	"github.com/jhnoel/documentdriver/internal/pptx/view"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// The result is a function of the input and the output (rulings R1, A3,
// A4, E1): changed is every unit read shows differently, deleted every
// address of the input that stopped resolving. The helper below derives
// both sets from read alone and compares them with what apply reported.

// readUnits is what read shows of one deck, for the result check.
type readUnits struct {
	// index is each slide's index by address.
	index map[string]int
	// notes is each slide's speaker notes, for slides whose notes read.
	notes map[string]model.Notes
	// slides are the slides read could read, by address.
	slides map[string]*model.Slide
	// objects is each object's read --detail full entry in EMU, its
	// paint position z left out (paint order is judged by reordered),
	// by address.
	objects map[string]string
	// eqs is the number of equations in each object's html, by address.
	eqs map[string]int
}

// reEquationRef finds an equation placeholder in an object's html.
var reEquationRef = regexp.MustCompile(`data-kind="equation"`)

// readDeckUnits reads the deck at path as read shows it.
func readDeckUnits(t *testing.T, path string) readUnits {
	t.Helper()
	p, err := opc.Open(path)
	if err != nil {
		t.Fatal(err)
	}
	defer p.Close()
	d, err := model.OpenDeck(p)
	if err != nil {
		t.Fatal(err)
	}
	u := readUnits{index: map[string]int{}, notes: map[string]model.Notes{}, slides: map[string]*model.Slide{}, objects: map[string]string{}, eqs: map[string]int{}}
	for i, part := range d.Slides {
		name := model.ShortName(part)
		u.index[name] = i + 1
		if n, err := d.Notes(part); err == nil {
			u.notes[name] = n
		}
		s, err := d.ReadSlide(part)
		if err != nil {
			continue // an unreadable slide shows no objects
		}
		u.slides[name] = s
		for _, o := range s.Objects {
			c := *o
			c.Z = 0
			j, err := view.ObjectJSON(&c, view.Options{Detail: view.Full, Units: "emu", Slide: name})
			if err != nil {
				t.Fatal(err)
			}
			addr := name + "/" + o.ID
			u.objects[addr] = string(j)
			if o.Text != nil {
				u.eqs[addr] = len(reEquationRef.FindAllStringIndex(o.Text.HTML, -1))
			}
		}
	}
	return u
}

// resultMismatches compares a result built with ChangedIDs against the
// input and output decks and returns each disagreement: a unit read
// shows differently (an object whose entry or relative paint order
// changed, a slide whose index or notes changed, a new slide or a new
// object on a slide the input had) that changed leaves out or the
// reverse, and an input address that stopped resolving (a slide, an
// object of a kept slide, an equation of a kept object, by count) that
// deleted leaves out or the reverse.
func resultMismatches(t *testing.T, in, out string, res *Result) []string {
	t.Helper()
	pre, post := readDeckUnits(t, in), readDeckUnits(t, out)
	want := map[string]bool{}
	for name, k := range post.index {
		j, had := pre.index[name]
		if !had || j != k || pre.notes[name] != post.notes[name] {
			want[name] = true
		}
		if !had {
			continue // a new slide is listed whole
		}
		ps, qs := pre.slides[name], post.slides[name]
		if ps == nil || qs == nil {
			continue
		}
		moved := reordered(ps, qs)
		for _, o := range qs.Objects {
			addr := name + "/" + o.ID
			if b, ok := pre.objects[addr]; !ok || b != post.objects[addr] || moved[o.ID] {
				want[addr] = true
			}
		}
	}
	gone := map[string]bool{}
	eqGone := map[string]int{}
	for name := range pre.index {
		if _, ok := post.index[name]; !ok {
			gone[name] = true
			continue
		}
		if pre.slides[name] == nil || post.slides[name] == nil {
			continue
		}
		for _, o := range pre.slides[name].Objects {
			addr := name + "/" + o.ID
			if _, ok := post.objects[addr]; !ok {
				gone[addr] = true
			} else if n := pre.eqs[addr] - post.eqs[addr]; n > 0 {
				eqGone[addr] = n
			}
		}
	}
	var bad []string
	got := map[string]bool{}
	for _, c := range res.Changed {
		var id string
		if err := json.Unmarshal(c, &id); err != nil {
			t.Fatalf("changed entry %s is not an address (run with ChangedIDs)", c)
		}
		if got[id] {
			bad = append(bad, "changed twice: "+id)
		}
		got[id] = true
		if !want[id] {
			bad = append(bad, "changed but reads the same: "+id)
		}
	}
	for _, id := range slices.Sorted(maps.Keys(want)) {
		if !got[id] {
			bad = append(bad, "reads differently but not changed: "+id)
		}
	}
	listed := map[string]bool{}
	eqListed := map[string]int{}
	for _, d := range res.Deleted {
		if listed[d] {
			bad = append(bad, "deleted twice: "+d)
		}
		listed[d] = true
		if obj, num, ok := strings.Cut(d, "/equation:"); ok {
			k, err := strconv.Atoi(num)
			if err != nil || k < 1 || k > pre.eqs[obj] {
				bad = append(bad, "deleted names no equation of the input: "+d)
			}
			eqListed[obj]++
			continue
		}
		if !gone[d] {
			bad = append(bad, "deleted but still resolves: "+d)
		}
	}
	for _, id := range slices.Sorted(maps.Keys(gone)) {
		if !listed[id] {
			bad = append(bad, "stopped resolving but not deleted: "+id)
		}
	}
	for _, obj := range slices.Sorted(maps.Keys(eqGone)) {
		if eqListed[obj] != eqGone[obj] {
			bad = append(bad, fmt.Sprintf("%s lost %d equations, deleted lists %d", obj, eqGone[obj], eqListed[obj]))
		}
	}
	for obj, n := range eqListed {
		if eqGone[obj] == 0 {
			bad = append(bad, fmt.Sprintf("%s lost no equation, deleted lists %d", obj, n))
		}
	}
	return bad
}

// resultRun applies plan to a copy of src, writing the output to a
// temporary file, with ChangedIDs, and returns the output path and
// the result.
func resultRun(t *testing.T, src, plan string) (string, *Result, error) {
	t.Helper()
	out := filepath.Join(t.TempDir(), "out.pptx")
	res, err := Run(src, []byte(plan), Options{Out: out, ChangedIDs: true})
	if err == nil && res.Saved == "" {
		out = src // a no-op writes nothing: the output reads as the input
	}
	return out, res, err
}

// changedIDs returns a ChangedIDs result's changed addresses, sorted.
func changedIDs(t *testing.T, res *Result) string {
	t.Helper()
	var ids []string
	for _, c := range res.Changed {
		var id string
		if err := json.Unmarshal(c, &id); err != nil {
			t.Fatalf("changed entry %s is not an address", c)
		}
		ids = append(ids, id)
	}
	slices.Sort(ids)
	return strings.Join(ids, " ")
}

// TestResultGroupMembers (ruling A3): changed lists every object whose
// read entry changed, a group's members included: their parent after
// group.create, their box after the group moves; an identity write
// lists nothing.
func TestResultGroupMembers(t *testing.T) {
	src := testdeck.Minimal(t)
	grouped, res, err := resultRun(t, src, `{"ops":[{"op":"group.create","at":["slide1/s2","slide1/s3"],"name":"G","as":"g"}]}`)
	if err != nil {
		t.Fatal(err)
	}
	g := res.Aliases["g"]
	if got, want := changedIDs(t, res), strings.Join(slices.Sorted(slices.Values([]string{g, "slide1/s2", "slide1/s3"})), " "); got != want {
		t.Errorf("group.create: changed %s, want %s", got, want)
	}
	if bad := resultMismatches(t, src, grouped, res); bad != nil {
		t.Errorf("group.create: %v", bad)
	}
	cases := []struct{ name, src, plan, want string }{
		{"group.create then object.move", src, `{"ops":[{"op":"group.create","at":["slide1/s2","slide1/s3"],"name":"G","as":"g"},{"op":"object.move","at":"$g","dx":10}]}`, ""},
		{"object.move of an existing group", grouped, `{"ops":[{"op":"object.move","at":"` + g + `","dx":10,"dy":5}]}`, ""},
		{"identity object.set", src, `{"ops":[{"op":"object.set","at":"slide1/s2","name":"API"}]}`, "-"},
		// Paint order: the object moved, not the ones whose z it shifted.
		{"object.reorder to the back", src, `{"ops":[{"op":"object.reorder","at":"slide1/s5","to":"back"}]}`, "slide1/s5"},
	}
	for _, c := range cases {
		out, res, err := resultRun(t, c.src, c.plan)
		if err != nil {
			t.Fatalf("%s: %v", c.name, err)
		}
		want := c.want
		switch want {
		case "":
			want = strings.Join(slices.Sorted(slices.Values([]string{g, "slide1/s2", "slide1/s3"})), " ")
		case "-":
			want = ""
		}
		if got := changedIDs(t, res); got != want {
			t.Errorf("%s: changed %s, want %s", c.name, got, want)
		}
		if bad := resultMismatches(t, c.src, out, res); bad != nil {
			t.Errorf("%s: %v", c.name, bad)
		}
	}
}

// TestResultSlideIndex (ruling A4): every slide whose index moved is
// in changed, for slide.add, slide.duplicate and slide.delete as for
// slide.reorder; with ChangedIDs each is its address only. The fixture
// has four slides.
func TestResultSlideIndex(t *testing.T) {
	src := testdeck.Slides(t)
	cases := []struct{ name, plan, changed, deleted string }{
		{"slide.add before slide1", `{"ops":[{"op":"slide.add","layout":"slideLayout1","to":"slide1","position":"before"}]}`, "slide1 slide2 slide3 slide4 slide5", ""},
		{"slide.add at the end", `{"ops":[{"op":"slide.add","layout":"slideLayout1"}]}`, "slide5", ""},
		{"slide.delete slide1", `{"ops":[{"op":"slide.delete","at":"slide1"}]}`, "slide2 slide3 slide4", "slide1"},
		{"slide.delete slide3", `{"ops":[{"op":"slide.delete","at":"slide3"}]}`, "slide4", "slide3"},
		{"slide.duplicate slide2", `{"ops":[{"op":"slide.duplicate","at":"slide2"}]}`, "slide3 slide4 slide5", ""},
		{"slide.add then its delete", `{"ops":[{"op":"slide.add","layout":"slideLayout1","to":"slide1","position":"before"},{"op":"slide.delete","at":"slide5"}]}`, "", ""},
	}
	for _, c := range cases {
		out, res, err := resultRun(t, src, c.plan)
		if err != nil {
			t.Fatalf("%s: %v", c.name, err)
		}
		if got := changedIDs(t, res); got != c.changed || strings.Join(res.Deleted, " ") != c.deleted {
			t.Errorf("%s: changed %q deleted %v, want %q and %q", c.name, got, res.Deleted, c.changed, c.deleted)
		}
		if bad := resultMismatches(t, src, out, res); bad != nil {
			t.Errorf("%s: %v", c.name, bad)
		}
	}
	// The full form lists each slide as read lists it.
	res, err := Run(src, []byte(`{"ops":[{"op":"slide.delete","at":"slide1"}]}`), Options{DryRun: true})
	if err != nil {
		t.Fatal(err)
	}
	if len(res.Changed) != 3 || !strings.HasPrefix(string(res.Changed[0]), `{"index":1,"slide":"slide2","part":"/ppt/slides/slide2.xml"`) {
		t.Errorf("full form: %s", res.Changed)
	}
}

// eq3Slide returns a slide whose text box s3 holds three equations,
// x, y and z, one paragraph each.
func eq3Slide() []byte {
	eq := func(s string) string {
		return `<a:p><a:pPr marL="0" indent="0"><a:buNone/></a:pPr><a14:m><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>` + s + `</m:t></m:r></m:oMath></a14:m></a:p>`
	}
	body := `<p:txBody><a:bodyPr/><a:lstStyle/>` + eq("x") + eq("y") + eq("z") + `</p:txBody>`
	return pptxtest.Slide(pptxtest.Shape(2, "Title"), mcShape(textBox("3", "", body), textBox("3", "", body)))
}

// TestResultEquationNumbers (ruling E1): an equation deleted after an
// earlier operation of the plan renumbered the object's equations is
// listed under the number the input gave it.
func TestResultEquationNumbers(t *testing.T) {
	src := pptxtest.Deck(t, eq3Slide())
	h := eqHTMLOf(t, src, "slide1/s3")
	paras := regexp.MustCompile(`<p[^>]*><opaque data-ref="slide1/s3/equation:([0-9])" data-kind="equation"></opaque></p>`).FindAllStringSubmatch(h, -1)
	if len(paras) != 3 {
		t.Fatalf("fixture: %d equation paragraphs in %s", len(paras), h)
	}
	// para returns equation k's paragraph as numbered n.
	para := func(k, n int) string {
		return strings.Replace(paras[k-1][0], "equation:"+strconv.Itoa(k), "equation:"+strconv.Itoa(n), 1)
	}
	set := func(html string, del ...string) string {
		op := map[string]any{"op": "text.set", "at": "slide1/s3", "html": html}
		if del != nil {
			op["delete"] = del
		}
		b, err := json.Marshal(op)
		if err != nil {
			t.Fatal(err)
		}
		return string(b)
	}
	cases := []struct{ name, plan, deleted string }{
		{"delete 1, then the new first", `{"ops":[` + set(para(2, 2)+para(3, 3), "slide1/s3/equation:1") + `,` + set(para(3, 2), "slide1/s3/equation:1") + `]}`,
			"slide1/s3/equation:1 slide1/s3/equation:2"},
		{"move 3 to the front, then delete the first", `{"ops":[` + set(para(3, 3)+para(1, 1)+para(2, 2)) + `,` + set(para(1, 2)+para(2, 3), "slide1/s3/equation:1") + `]}`,
			"slide1/s3/equation:3"},
		{"object.set html moves 3 to the front, then delete the first", `{"ops":[{"op":"object.set","at":"slide1/s3","html":` +
			strconv.Quote(strings.ReplaceAll(para(3, 3)+para(1, 1)+para(2, 2), "slide1/s3/", "")) + `},` + set(para(1, 2)+para(2, 3), "slide1/s3/equation:1") + `]}`,
			"slide1/s3/equation:3"},
		{"delete 2, then 2 (once 3)", `{"ops":[` + set(para(1, 1)+para(3, 3), "slide1/s3/equation:2") + `,` + set(para(1, 1), "slide1/s3/equation:2") + `]}`,
			"slide1/s3/equation:2 slide1/s3/equation:3"},
	}
	for _, c := range cases {
		out, res, err := resultRun(t, src, c.plan)
		if err != nil {
			t.Fatalf("%s: %v", c.name, err)
		}
		if got := strings.Join(res.Deleted, " "); got != c.deleted {
			t.Errorf("%s: deleted %q, want %q", c.name, got, c.deleted)
		}
		if bad := resultMismatches(t, src, out, res); bad != nil {
			t.Errorf("%s: %v", c.name, bad)
		}
	}
}

// resultSweepPlans returns the plans the corpus sweep applies to a
// deck: on its first slide with two top-level objects that can be
// grouped, group.create of the first two, the same then object.move of
// the group, and object.set of the first's own name; object.move of the
// first group of that slide; slide.add before the first slide and at
// the end, slide.delete and slide.duplicate of the first slide; and on
// the first object with two equations, text.set deleting the first
// and then the new first.
func resultSweepPlans(t *testing.T, path string) map[string]string {
	t.Helper()
	p, err := opc.Open(path)
	if err != nil {
		return nil
	}
	defer p.Close()
	d, err := model.OpenDeck(p)
	if err != nil || len(d.Slides) == 0 {
		return nil
	}
	plans := map[string]string{}
	first := model.ShortName(d.Slides[0])
	if lays, _ := d.Layouts(); len(lays) > 0 {
		lay := model.ShortName(lays[0].Part)
		plans["slide.add before"] = `{"ops":[{"op":"slide.add","layout":"` + lay + `","to":"` + first + `","position":"before"}]}`
		plans["slide.add end"] = `{"ops":[{"op":"slide.add","layout":"` + lay + `"}]}`
	}
	if len(d.Slides) > 1 {
		plans["slide.delete"] = `{"ops":[{"op":"slide.delete","at":"` + first + `"}]}`
	}
	plans["slide.duplicate"] = `{"ops":[{"op":"slide.duplicate","at":"` + first + `"}]}`
	for _, part := range d.Slides {
		s, err := d.ReadSlide(part)
		if err != nil {
			continue
		}
		name := model.ShortName(part)
		var top []*model.Object
		for _, o := range s.Objects {
			if o.Parent == "" && o.Kind != model.Other {
				top = append(top, o)
			}
		}
		if _, ok := plans["group.create"]; !ok && len(top) >= 2 {
			at := `["` + name + "/" + top[0].ID + `","` + name + "/" + top[1].ID + `"]`
			plans["group.create"] = `{"ops":[{"op":"group.create","at":` + at + `,"name":"G","as":"g"}]}`
			plans["group.create+move"] = `{"ops":[{"op":"group.create","at":` + at + `,"name":"G","as":"g"},{"op":"object.move","at":"$g","dx":10,"dy":-5}]}`
			if top[0].Name != "" {
				nm, _ := json.Marshal(top[0].Name)
				plans["identity object.set"] = `{"ops":[{"op":"object.set","at":"` + name + "/" + top[0].ID + `","name":` + string(nm) + `}]}`
			}
		}
		for _, o := range s.Objects {
			if _, ok := plans["object.move group"]; !ok && o.Kind == model.Group {
				plans["object.move group"] = `{"ops":[{"op":"object.move","at":"` + name + "/" + o.ID + `","dx":7,"dy":3}]}`
			}
			if _, ok := plans["equations"]; !ok && o.Text != nil && len(reEquationRef.FindAllStringIndex(o.Text.HTML, -1)) >= 2 {
				if plan := eqSweepPlan(name+"/"+o.ID, o.Text.HTML); plan != "" {
					plans["equations"] = plan
				}
			}
		}
	}
	return plans
}

// reEqPlaceholder finds an equation placeholder and its number.
var reEqPlaceholder = regexp.MustCompile(`<opaque data-ref="([^"]*)/equation:([0-9]+)" data-kind="equation"></opaque>`)

// eqSweepPlan returns a plan of two text.set operations on the object
// at addr, whose read html is h: the first deletes equation 1, the
// second the equation then numbered 1 (the input's 2). It returns ""
// when h's placeholders are not numbered 1, 2, ... in order.
func eqSweepPlan(addr, h string) string {
	ms := reEqPlaceholder.FindAllStringSubmatch(h, -1)
	for i, m := range ms {
		if m[1] != addr || m[2] != strconv.Itoa(i+1) {
			return ""
		}
	}
	// drop leaves out the first placeholder; with renumber it numbers the
	// rest from 1, as read shows them once the first is gone.
	drop := func(h string, renumber bool) string {
		k := -1
		return reEqPlaceholder.ReplaceAllStringFunc(h, func(m string) string {
			k++
			if k == 0 {
				return ""
			}
			if !renumber {
				return m
			}
			return `<opaque data-ref="` + addr + `/equation:` + strconv.Itoa(k) + `" data-kind="equation"></opaque>`
		})
	}
	h1 := drop(h, false)
	op := func(html string) string {
		b, _ := json.Marshal(map[string]any{"op": "text.set", "at": addr, "html": html, "delete": []string{addr + "/equation:1"}})
		return string(b)
	}
	return `{"ops":[` + op(h1) + `,` + op(drop(drop(h, true), false)) + `]}`
}

// resultSweepDecks are corpus decks the sweep always includes: the
// ones the hunt named (group members, equations).
var resultSweepDecks = []string{
	"repos/open-xml-powertools/TestFiles/Presentation.pptx",
	"repos/pandoc/test/pptx-reader/equations.pptx",
}

// resultSweepCounts are one deck's tallies in the sweep.
type resultSweepCounts struct {
	applied, refused, mismatched int
	byPlan                       map[string]int
}

// TestResultMatchesReadCorpus (rulings R1, A3, A4, E1): on a sample of
// 30 corpus decks (every 1/30th of the PowerPoint-native list, and the
// decks the hunt named), every plan of resultSweepPlans that applies
// reports changed and deleted exactly as read tells input from output.
func TestResultMatchesReadCorpus(t *testing.T) {
	native := testdeck.Native(t)
	root := os.Getenv("PPTX_CORPUS")
	var paths []string
	for i := 0; i < len(native) && len(paths) < 30-len(resultSweepDecks); i += max(1, len(native)/(30-len(resultSweepDecks))) {
		paths = append(paths, native[i])
	}
	for _, d := range resultSweepDecks {
		p := filepath.Join(root, filepath.FromSlash(d))
		if _, err := os.Stat(p); err != nil {
			t.Fatalf("named corpus deck: %v", err)
		}
		paths = append(paths, p)
	}
	files := corpustest.Files(paths, root)
	results := corpustest.Run(t, files, func(t *testing.T, f corpustest.File, c *resultSweepCounts) {
		plans := resultSweepPlans(t, f.Path)
		for _, k := range slices.Sorted(maps.Keys(plans)) {
			out, res, err := resultRun(t, f.Path, plans[k])
			if err != nil {
				t.Logf("%s refused: %v", k, err)
				c.refused++
				continue
			}
			c.applied++
			if bad := resultMismatches(t, f.Path, out, res); bad != nil {
				c.mismatched++
				if c.byPlan == nil {
					c.byPlan = map[string]int{}
				}
				c.byPlan[k]++
				t.Errorf("%s: %s", k, strings.Join(bad, "; "))
			}
		}
	})
	var tot resultSweepCounts
	tot.byPlan = map[string]int{}
	for _, r := range results {
		tot.applied += r.Value.applied
		tot.refused += r.Value.refused
		tot.mismatched += r.Value.mismatched
		for k, v := range r.Value.byPlan {
			tot.byPlan[k] += v
		}
	}
	t.Logf("%d decks: %d plans applied, %d refused, %d with a mismatch; mismatches by plan %v", len(paths), tot.applied, tot.refused, tot.mismatched, tot.byPlan)
	if tot.applied == 0 && !corpustest.Sharded() {
		t.Error("no plan applied")
	}
}
