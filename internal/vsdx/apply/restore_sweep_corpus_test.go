package apply

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"maps"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/read"
)

// sweepFamilies are the property families of the restore sweep, in
// the order they are tallied.
var sweepFamilies = []string{
	"fill", "fill none", "line", "line none", "shadow", "text_block",
	"box", "rot", "flip_h", "flip_v", "text", "group",
}

// sweepKnown are the sweep plans after which read shows what it showed
// for the input and that still write a part, by "<family>
// <corpus-relative file> <object>", each with why: a byte difference
// the rulings leave. A plan like that which is not listed fails the
// sweep, and so does a listed one that no longer writes (the list
// only shrinks). A plan after which read shows something else is not a
// restore (ruling A5): read did not show a value the plan could send
// back, so it is counted and logged with its first difference, not
// failed.
var sweepKnown = map[string]string{
	"box repos/apache-poi/test-data/diagram/60489.vsdx page0/s13": sweepGlueDrift,
	"box repos/apache-poi/test-data/diagram/60489.vsdx page0/s14": sweepGlueDrift,
	"box repos/apache-tika/tika-parsers/tika-parsers-standard/tika-parsers-standard-modules/tika-parser-microsoft-module/src/test/resources/test-documents/testVISIO_60489.vsdx page0/s13": sweepGlueDrift,
	"box repos/apache-tika/tika-parsers/tika-parsers-standard/tika-parsers-standard-modules/tika-parser-microsoft-module/src/test/resources/test-documents/testVISIO_60489.vsdx page0/s14": sweepGlueDrift,
	"line repos/apache-poi/test-data/diagram/60973.vsdx page4/s794":      sweepThemedLine,
	"line repos/apache-poi/test-data/diagram/60973.vsdx page7/s137":      sweepThemedLine,
	"line none repos/apache-poi/test-data/diagram/60973.vsdx page4/s794": sweepThemedLine,
	"line none repos/apache-poi/test-data/diagram/60973.vsdx page7/s137": sweepThemedLine,
}

// sweepPreexisting are the failures the sweep's plans meet that the
// tool had before T14, by "<file base name>: <error>", each with why;
// they count as refusals under their reason. Fix them and take the row
// out.
var sweepPreexisting = map[string]string{
	"60973.vsdx: internal ops[0]: group.create: vsdx edit: shape ID space exhausted": "internal: a page holds a shape with ID 4294967295, so group.create has no ID for the group; it should refuse with a contract code (designer to rule which)",
}

// sweepGlueDrift and sweepThemedLine are the reasons sweepKnown gives.
const (
	sweepGlueDrift  = "a connector glued to the shape follows it out and back (followGlue): its route geometry (values with no formula) and its GUARD(EndX-BeginX) width come back in other digits, which read rounds away, and its stale-connector hazard sets RecalcDocument"
	sweepThemedLine = "read shows no weight or colour for this line (its colour is a THEMEGUARD formula), so the plan cannot send back what the first op replaced"
)

// sweepCounts are one drawing's restore sweep tally per family: plans
// tried, refused by the first op (an operation the object does not
// take), and those that wrote a part after the restore.
type sweepCounts struct {
	tried, refused, wrote, notRestore map[string]int
	// reasons counts refusals by family and refusalKind.
	reasons map[string]int
	// writers are the keys of the plans that wrote though read shows
	// what it showed, with why; others those after which read differs.
	writers, others map[string]string
}

