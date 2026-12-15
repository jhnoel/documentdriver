package apply

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"maps"
	"math/rand/v2"
	"os"
	"slices"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/vsdx/ops"
	"github.com/jhnoel/documentdriver/internal/vsdx/read"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// readBackFields are the object.set fields read can show, in the
// order the contract lists them. image is not among them: read shows
// a picture's media address, not a file to send.
var readBackFields = []string{
	"box", "rot", "flip_h", "flip_v", "name", "fill", "line", "shadow",
	"text_block", "hyperlinks", "layers", "crop",
	"from", "to", "from_glue", "to_glue",
}

// readBackPlan is one object.set built from read's own output: the
// object, the field it sends ("all" for every field at once) and
// the plan text.
type readBackPlan struct {
	at, field, units string
	text             []byte
}

// readBackObject is one object as read --page --detail full shows
// it: its page's part, its address and the object.set fields it
// shows, in readBackFields order, each the JSON value exactly as read
// printed it. Glue in read's read-only forms (#12, s12@Cell) is left
// out.
type readBackObject struct {
	part, at string
	shown    []string
	fields   map[string]json.RawMessage
}

// readBackObjects returns every object of every readable page of the
// drawing at path as read shows it in units ("pt" or "in").
func readBackObjects(path, units string) ([]readBackObject, error) {
	input, err := os.ReadFile(path)
	if err != nil {
		return nil, err
	}
	sum, err := read.Document(input, "BASE")
	if err != nil {
		return nil, fmt.Errorf("read: %w", err)
	}
	pages, err := lawPages(path)
	if err != nil {
		return nil, err
	}
	parts := map[string]string{}
	for _, lp := range pages {
		parts[lp.page.ID] = lp.part
	}
	var out []readBackObject
	for _, pg := range sum.Pages {
		data, err := read.Page(input, "BASE", pg.ID, read.Options{Detail: "full", Units: units})
		if err != nil {
			continue
		}
		var page struct {
			Objects []map[string]json.RawMessage `json:"objects"`
		}
		if err := json.Unmarshal(data, &page); err != nil {
			return nil, fmt.Errorf("read %s: %w", pg.ID, err)
		}
		for _, o := range page.Objects {
			obj := readBackObject{part: parts[pg.ID], fields: map[string]json.RawMessage{}}
			if err := json.Unmarshal(o["id"], &obj.at); err != nil {
				return nil, fmt.Errorf("read %s: object id: %w", pg.ID, err)
			}
			for _, f := range readBackFields {
				v, ok := o[f]
				if !ok {
					continue
				}
				if f == "from_glue" || f == "to_glue" {
					var g string
					if json.Unmarshal(v, &g) == nil && (strings.HasPrefix(g, "#") || strings.Contains(g, "@")) {
						continue
					}
				}
				obj.shown = append(obj.shown, f)
				obj.fields[f] = v
			}
			out = append(out, obj)
		}
	}
	return out, nil
}

// readBackText returns the plan text of one object.set on at in units
// with fields (field name to JSON value) in the order names gives.
func readBackText(units, at string, names []string, fields map[string]json.RawMessage) []byte {
	var b bytes.Buffer
	b.WriteString(`{"units":` + strconv.Quote(units) + `,"ops":[{"op":"object.set","at":` + strconv.Quote(at))
	for _, f := range names {
		b.WriteString(`,"` + f + `":`)
		b.Write(fields[f])
	}
	b.WriteString(`}]}`)
	return b.Bytes()
}

// readBackPlans returns, for every object of the drawing at path as
// read shows it in units, one object.set per field read shows and,
// when it shows more than one, one with them all.
func readBackPlans(t *testing.T, path, units string) []readBackPlan {
	t.Helper()
	objs, err := readBackObjects(path, units)
	if err != nil {
		t.Fatal(err)
	}
	var out []readBackPlan
	for _, o := range objs {
		for _, f := range o.shown {
			out = append(out, readBackPlan{at: o.at, field: f, units: units, text: readBackText(units, o.at, []string{f}, o.fields)})
		}
		if len(o.shown) > 1 {
			out = append(out, readBackPlan{at: o.at, field: "all", units: units, text: readBackText(units, o.at, o.shown, o.fields)})
		}
	}
	return out
}

