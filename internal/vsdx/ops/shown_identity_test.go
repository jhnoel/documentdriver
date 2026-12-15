package ops_test

import (
	"bytes"
	"encoding/json"
	"os"
	"path/filepath"
	"strconv"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/vsdx/apply"
	"github.com/jhnoel/documentdriver/internal/vsdx/read"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// awkwardDrawing returns v1-minimal with page0 sized A4 and two
// added objects whose lengths fall between read's 0.01 pt steps:
// $r a rect with a box, line weight, shadow offset and text block
// box and margins, and $c a free connector, all written in inches
// with many digits.
func awkwardDrawing(t *testing.T) string {
	t.Helper()
	src := vsdxtest.Fixture(t, "v1-minimal")
	out := filepath.Join(t.TempDir(), "awkward.vsdx")
	p := parsePlan(t, `{"units":"in","ops":[
		{"op":"page.set","at":"page0","size":[8.26771653543307,11.69291338582677]},
		{"op":"object.add","at":"page0","as":"r","geom":"rect","box":[1.23456789,2.34567891,1.45678912,0.56789123],
		 "line":{"w":0.0123456789},"shadow":{"color":"#336699","transparency":0,"offset":[0.0234567891,0.0345678912]},
		 "text_block":{"box":[1.3456789,2.4567891,1.1234567,0.4567891],"margins":[0.0111111111,0.0222222222,0.0333333333,0.0444444444]}},
		{"op":"object.add","at":"page0","as":"c","kind":"connector","from":[0.5432198765,0.6543219876],"to":[3.7654321987,4.8765432198]}]}`)
	if _, err := apply.Run(src, p, apply.Options{Out: out}); err != nil {
		t.Fatalf("build the awkward drawing: %v", err)
	}
	return out
}

// shownPage reads page0 of path as read --page shows it in units,
// decoded to generic JSON with numbers kept as read printed them.
func shownPage(t *testing.T, path, units string) map[string]any {
	t.Helper()
	b, err := os.ReadFile(path)
	if err != nil {
		t.Fatalf("read %s: %v", path, err)
	}
	raw, err := read.Page(b, "base", "page0", read.Options{Units: units})
	if err != nil {
		t.Fatalf("read.Page: %v", err)
	}
	dec := json.NewDecoder(bytes.NewReader(raw))
	dec.UseNumber()
	var page map[string]any
	if err := dec.Decode(&page); err != nil {
		t.Fatalf("decode page: %v", err)
	}
	return page
}

// shownRow is one identity row: a field family and the op that
// sends read's value for it back (or a nudged value).
type shownRow struct {
	family string
	op     map[string]any
}

// shownRows returns, for page0 of page as read shows it, one
// page.set size row and one object.set row per length family of
// each added object: box, line.w, shadow.offset, text_block.box,
// text_block.margins, from and to. nudge, when not nil, changes the
// first number of each value it is given.
func shownRows(t *testing.T, page map[string]any, nudge func(json.Number) json.Number) []shownRow {
	t.Helper()
	first := func(v any) any {
		if nudge == nil {
			return v
		}
		list, ok := v.([]any)
		if !ok || len(list) == 0 {
			t.Fatalf("value %v is not a list of numbers", v)
		}
		out := append([]any(nil), list...)
		out[0] = nudge(list[0].(json.Number))
		return out
	}
	rows := []shownRow{{family: "page.size", op: map[string]any{"op": "page.set", "at": "page0", "size": first(page["size"])}}}
	objects, _ := page["objects"].([]any)
	for _, o := range objects {
		obj := o.(map[string]any)
		id := obj["id"].(string)
		if id == "page0/s1" {
			continue
		}
		set := func(family string, field string, v any) {
			rows = append(rows, shownRow{family: family, op: map[string]any{"op": "object.set", "at": id, field: v}})
		}
		if v, ok := obj["box"]; ok && obj["kind"] != "connector" {
			set("box", "box", first(v))
		}
		for _, end := range []string{"from", "to"} {
			if v, ok := obj[end]; ok {
				set(end, end, first(v))
			}
		}
		if line, ok := obj["line"].(map[string]any); ok {
			if w, ok := line["w"]; ok {
				v := w
				if nudge != nil {
					v = nudge(w.(json.Number))
				}
				set("line.w", "line", map[string]any{"w": v})
			}
		}
		if sh, ok := obj["shadow"].(map[string]any); ok {
			if off, ok := sh["offset"]; ok {
				set("shadow.offset", "shadow", map[string]any{"offset": first(off)})
			}
		}
		if tb, ok := obj["text_block"].(map[string]any); ok {
			if box, ok := tb["box"]; ok {
				set("text_block.box", "text_block", map[string]any{"box": first(box)})
			}
			if m, ok := tb["margins"]; ok {
				set("text_block.margins", "text_block", map[string]any{"margins": first(m)})
			}
		}
	}
	return rows
}

// dryParts applies op alone to path as a dry run in units and
// returns the parts it would change.
func dryParts(t *testing.T, path, units string, op map[string]any) []string {
	t.Helper()
	planJSON := map[string]any{"ops": []any{op}}
	if units != "pt" {
		planJSON["units"] = units
	}
	text, err := cli.Marshal(planJSON)
	if err != nil {
		t.Fatalf("marshal plan: %v", err)
	}
	res, err := apply.Run(path, parsePlan(t, string(text)), apply.Options{DryRun: true})
	if err != nil {
		t.Fatalf("apply %s: %v", text, err)
	}
	return res.Parts
}

// wantFamilies are the length families every identity table must
// cover, so a row that goes missing fails rather than passes.
var wantFamilies = []string{"page.size", "box", "from", "to", "line.w", "shadow.offset", "text_block.box", "text_block.margins"}

// checkFamilies fails unless rows cover every family of wantFamilies.
func checkFamilies(t *testing.T, rows []shownRow) {
	t.Helper()
	seen := map[string]bool{}
	for _, r := range rows {
		seen[r.family] = true
	}
	for _, f := range wantFamilies {
		if !seen[f] {
			t.Errorf("no %s row on the awkward drawing", f)
		}
	}
}

// TestShownValueIdentity checks the contract's identity rule on
// every vsdx length family, in pt and in --units in: read's own
// value sent back (page.set size, object.set box, from, to, line w,
// shadow offset, text_block box and margins) writes nothing, on a
// drawing whose stored lengths fall between read's 0.01 pt steps
// (page0 is A4: read shows 595.28 x 841.89 pt).
func TestShownValueIdentity(t *testing.T) {
	path := awkwardDrawing(t)
	for _, units := range []string{"pt", "in"} {
		t.Run(units, func(t *testing.T) {
			rows := shownRows(t, shownPage(t, path, units), nil)
			checkFamilies(t, rows)
			for _, r := range rows {
				if parts := dryParts(t, path, units, r.op); len(parts) != 0 {
					t.Errorf("%s: read's value %v sent back wrote %v, want nothing", r.family, r.op, parts)
				}
			}
		})
	}
}

// TestShownValueDifferentWrites checks the other half of the rule:
// a value that differs from what read shows is written. In pt a
// value 0.01 pt (one step of read's form) away writes; in inches,
// where read shows every digit, a value 1e-6 in away writes, though
// it rounds to the same 0.01 pt.
func TestShownValueDifferentWrites(t *testing.T) {
	path := awkwardDrawing(t)
	for _, tc := range []struct {
		units string
		step  float64
	}{{"pt", 0.01}, {"in", 1e-6}} {
		t.Run(tc.units, func(t *testing.T) {
			nudge := func(n json.Number) json.Number {
				f, err := n.Float64()
				if err != nil {
					t.Fatalf("number %q: %v", n, err)
				}
				return json.Number(strconv.FormatFloat(f+tc.step, 'f', -1, 64))
			}
			rows := shownRows(t, shownPage(t, path, tc.units), nudge)
			checkFamilies(t, rows)
			for _, r := range rows {
				if parts := dryParts(t, path, tc.units, r.op); len(parts) == 0 {
					t.Errorf("%s: value %v differs from read's and wrote nothing", r.family, r.op)
				}
			}
		})
	}
}

// TestPageSizeIdentityKeepsPrint checks read's size sent back alone
// on V17 page2 "Wide-inherited" (11 x 8.5 in, landscape, print
// orientation portrait from the style: they disagree), in pt and in
// inches: it writes nothing, not even PrintPageOrientation. A
// changed size still stores the print orientation of its shape.
func TestPageSizeIdentityKeepsPrint(t *testing.T) {
	src := vsdxtest.Fixture(t, "v17-orientation")
	for _, tc := range []struct {
		units string
		size  []any
	}{{"pt", []any{json.Number("792"), json.Number("612")}}, {"in", []any{json.Number("11"), json.Number("8.5")}}} {
		if parts := dryParts(t, src, tc.units, map[string]any{"op": "page.set", "at": "page2", "size": tc.size}); len(parts) != 0 {
			t.Errorf("%s: read's size sent back wrote %v, want nothing", tc.units, parts)
		}
	}
	if parts := dryParts(t, src, "pt", map[string]any{"op": "page.set", "at": "page2", "size": []any{json.Number("828"), json.Number("612")}}); len(parts) == 0 {
		t.Error("a wider size wrote nothing")
	}
}