// TestRestoreSweepCorpus is the corpus sweep of rulings A5, D7, D8 and
// D9 (R2: net nothing writes nothing): on every readable page of every
// VSDX_CORPUS drawing, for each object and each property family read
// shows for it, one plan sets another value and then sends back the
// value read showed; and for each pair of consecutive top-level shapes,
// one plan groups and ungroups them. A plan after which read shows what
// it showed and that writes a part fails the test unless sweepKnown
// lists it with why; one after which read differs is not a restore and
// is counted and logged; a plan refused by its first op is counted, not
// failed. Visio is not available: that
// Visio opens the outputs is not checked here. It skips unless
// VSDX_CORPUS is set: it applies some 8,000 plans (about six minutes).
func TestRestoreSweepCorpus(t *testing.T) {
	dir := corpusDir()
	if dir == "" || os.Getenv("VSDX_CORPUS") == "" {
		t.Skip("no vsdx corpus (set VSDX_CORPUS)")
	}
	files := corpustest.Files(corpusDrawings(dir), dir)
	if len(corpustest.Shard(t, files)) == 0 {
		t.Skip("no corpus drawings in this CORPUS_SHARD")
	}
	res := corpustest.Run(t, files, func(t *testing.T, f corpustest.File, r *sweepCounts) {
		r.tried, r.refused, r.wrote, r.notRestore = map[string]int{}, map[string]int{}, map[string]int{}, map[string]int{}
		r.writers, r.others = map[string]string{}, map[string]string{}
		r.reasons = map[string]int{}
		input, err := os.ReadFile(f.Path)
		if err != nil {
			t.Fatal(err)
		}
		sum, err := read.Document(input, "BASE")
		if err != nil {
			return
		}
		for _, pe := range sum.Pages {
			page, err := read.Page(input, "BASE", pe.ID, read.Options{})
			if err != nil {
				continue
			}
			for _, p := range sweepPlans(t, page) {
				r.tried[p.family]++
				key := p.family + " " + f.Name + " " + p.object
				why, refused, same := sweepRun(t, f.Path, input, pe.ID, p.plan)
				switch {
				case refused:
					r.refused[p.family]++
					r.reasons[p.family+": "+why]++
				case why != "" && same:
					r.wrote[p.family]++
					r.writers[key] = why
				case why != "":
					r.notRestore[p.family]++
					r.others[key] = why
				}
			}
		}
	})
	tried, refused, wrote, notRestore, reasons := map[string]int{}, map[string]int{}, map[string]int{}, map[string]int{}, map[string]int{}
	writers, others := map[string]string{}, map[string]string{}
	for _, x := range res {
		for k, v := range x.Value.tried {
			tried[k] += v
		}
		for k, v := range x.Value.refused {
			refused[k] += v
		}
		for k, v := range x.Value.reasons {
			reasons[k] += v
		}
		for k, v := range x.Value.wrote {
			wrote[k] += v
		}
		for k, v := range x.Value.notRestore {
			notRestore[k] += v
		}
		maps.Copy(writers, x.Value.writers)
		maps.Copy(others, x.Value.others)
	}
	for _, fam := range sweepFamilies {
		t.Logf("%-10s tried %4d refused %4d wrote %4d not a restore %4d", fam, tried[fam], refused[fam], wrote[fam], notRestore[fam])
	}
	for _, k := range slices.Sorted(maps.Keys(others)) {
		t.Logf("not a restore: %s: %s", k, others[k])
	}
	for _, k := range slices.Sorted(maps.Keys(reasons)) {
		t.Logf("refused %4d %s", reasons[k], k)
	}
	for _, k := range slices.Sorted(maps.Keys(writers)) {
		if _, ok := sweepKnown[k]; ok {
			t.Logf("known: %s: %s (%s)", k, sweepKnown[k], writers[k])
			continue
		}
		t.Errorf("wrote: %s: %s", k, writers[k])
	}
	if corpustest.Sharded() {
		return
	}
	for k := range sweepKnown {
		if _, ok := writers[k]; !ok {
			t.Errorf("sweepKnown lists %s, which no longer writes: remove it", k)
		}
	}
}

// sweepPlan is one plan of the restore sweep: its family, the object
// it edits (the first, for a group), and its JSON text.
type sweepPlan struct {
	family, object, plan string
}