// readBackOutcome applies p to the drawing at path as a dry run and
// returns "noop" (nothing written), "written" (with the parts), or
// "refused-target" for a documented refusal of the object itself
// (operation_failed at ops[0].at: a container, a Foreign shape);
// anything else (a refusal at a field, another code) is "refused"
// with the error.
func readBackOutcome(t *testing.T, path string, p readBackPlan) (string, string) {
	t.Helper()
	plan, errs := ops.ParsePlan(p.text)
	if len(errs) > 0 {
		return "refused", errs.Error()
	}
	res, err := Run(path, plan, Options{DryRun: true})
	if err != nil {
		var ce *cli.Error
		if errors.As(err, &ce) && ce.Code == cli.CodeOperationFailed && ce.Path == "ops[0].at" {
			return "refused-target", err.Error()
		}
		return "refused", err.Error()
	}
	if len(res.Parts) > 0 {
		return "written", strings.Join(res.Parts, " ")
	}
	return "noop", ""
}

// readBackCases are the drawings the read-back identity runs on: the
// law fixtures V1 to V17, and V5 and V2 patched into the corpus forms
// the bug hunt found (finding 8): a connector end glued with Visio's
// formulas, whose route geometry is not a straight line
// (vsdx-js DiagramWithStyles); an instance whose fill comes from its
// master with no FillPattern on any sheet, cached with F="Inh"
// (apache-poi test.vsdx), and one whose master's FillPattern is a
// gradient (29, the same file's real cause); a connector drawn right to left, whose box
// and text block have a negative width (apache-poi github260), and a
// shape of zero height (apache-poi 60973).
func readBackCases(t *testing.T) map[string]string {
	t.Helper()
	cases := map[string]string{}
	for _, fx := range lawFixtureNames {
		cases[fx] = vsdxtest.Fixture(t, fx)
	}
	const page = "visio/pages/page1.xml"
	cases["v5-glue-formulas"] = vsdxtest.Patched(t, "v5-glue", map[string][2]string{page: {
		`<Cell N='BeginX' V='3'/><Cell N='BeginY' V='8'/>`,
		`<Cell N='BeginX' V='1.5' F='PAR(PNT(Sheet.1!Connections.X1,Sheet.1!Connections.Y1))'/>` +
			`<Cell N='BeginY' V='9' F='PAR(PNT(Sheet.1!Connections.X1,Sheet.1!Connections.Y1))'/>` +
			`<Cell N='BegTrigger' V='2' F='_XFTRIGGER(Sheet.1!EventXFMod)'/>`,
	}})
	cases["v5-glue-route"] = vsdxtest.Patched(t, "v5-glue", map[string][2]string{page: {
		`<Cell N='BeginX' V='3'/><Cell N='BeginY' V='8'/><Cell N='EndX' V='3'/><Cell N='EndY' V='7'/><Cell N='ObjType' V='2'/><Section N='Geometry' IX='0'><Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='2'><Cell N='X' V='1' F='Width'/><Cell N='Y' V='0'/></Row></Section>`,
		`<Cell N='BeginX' V='1.5' F='PAR(PNT(Sheet.1!Connections.X1,Sheet.1!Connections.Y1))'/>` +
			`<Cell N='BeginY' V='9' F='PAR(PNT(Sheet.1!Connections.X1,Sheet.1!Connections.Y1))'/>` +
			`<Cell N='EndX' V='3' F='PAR(PNT(Sheet.1!Connections.X1,Sheet.1!Connections.Y1))'/>` +
			`<Cell N='EndY' V='7' F='PAR(PNT(Sheet.1!Connections.X1,Sheet.1!Connections.Y1))'/>` +
			`<Cell N='BegTrigger' V='2' F='_XFTRIGGER(Sheet.1!EventXFMod)'/>` +
			`<Cell N='ObjType' V='2'/><Section N='Geometry' IX='0'><Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row>` +
			`<Row T='LineTo' IX='2'><Cell N='X' V='0.1875'/><Cell N='Y' V='0'/></Row>` +
			`<Row T='LineTo' IX='3'><Cell N='X' V='0.1875'/><Cell N='Y' V='-0.5'/></Row>` +
			`<Row T='LineTo' IX='4'><Cell N='X' V='1'/><Cell N='Y' V='-0.5'/></Row></Section>`,
	}})
	cases["v2-master-inherited-fill"] = vsdxtest.Patched(t, "v2-master", map[string][2]string{
		"visio/masters/master1.xml": {`LineStyle='3' FillStyle='3' TextStyle='3'`, `LineStyle='3' TextStyle='3'`},
		page:                        {`<Cell N='PinX' V='2'/><Cell N='PinY' V='9'/></Shape>`, `<Cell N='PinX' V='2'/><Cell N='PinY' V='9'/><Cell N='FillForegnd' V='#ffffff' F='Inh'/></Shape>`},
	})
	cases["v2-master-inherited-gradient"] = vsdxtest.Patched(t, "v2-master", map[string][2]string{
		"visio/masters/master1.xml": {`<Cell N='FillForegnd' V='#FFFFFF'/>`, `<Cell N='FillForegnd' V='#FFFFFF'/><Cell N='FillPattern' V='29'/>`},
		page:                        {`<Cell N='PinX' V='2'/><Cell N='PinY' V='9'/></Shape>`, `<Cell N='PinX' V='2'/><Cell N='PinY' V='9'/><Cell N='FillForegnd' V='#ffffff' F='Inh'/></Shape>`},
	})
	cases["v5-glue-negative-width"] = vsdxtest.Patched(t, "v5-glue", map[string][2]string{page: {
		`<Cell N='Width' V='1.5' F='SQRT((EndX-BeginX)^2+(EndY-BeginY)^2)'/><Cell N='Height' V='0'/><Cell N='LocPinX' V='0.75' F='Width*0.5'/><Cell N='LocPinY' V='0' F='Height*0.5'/><Cell N='Angle' V='0' F='ATAN2(EndY-BeginY,EndX-BeginX)'/><Cell N='FlipX' V='0'/><Cell N='FlipY' V='0'/><Cell N='BeginX' V='5.5'/><Cell N='BeginY' V='9'/><Cell N='EndX' V='7'/>`,
		`<Cell N='Width' V='-1.5'/><Cell N='Height' V='0.25'/><Cell N='LocPinX' V='-0.75' F='Width*0.5'/><Cell N='LocPinY' V='0.125' F='Height*0.5'/><Cell N='Angle' V='0'/><Cell N='FlipX' V='0'/><Cell N='FlipY' V='0'/><Cell N='BeginX' V='7'/><Cell N='BeginY' V='9'/><Cell N='EndX' V='5.5'/><Cell N='TxtHeight' V='0.1167'/>`,
	}})
	cases["v1-minimal-zero-height"] = vsdxtest.Patched(t, "v1-minimal", map[string][2]string{page: {
		`<Cell N='Height' V='`, `<Cell N='TxtHeight' V='0'/><Cell N='Height' V='0' F='0*`,
	}})
	return cases
}

