package ops

import (
	"os"
	"reflect"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/ooxml/schema"

	"github.com/jhnoel/documentdriver/internal/cli"
)

// zeroBase is a well-formed document hash for plans no document is
// checked against.
const zeroBase = "sha256:0000000000000000000000000000000000000000000000000000000000000000"

// wrapOps wraps a JSON list of operations in a tracked plan.
func wrapOps(list string) string {
	return `{"base":"` + zeroBase + `","author":"Reviewer","change_mode":"track","ops":` + list + `}`
}

// isPorted reports whether an operation runs: its Spec no longer embeds
// pending. The list comes from the op table, so porting an operation
// needs no edit here.
func isPorted(spec Spec) bool {
	_, pend := spec.(interface{ PendingOp() })
	return !pend
}

// portedInP4 are the operations ported in P4, which must stay ported.
var portedInP4 = []string{"revision.accept", "revision.reject", "paragraph.format", "paragraph.insert", "paragraph.delete", "comment.add"}

// TestOpTable checks the table against the contract (docs/contract.md,
// section 3): 43 operations, each with its own Spec type, description and
// run file.
func TestOpTable(t *testing.T) {
	if len(Ops) != 43 {
		t.Fatalf("%d operations, want 43", len(Ops))
	}
	seen := map[string]bool{}
	types := map[reflect.Type]string{}
	for _, d := range Ops {
		if seen[d.Name] {
			t.Errorf("%s listed twice", d.Name)
		}
		seen[d.Name] = true
		noun, verb, ok := strings.Cut(d.Name, ".")
		if !ok || noun == "" || verb == "" || strings.ToLower(d.Name) != d.Name {
			t.Errorf("%s is not noun.verb", d.Name)
		}
		if _, err := os.Stat("run_" + strings.ReplaceAll(d.Name, ".", "_") + ".go"); err != nil {
			t.Errorf("%s has no run file: %v", d.Name, err)
		}
		typ := reflect.TypeOf(d.New())
		if other, dup := types[typ]; dup {
			t.Errorf("%s and %s share the Spec type %s", d.Name, other, typ)
		}
		types[typ] = d.Name
		if got, ok := OpOf(d.New()); !ok || got.Name != d.Name {
			t.Errorf("OpOf(%s) does not find %s", typ, d.Name)
		}
		if d.Description() == "" {
			t.Errorf("%s has no description", d.Name)
		}
		if slices.Contains(portedInP4, d.Name) && !isPorted(d.New()) {
			t.Errorf("%s was ported in P4 but its spec embeds pending again", d.Name)
		}
		// The Direct column follows the Track class where the class
		// decides it.
		switch {
		case d.Track == Untracked && d.Direct != Same, d.Track == DirectOnly && d.Direct != OnlyDirect,
			d.Direct == Same && d.Track != Untracked, d.Direct == OnlyDirect && d.Track != DirectOnly:
			t.Errorf("%s: Track %s and Direct %s disagree", d.Name, d.Track, d.Direct)
		}
		for i, r := range d.Rules {
			if r.Msg == "" || r.Bad == nil {
				t.Errorf("%s rule %d: no message or check", d.Name, i)
			}
		}
	}
	if len(opDocs) != len(Ops) {
		t.Errorf("%d descriptions for %d operations", len(opDocs), len(Ops))
	}
}