// sweepPlans returns the sweep plans of one page read (read.Page's
// JSON): per object, one per family read shows a value for (rot and
// the flips always, their absence being 0 and false), and per pair
// of consecutive top-level shapes, a group made and ungrouped.
func sweepPlans(t *testing.T, page []byte) []sweepPlan {
	t.Helper()
	var pg struct {
		Objects []map[string]json.RawMessage `json:"objects"`
	}
	if err := json.Unmarshal(page, &pg); err != nil {
		t.Fatalf("page json: %v", err)
	}
	var out []sweepPlan
	var top []string
	for _, o := range pg.Objects {
		var id, kind string
		if json.Unmarshal(o["id"], &id) != nil || json.Unmarshal(o["kind"], &kind) != nil {
			continue
		}
		set := func(family, field, alt, back string) {
			at := strconv.Quote(id)
			out = append(out, sweepPlan{family: family, object: id, plan: `{"ops":[` +
				`{"op":"object.set","at":` + at + `,"` + field + `":` + alt + `},` +
				`{"op":"object.set","at":` + at + `,"` + field + `":` + back + `}]}`})
		}
		if _, nested := o["parent"]; !nested && kind != "connector" {
			top = append(top, id)
		}
		if v, ok := o["fill"]; ok {
			alt := `{"hex":"#123456"}`
			if string(v) == alt {
				alt = `{"hex":"#654321"}`
			}
			set("fill", "fill", alt, string(v))
			if string(v) == `"none"` {
				set("fill none", "fill", `{"hex":"#123456"}`, string(v))
			} else {
				set("fill none", "fill", `"none"`, string(v))
			}
		}
		if v, ok := o["line"]; ok {
			if string(v) == `"none"` {
				set("line", "line", `{"w":2,"color":"#123456"}`, string(v))
				set("line none", "line", `{"w":2,"color":"#123456","dash":"3"}`, string(v))
			} else {
				set("line", "line", sweepLineAlt(v), string(v))
				set("line none", "line", `"none"`, string(v))
			}
		}
		if v, ok := o["shadow"]; ok {
			if string(v) == `"none"` {
				set("shadow", "shadow", `{"color":"#123456"}`, string(v))
			} else {
				set("shadow", "shadow", `"none"`, string(v))
			}
		} else if kind != "connector" {
			set("shadow", "shadow", `{"color":"#123456"}`, `"none"`)
		}
		if v, ok := o["text_block"]; ok {
			if alt, ok := sweepTextBlockAlt(v); ok {
				set("text_block", "text_block", alt, string(v))
			}
		}
		if v, ok := o["box"]; ok && kind != "connector" {
			var b [4]float64
			if json.Unmarshal(v, &b) == nil {
				alt := fmt.Sprintf("[%s,%s,%s,%s]", num(b[0]+10), num(b[1]+10), num(b[2]+5), num(b[3]+5))
				set("box", "box", alt, string(v))
			}
			rot := "0"
			if r, ok := o["rot"]; ok {
				rot = string(r)
			}
			alt := "30"
			if rot == "30" {
				alt = "60"
			}
			set("rot", "rot", alt, rot)
			for _, fl := range []string{"flip_h", "flip_v"} {
				cur := "false"
				if v, ok := o[fl]; ok {
					cur = string(v)
				}
				alt := "true"
				if cur == "true" {
					alt = "false"
				}
				set(fl, fl, alt, cur)
			}
		}
		if v, ok := o["html"]; ok {
			at := strconv.Quote(id)
			out = append(out, sweepPlan{family: "text", object: id, plan: `{"ops":[` +
				`{"op":"text.set","at":` + at + `,"html":"<p>sweep</p>"},` +
				`{"op":"text.set","at":` + at + `,"html":` + string(v) + `}]}`})
		}
	}
	for i := 0; i+1 < len(top); i++ {
		out = append(out, sweepPlan{family: "group", object: top[i], plan: `{"ops":[` +
			`{"op":"group.create","at":[` + strconv.Quote(top[i]) + `,` + strconv.Quote(top[i+1]) + `],"as":"g"},` +
			`{"op":"group.ungroup","at":"$g"}]}`})
	}
	return out
}

// num formats f for a plan.
func num(f float64) string { return strconv.FormatFloat(f, 'f', -1, 64) }

// sweepLineAlt returns a line value other than the object line v (read's
// JSON), with the members v shows: a heavier weight, another colour and
// another dash.
func sweepLineAlt(v json.RawMessage) string {
	var l map[string]json.RawMessage
	if json.Unmarshal(v, &l) != nil {
		return `{"w":2,"color":"#123456"}`
	}
	var parts []string
	if w, ok := l["w"]; ok {
		var f float64
		if json.Unmarshal(w, &f) == nil {
			parts = append(parts, `"w":`+num(f+1))
		}
	}
	if _, ok := l["color"]; ok {
		parts = append(parts, `"color":"#123456"`)
	}
	if d, ok := l["dash"]; ok {
		dash := `"3"`
		if string(d) == dash {
			dash = `"2"`
		}
		parts = append(parts, `"dash":`+dash)
	}
	if len(parts) == 0 {
		parts = append(parts, `"color":"#123456"`)
	}
	return "{" + strings.Join(parts, ",") + "}"
}