// TestObjectSetReadBackNoOp checks the identity row for every
// object.set field (docs/contract.md, vsdx Formulas: read's output
// sent back is a no-op): on every object of every page of each case,
// in points and in inches, each field read shows sent back alone, and
// all of them at once, writes nothing. A refusal of the object itself
// (operation_failed at at: containers, Foreign shapes) is a
// documented refusal and allowed; a refusal at a field is not. The
// one documented exception is glue sent for an end that has only a
// Connect row (V5's ends): it writes the glue formulas, or is refused
// at the glue field when they cannot be written (whole-shape glue on
// a master-less connector). The end's point sent without its glue
// keeps the glue and writes nothing.
func TestObjectSetReadBackNoOp(t *testing.T) {
	counts := map[string]int{}
	cases := readBackCases(t)
	for _, name := range slices.Sorted(maps.Keys(cases)) {
		path := cases[name]
		t.Run(name, func(t *testing.T) {
			for _, units := range []string{"pt", "in"} {
				for _, p := range readBackPlans(t, path, units) {
					outcome, detail := readBackOutcome(t, path, p)
					exception := outcome == "written" || (outcome == "refused" && (strings.HasPrefix(detail, "operation_failed ops[0].from_glue:") || strings.HasPrefix(detail, "operation_failed ops[0].to_glue:")))
					if exception && connectOnlyGlue(t, path, p) {
						outcome = "glue-exception"
					}
					counts[outcome]++
					switch outcome {
					case "noop", "refused-target", "glue-exception":
					default:
						t.Errorf("%s %s (%s): %s %s\nplan %s", p.at, p.field, units, outcome, detail, p.text)
					}
				}
			}
		})
	}
	t.Logf("read-back object.set: %v", counts)
	if counts["noop"] == 0 {
		t.Error("no read-back plan ran")
	}
}