// TestNewPlan: a plan built from Go values is the plan its JSON parses
// to, checked by the same rules.
func TestNewPlan(t *testing.T) {
	p, d := NewPlan(zeroBase, "Ann", ModeTrack,
		&ReplaceText{At: "0000000A", Select: "a", With: "b", Occurrence: new(Whole(2))},
		&InsertRows{At: "table:1/row:2", Position: "after", Count: 1, Alias: new("r")},
		&AcceptRevisions{All: true},
		&FormatParagraph{At: OneParagraph("0000000A"), Alignment: new("center")})
	if d != nil {
		t.Fatal(d)
	}
	want := `{"author":"Ann","base":"` + zeroBase + `","change_mode":"track","ops":[` +
		`{"at":"0000000A","occurrence":2,"op":"text.replace","select":"a","with":"b"},` +
		`{"as":"r","at":"table:1/row:2","count":1,"op":"row.insert","position":"after"},` +
		`{"all":true,"op":"revision.accept"},` +
		`{"alignment":"center","at":"0000000A","clear":[],"op":"paragraph.format"}]}`
	if got := p.CanonicalJSON(); got != want {
		t.Errorf("canonical JSON:\n got %s\nwant %s", got, want)
	}
	q, errs := ParsePlan([]byte(p.CanonicalJSON()))
	if errs != nil || q.CanonicalJSON() != p.CanonicalJSON() {
		t.Errorf("the built plan does not parse back to itself: %v", errs)
	}
	// The rules run: the first broken one refuses the plan with its path.
	_, d = NewPlan(zeroBase, "Ann", ModeTrack, &AcceptRevisions{All: true}, &DeleteRows{At: "table:1", Count: 1})
	if d == nil || d.Code != "invalid_operation" || d.Path != "ops[1].at" {
		t.Errorf("a bad address: %+v", d)
	}
	if _, d = NewPlan(zeroBase, "", ModeTrack, &AcceptRevisions{All: true}); d == nil || d.Code != "invalid_author" {
		t.Errorf("an empty author: %+v", d)
	}
	if _, d = NewPlan(zeroBase, "Ann", ModeTrack); d == nil || d.Code != "empty_plan" {
		t.Errorf("an empty plan: %+v", d)
	}
}

// TestRuleExamples checks that each rule's example breaks that rule and
// no earlier one, and gets the rule's message and path. A Stored rule is
// left to the document: the plan is accepted, and apply's
// TestStoredRuleExamples runs the example.
func TestRuleExamples(t *testing.T) {
	for _, d := range Ops {
		for i, r := range d.Rules {
			if r.Example == "" {
				continue
			}
			_, errs := ParsePlan([]byte(wrapOps("[" + r.Example + "]")))
			var diag *cli.Error
			if len(errs) > 0 {
				diag = errs[0]
			}
			if r.Stored && diag != nil {
				t.Errorf("%s rule %d: refused with the plan (%+v), not by the document's value", d.Name, i, diag)
				continue
			}
			want := "invalid_operation"
			if r.Missing {
				want = "invalid_plan"
			}
			if !r.Stored && (diag == nil || diag.Code != want) {
				t.Errorf("%s rule %d: example gives %+v, want %s", d.Name, i, diag, want)
				continue
			}
			var p Plan
			text := []byte(wrapOps("[" + r.Example + "]"))
			v, perr := cli.ParseJSON(text)
			if perr != nil {
				t.Fatal(perr)
			}
			dec := cli.NewDecoder(text)
			if dec.Struct(v, "", &p); dec.Err() != nil {
				t.Fatal(dec.Err())
			}
			for j, earlier := range d.Rules[:i] {
				if earlier.Bad(p.Ops[0].Spec) {
					t.Errorf("%s rule %d: example also breaks rule %d", d.Name, i, j)
				}
			}
			if !r.Bad(p.Ops[0].Spec) {
				t.Errorf("%s rule %d: example does not break it", d.Name, i)
			}
			if r.Explain == nil && !r.Stored {
				if diag.Message != r.Msg || diag.Path != cli.Join("ops[0]", r.Path) {
					t.Errorf("%s rule %d: got %s %q, want %s %q", d.Name, i, diag.Path, diag.Message, cli.Join("ops[0]", r.Path), r.Msg)
				}
			}
		}
	}
}

// enumValues parses an enum tag: plan values, each optionally
// "=stored" when the document stores another value.
func enumValues(tag string) [][2]string {
	var out [][2]string
	for item := range strings.SplitSeq(tag, ",") {
		plan, stored, ok := strings.Cut(item, "=")
		if !ok {
			stored = plan
		}
		out = append(out, [2]string{plan, stored})
	}
	return out
}