// sweepTextBlockAlt returns a text_block value other than v (read's
// JSON) with the members v shows: another valign, margins of 9,
// another background, and a box moved by 10 points; false when v shows
// none of them.
func sweepTextBlockAlt(v json.RawMessage) (string, bool) {
	var tb map[string]json.RawMessage
	if json.Unmarshal(v, &tb) != nil {
		return "", false
	}
	var parts []string
	if va, ok := tb["valign"]; ok {
		alt := `"top"`
		if string(va) == alt {
			alt = `"bottom"`
		}
		parts = append(parts, `"valign":`+alt)
	}
	if _, ok := tb["margins"]; ok {
		parts = append(parts, `"margins":9`)
	}
	if bg, ok := tb["background"]; ok {
		alt := `"#123456"`
		if string(bg) == `{"hex":"#123456"}` {
			alt = `"#654321"`
		}
		parts = append(parts, `"background":`+alt)
	}
	if bx, ok := tb["box"]; ok {
		var b [4]float64
		if json.Unmarshal(bx, &b) == nil {
			parts = append(parts, fmt.Sprintf(`"box":[%s,%s,%s,%s]`, num(b[0]+10), num(b[1]+10), num(b[2]), num(b[3])))
		}
	}
	if len(parts) == 0 {
		return "", false
	}
	return "{" + strings.Join(parts, ",") + "}", true
}

// sweepRun applies plan to the drawing at src and returns why it wrote
// ("" when it wrote nothing; the refusal's code and kind when refused):
// the parts and the first byte difference of the first. same is true
// when read of page shows what it showed for the input (nothing written
// counts as same). refused is true when an op refused
// (operation_failed, invalid_operation, not_found, unreadable_target,
// or an invalid_output whose finding the input has); any other error
// fails the test.
func sweepRun(t *testing.T, src string, input []byte, page, plan string) (why string, refused, same bool) {
	t.Helper()
	p, errs := ops.ParsePlan([]byte(plan))
	if len(errs) != 0 {
		return "plan: " + errs.Error(), true, false
	}
	out := filepath.Join(t.TempDir(), "out"+filepath.Ext(src))
	res, err := Run(src, p, Options{Out: out})
	if err != nil {
		var ce *cli.Error
		var es cli.Errors
		switch {
		case errors.As(err, &ce) && sweepRefusal(ce.Code):
			return ce.Code + " " + sweepAddr.ReplaceAllString(refusalKind(ce.Message), "X"), true, false
		case errors.As(err, &es) && len(es) > 0 && sweepRefusal(es[0].Code):
			return es[0].Code + " " + sweepAddr.ReplaceAllString(refusalKind(es[0].Message), "X"), true, false
		}
		if why, ok := sweepPreexisting[filepath.Base(src)+": "+err.Error()]; ok {
			return "pre-existing " + why, true, false
		}
		t.Errorf("%s: %v", plan, err)
		return "", true, false
	}
	if len(res.Parts) == 0 {
		return "", false, true
	}
	output, err := os.ReadFile(out)
	if err != nil {
		t.Errorf("%s: %v", plan, err)
		return "", true, false
	}
	before, err1 := read.Page(input, "BASE", page, read.Options{})
	after, err2 := read.Page(output, "BASE", page, read.Options{})
	same = err1 == nil && err2 == nil && bytes.Equal(before, after)
	return fmt.Sprintf("%v: %s", res.Parts, sweepDiff(input, output, res.Parts[0])), false, same
}

// sweepAddr matches a shape or master address in a refusal message.
var sweepAddr = regexp.MustCompile(`(page|master)\d+(/s\d+(~\d+)?)?`)

// sweepRefusal reports whether code is a refusal the sweep counts
// rather than fails.
func sweepRefusal(code string) bool {
	switch code {
	case cli.CodeOperationFailed, cli.CodeInvalidOperation, cli.CodeNotFound, cli.CodeUnreadableTarget, cli.CodeInvalidOutput:
		return true
	}
	return false
}

// sweepDiff returns the first byte difference of part between the
// drawings a and b, as the input's and the output's text around it.
func sweepDiff(a, b []byte, part string) string {
	pa, pb := sweepPart(a, part), sweepPart(b, part)
	i := 0
	for i < len(pa) && i < len(pb) && pa[i] == pb[i] {
		i++
	}
	from := max(0, i-60)
	clip := func(s []byte) string {
		return string(s[min(from, len(s)):min(i+80, len(s))])
	}
	return fmt.Sprintf("at %d: in %q out %q", i, clip(pa), clip(pb))
}

// sweepPart returns the bytes of part in the drawing data, nil when
// it has none.
func sweepPart(data []byte, part string) []byte {
	pkg, err := opc.OpenBytes(data, opc.DefaultLimits())
	if err != nil {
		return nil
	}
	defer pkg.Close()
	pt, err := pkg.Part(part)
	if err != nil {
		return nil
	}
	b, err := pt.Bytes()
	if err != nil {
		return nil
	}
	return b
}