// connectOnlyGlue reports whether p is the contract's one exception
// to the read-back identity: it sends from_glue or to_glue (alone,
// or with every field) for an end glued only by a Connect row (its X
// cell stores no glue formula, as in V5), which writes the formulas
// (or refuses at the glue field when they cannot be written).
func connectOnlyGlue(t *testing.T, path string, p readBackPlan) bool {
	t.Helper()
	input, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	xml, err := read.XML(input, p.at)
	if err != nil {
		t.Fatalf("read --xml %s: %v", p.at, err)
	}
	for _, end := range []struct{ field, cell string }{{"from_glue", "BeginX"}, {"to_glue", "EndX"}} {
		if p.field != end.field && (p.field != "all" || !bytes.Contains(p.text, []byte(`"`+end.field+`":`))) {
			continue
		}
		if !glueFormulaStored(string(xml), end.cell) {
			return true
		}
	}
	return false
}

// glueFormulaStored reports whether the shape XML s stores a glue
// formula (PAR(PNT(...)) or _WALKGLUE(...)) on its cell name.
func glueFormulaStored(s, name string) bool {
	i := strings.Index(s, "N='"+name+"'")
	if i < 0 {
		i = strings.Index(s, `N="`+name+`"`)
	}
	if i < 0 {
		return false
	}
	end := strings.Index(s[i:], "/>")
	if end < 0 {
		return false
	}
	c := s[i : i+end]
	return strings.Contains(c, "PAR(PNT(") || strings.Contains(c, "_WALKGLUE(")
}

// readBackSuite is the object.set read-back suite: one target per
// object, its value every object.set field read shows (field name to
// read's JSON), so identity sends read's output back whole and must
// write nothing. Objects refused as a whole (operation_failed at at:
// containers, Foreign shapes) are not targets, and the glue of an end
// glued only by a Connect row is left out of the value (the
// contract's one exception: sending it writes the formulas). Vary
// renames the object, sending every other field as read shows it.
func readBackSuite() *laws.Suite[map[string]string] {
	return &laws.Suite[map[string]string]{
		Name: "object-set-read-back",
		Read: func(path string) ([]laws.Value[map[string]string], error) {
			objs, err := readBackObjects(path, "pt")
			if err != nil {
				return nil, err
			}
			input, err := os.ReadFile(path)
			if err != nil {
				return nil, err
			}
			var out []laws.Value[map[string]string]
			for _, o := range objs {
				v := map[string]string{}
				for _, f := range o.shown {
					if f == "from_glue" || f == "to_glue" {
						xml, err := read.XML(input, o.at)
						cell := "BeginX"
						if f == "to_glue" {
							cell = "EndX"
						}
						if err != nil || !glueFormulaStored(string(xml), cell) {
							continue
						}
					}
					v[f] = string(o.fields[f])
				}
				if len(v) == 0 {
					continue
				}
				spec, err := readBackSpec(o.at, v)
				if err != nil {
					return nil, err
				}
				if _, err := Run(path, &ops.Plan{Ops: []ops.Spec{spec}}, Options{DryRun: true}); err != nil {
					var ce *cli.Error
					if errors.As(err, &ce) && ce.Code == cli.CodeOperationFailed && ce.Path == "ops[0].at" {
						continue
					}
				}
				out = append(out, laws.Value[map[string]string]{Target: laws.Target{Part: o.part, Addr: o.at}, V: v})
			}
			return out, nil
		},
		Show: func(v map[string]string) string {
			var b strings.Builder
			for _, k := range slices.Sorted(maps.Keys(v)) {
				b.WriteString(k + "=" + v[k] + " ")
			}
			return b.String()
		},
		Set: func(t laws.Target, v map[string]string) laws.Op {
			spec, err := readBackSpec(t.Addr, v)
			if err != nil {
				// The value came from read; a plan it cannot form is
				// the failure the identity law reports.
				return &ops.ObjectSetSpec{At: t.Addr}
			}
			return spec
		},
		Vary: func(_ *rand.Rand, _ laws.Target, cur map[string]string) map[string]string {
			next := maps.Clone(cur)
			name := "law"
			if raw, ok := cur["name"]; ok {
				var s string
				if json.Unmarshal([]byte(raw), &s) == nil {
					name = s + " law"
				}
			}
			next["name"] = strconv.Quote(name)
			return next
		},
		Apply:   lawApply,
		Refused: lawRefused,
		Units:   glueUnits{},
		Owns:    lawOwnsGlue,
		Fail:    lawFail,
		Budget:  3,
	}
}