// TestPlanEnumsInSchema checks that every plan enum value tagged with a
// WordprocessingML simple type maps into that type's enumeration.
func TestPlanEnumsInSchema(t *testing.T) {
	checked := 0
	var walk func(reflect.Type, string)
	walk = func(rt reflect.Type, at string) {
		for rt.Kind() == reflect.Pointer || rt.Kind() == reflect.Slice {
			rt = rt.Elem()
		}
		if rt.Kind() != reflect.Struct {
			return
		}
		for f := range rt.Fields() {
			walk(f.Type, at+"."+f.Name)
			st, ok := f.Tag.Lookup("schema")
			if !ok {
				continue
			}
			allowed := schema.Enum(st)
			if len(allowed) == 0 {
				t.Errorf("%s: %s has no enumeration", at+"."+f.Name, st)
			}
			for _, v := range enumValues(f.Tag.Get("enum")) {
				checked++
				if !slices.Contains(allowed, v[1]) {
					t.Errorf("%s: %s (stored %s) is not in %s", at+"."+f.Name, v[0], v[1], st)
				}
			}
		}
	}
	for _, d := range Ops {
		walk(reflect.TypeOf(d.New()), d.Name)
	}
	for _, c := range unitEnums["HighlightColor"] {
		checked++
		if !slices.Contains(schema.Enum("w:ST_HighlightColor"), c) {
			t.Errorf("highlight %s is not in w:ST_HighlightColor", c)
		}
	}
	for _, k := range []string{"default", "first", "even"} {
		checked++
		if !slices.Contains(schema.Enum("w:ST_HdrFtr"), k) {
			t.Errorf("kind %s is not in w:ST_HdrFtr", k)
		}
	}
	if checked < 50 {
		t.Errorf("only %d enum values checked", checked)
	}
}

// TestEnumTagsMatchRules checks that the enum tags (which the schema and
// docs show) list the values the rules accept.
func TestEnumTagsMatchRules(t *testing.T) {
	plan := func(tag string) []string {
		var out []string
		for _, v := range enumValues(tag) {
			out = append(out, v[0])
		}
		return out
	}
	tags := map[string][]string{
		"list format":   listFormats,
		"break type":    sectionBreaks,
		"border style":  borderStyles,
		"text clear":    formatTextClear,
		"section break": sectionBreaks,
	}
	field := func(v any, name string) string {
		f, ok := reflect.TypeOf(v).Elem().FieldByName(name)
		if !ok {
			t.Fatalf("no field %s", name)
		}
		return f.Tag.Get("enum")
	}
	got := map[string][]string{
		"list format":   plan(field(&SetList{}, "Format")),
		"break type":    plan(field(&SetSectionLayout{}, "BreakType")),
		"border style":  plan(field(&TableBorder{}, "Style")),
		"text clear":    plan(field(&FormatText{}, "Clear")),
		"section break": plan(field(&SetSectionBoundary{}, "BreakType")),
	}
	for k, want := range tags {
		if !slices.Equal(got[k], want) {
			t.Errorf("%s: tag %v, rules %v", k, got[k], want)
		}
	}
}

func TestFormatFloat(t *testing.T) {
	for f, want := range map[float64]string{
		0: "0.0", 1: "1.0", 1.5: "1.5", 72: "72.0", 0.05: "0.05", 1e15: "1000000000000000.0",
		1e16: "1e+16", 1.5e16: "1.5e+16", 1e-5: "0.00001", 1e-6: "1e-6", 1.25e-7: "1.25e-7",
		123456789012345.6: "123456789012345.6", 4.611686018427388e17: "4.611686018427388e+17",
		-2.5: "-2.5", 1e300: "1e+300",
	} {
		if got := formatFloat(f); got != want {
			t.Errorf("formatFloat(%v) = %s, want %s", f, got, want)
		}
	}
}