// readBackSpec decodes the object.set on at with the fields of v
// (field name to JSON value), in readBackFields order, through the
// plan decoder, as an agent's plan of read's output would be.
func readBackSpec(at string, v map[string]string) (*ops.ObjectSetSpec, error) {
	fields := map[string]json.RawMessage{}
	var names []string
	for _, f := range readBackFields {
		if raw, ok := v[f]; ok {
			fields[f] = json.RawMessage(raw)
			names = append(names, f)
		}
	}
	p, errs := ops.ParsePlan(readBackText("pt", at, names, fields))
	if len(errs) > 0 {
		return nil, errs
	}
	spec, ok := p.Ops[0].(*ops.ObjectSetSpec)
	if !ok {
		return nil, fmt.Errorf("object.set decoded as %T", p.Ops[0])
	}
	return spec, nil
}

// TestLawsReadBack runs the read-back suite on the law fixtures and on
// the patched corpus forms of readBackCases, requiring targets.
func TestLawsReadBack(t *testing.T) {
	rep := &laws.Report{}
	cases := readBackCases(t)
	for _, name := range slices.Sorted(maps.Keys(cases)) {
		t.Run(name, func(t *testing.T) { readBackSuite().Check(t, cases[name], 32, rep) })
	}
	t.Logf("object-set-read-back: %s", rep.String())
	if rep.Targets == 0 {
		t.Error("object-set-read-back: no targets")
	}
}

// TestTextBoxNonPositive checks that a box or text_block box with a
// width or height that is not positive, and not the box read shows,
// is refused when it is written: invalid_operation at the box, as
// the plan decoder refused it before read's own such boxes became
// no-ops.
func TestTextBoxNonPositive(t *testing.T) {
	src := vsdxtest.Fixture(t, "v1-minimal")
	for _, c := range []struct{ plan, path string }{
		{`{"ops":[{"op":"object.set","at":"page0/s1","text_block":{"box":[0,0,0,10]}}]}`, "ops[0].text_block.box"},
		{`{"ops":[{"op":"object.set","at":"page0/s1","text_block":{"box":[0,0,10,-1]}}]}`, "ops[0].text_block.box"},
		{`{"ops":[{"op":"object.set","at":"page0/s1","box":[0,0,0,10]}]}`, "ops[0].box"},
		{`{"ops":[{"op":"object.set","at":"page0/s1","box":[0,0,10,-1]}]}`, "ops[0].box"},
	} {
		p, errs := ops.ParsePlan([]byte(c.plan))
		if len(errs) > 0 {
			t.Fatalf("%s: %v", c.plan, errs)
		}
		_, err := Run(src, p, Options{DryRun: true})
		var ce *cli.Error
		if !errors.As(err, &ce) || ce.Code != cli.CodeInvalidOperation || ce.Path != c.path {
			t.Errorf("%s: err = %v, want invalid_operation at %s", c.plan, err, c.path)
		}
	}
}