func TestNewBookmarkName(t *testing.T) {
	for name, want := range map[string]string{
		"Clause_4_2":                  "",
		"Ünïcode":                     "",
		"_Toc1":                       `name "_Toc1" starts with "_"`,
		"Clause 4":                    `name "Clause 4" is not a valid bookmark name: use underscores instead of spaces, e.g. "Clause_4"`,
		"4x":                          `it starts with a digit`,
		"a-b":                         `it contains a character other than`,
		"":                            `it is empty`,
		strings.Repeat("a", 41):       `has 41 characters`,
		"a" + strings.Repeat("é", 39): "",
	} {
		got := newBookmarkName(name, "name")
		if want == "" && got != "" || !strings.Contains(got, want) {
			t.Errorf("newBookmarkName(%q) = %q, want it to contain %q", name, got, want)
		}
	}
}

// TestParsePlanEnvelope: the contract's envelope. base is optional,
// author is required only where a name is recorded, and every fault
// found without the document comes back together with its path.
func TestParsePlanEnvelope(t *testing.T) {
	ok := func(plan string) *Plan {
		t.Helper()
		p, errs := ParsePlan([]byte(plan))
		if errs != nil {
			t.Fatalf("%s: %v", plan, errs)
		}
		return p
	}
	if p := ok(`{"change_mode":"direct","ops":[{"op":"revision.accept","all":true}]}`); p.Base != "" || p.Author != "" || len(p.Ops) != 1 {
		t.Errorf("no base, no author in direct mode: %+v", p)
	}
	if p := ok(`{"base":"` + zeroBase + `","contract":1,"author":"Ann","change_mode":"track","ops":[{"op":"text.replace","at":"0000000A","select":"a","with":"b"}]}`); string(p.Base) != zeroBase || p.Author != "Ann" {
		t.Errorf("full envelope: %+v", p)
	}
	for _, c := range []struct {
		plan string
		want []string
	}{
		{`{"change_mode":"track","ops":[{"op":"revision.accept","all":true}]}`, []string{"invalid_plan author"}},
		{`{"change_mode":"direct","ops":[{"op":"comment.add","at":"0000000A","text":"t"}]}`, []string{"invalid_plan author"}},
		{`{"author":"","change_mode":"direct","ops":[{"op":"revision.accept","all":true}]}`, []string{"invalid_plan author"}},
		{`{"author":"Ann","ops":[]}`, []string{"invalid_plan ops", "invalid_plan change_mode"}},
		{`{"author":"Ann","change_mode":"suggest","ops":[{"op":"revision.accept","all":true}]}`, []string{"invalid_plan change_mode"}},
		{`{"author":"Ann","change_mode":"direct","preview_key":"x","ops":[{"op":"revision.accept","all":true}]}`, []string{"invalid_plan preview_key"}},
		{`{"author":"Ann","change_mode":"direct","ops":[{"op":"revision.accept","all":true}],"ops":[]}`, []string{"invalid_json "}},
		{`{"author":"Ann","change_mode":"direct","contract":2,"ops":[{"op":"revision.accept","all":true}]}`, []string{"invalid_plan contract"}},
		// Several faults, in plan order, each with its path.
		{`{"author":"Ann","change_mode":"direct","ops":[
			{"op":"replace_text","at":"0000000A","select":"a","with":"b"},
			{"op":"text.replace","at":"0000000A","select":"","with":"b"},
			{"op":"row.insert","at":"table:1/row:1","position":"sideways","count":1},
			{"op":"cell.merge","at":"table:1/row:1/cell:1","row_span":1,"column_span":1},
			{"op":"text.format","at":"0000000A","select":"x","bold":true,"colour":"#FF0000"},
			{"op":"revision.accept","all":true}]}`,
			[]string{"invalid_plan ops[0].op", "invalid_operation ops[1].select", "invalid_plan ops[2].position",
				"invalid_operation ops[3].column_span", "invalid_plan ops[4].colour"}},
	} {
		_, errs := ParsePlan([]byte(c.plan))
		var got []string
		for _, e := range errs {
			got = append(got, e.Code+" "+e.Path)
		}
		if !slices.Equal(got, c.want) {
			t.Errorf("%s:\n got %q\nwant %q", c.plan, got, c.want)
		}
	}
}
