package apply

import (
	"errors"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/ids"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// TestPlanFaultsWithoutTheDeck: a value no document can take is refused
// with the plan, before the deck is read, as invalid_operation at the
// field at fault, every such fault of the plan together and in plan
// order. The deck path does not exist, so an error that needed it would
// be io. Rows are hunt finding 10: an int64-wrapping dx, a fractional
// EMU, U+0000 in with, a repeated or malformed as, and the other stored
// strings and lengths with the same flaw.
func TestPlanFaultsWithoutTheDeck(t *testing.T) {
	missing := filepath.Join(t.TempDir(), "absent.pptx")
	for _, c := range []struct {
		name, plan string
		want       []string // "code path", in order
	}{
		{"dx wraps int64", `{"ops":[{"op":"object.move","at":"slide1/s2","dx":1e20}]}`,
			[]string{"invalid_operation ops[0].dx"}},
		{"dy below ST_Coordinate", `{"ops":[{"op":"object.move","at":"slide1/s2","dy":-1e20}]}`,
			[]string{"invalid_operation ops[0].dy"}},
		{"dx past ST_Coordinate in pt", `{"ops":[{"op":"object.move","at":"slide1/s2","dx":3e12}]}`,
			[]string{"invalid_operation ops[0].dx"}},
		{"fractional EMU dx", `{"units":"emu","ops":[{"op":"object.move","at":"slide1/s2","dx":0.5}]}`,
			[]string{"invalid_operation ops[0].dx"}},
		{"duplicate dx wraps", `{"ops":[{"op":"object.duplicate","at":"slide1/s2","dx":1e20}]}`,
			[]string{"invalid_operation ops[0].dx"}},
		{"duplicate fractional EMU dy", `{"units":"emu","ops":[{"op":"object.duplicate","at":"slide1/s2","dy":2.25}]}`,
			[]string{"invalid_operation ops[0].dy"}},
		{"U+0000 in with", `{"ops":[{"op":"text.replace","at":"slide1/s2","select":"hELLO","with":"a\u0000b"}]}`,
			[]string{"invalid_operation ops[0].with"}},
		{"repeated as", `{"ops":[{"op":"object.duplicate","at":"slide1/s2","as":"a"},{"op":"object.duplicate","at":"slide1/s3","as":"a"}]}`,
			[]string{"invalid_operation ops[1].as"}},
		{"as of add then group", `{"ops":[{"op":"object.add","at":"slide1","as":"g","kind":"shape","geom":"rect","name":"","box":[0,0,9,9]},{"op":"group.create","at":["slide1/s2","$g"],"as":"g","name":""}]}`,
			[]string{"invalid_operation ops[1].as"}},
		{"empty as", `{"ops":[{"op":"object.duplicate","at":"slide1/s2","as":""}]}`,
			[]string{"invalid_operation ops[0].as"}},
		{"as with a slash", `{"ops":[{"op":"object.duplicate","at":"slide1/s2","as":"a/b"}]}`,
			[]string{"invalid_operation ops[0].as"}},
		{"control character in name", `{"ops":[{"op":"object.set","at":"slide1/s2","name":"a\u0007"}]}`,
			[]string{"invalid_operation ops[0].name"}},
		{"U+0000 in a new object's name", `{"ops":[{"op":"object.add","at":"slide1","kind":"shape","geom":"rect","name":"\u0000","box":[0,0,9,9]}]}`,
			[]string{"invalid_operation ops[0].name"}},
		{"U+0000 in a group's name", `{"ops":[{"op":"group.create","at":["slide1/s2","slide1/s3"],"name":"g\u0000"}]}`,
			[]string{"invalid_operation ops[0].name"}},
		{"U+0000 in descr", `{"ops":[{"op":"object.set","at":"slide1/s2","descr":"a\u0000"}]}`,
			[]string{"invalid_operation ops[0].descr"}},
		{"U+0001 in title", `{"ops":[{"op":"object.set","at":"slide1/s2","title":"\u0001"}]}`,
			[]string{"invalid_operation ops[0].title"}},
		{"path point past ST_Coordinate", `{"ops":[{"op":"object.set","at":"slide1/s2","path":"M0 0 L1e20 1e20 Z"}]}`,
			[]string{"invalid_operation ops[0].path"}},
		{"every fault together, in plan order", `{"ops":[
			{"op":"object.move","at":"slide1/s2","dx":1e20},
			{"op":"text.replace","at":"slide1/s2","select":"x","with":"\u0000"},
			{"op":"object.duplicate","at":"slide1/s2","as":"a"},
			{"op":"object.duplicate","at":"slide1/s3","as":"a","dy":-1e20}]}`,
			[]string{"invalid_operation ops[0].dx", "invalid_operation ops[1].with", "invalid_operation ops[3].as", "invalid_operation ops[3].dy"}},
	} {
		_, err := Run(missing, []byte(c.plan), Options{DryRun: true})
		var es cli.Errors
		if !errors.As(err, &es) {
			t.Errorf("%s: err = %v, want %v", c.name, err, c.want)
			continue
		}
		var got []string
		for _, e := range es {
			got = append(got, e.Code+" "+e.Path)
		}
		if !slices.Equal(got, c.want) {
			t.Errorf("%s: got %v, want %v\n%v", c.name, got, c.want, err)
		}
		for _, e := range es {
			if strings.Contains(e.Message, "9223372036854") || strings.Contains(e.Message, "coordinate space") {
				t.Errorf("%s: internal message %q", c.name, e.Message)
			}
		}
	}
}

// TestPlanValuesAccepted: values a document can take compile, whatever
// form they come in: whole EMU moves, any rotation (taken modulo 360),
// and every bullet size read can show (1000ths of a percent from 25% to
// 400%, as PowerPoint stores them).
func TestPlanValuesAccepted(t *testing.T) {
	for _, plan := range []string{
		`{"units":"emu","ops":[{"op":"object.move","at":"slide1/s2","dx":3,"dy":-12700}]}`,
		`{"ops":[{"op":"object.move","at":"slide1/s2","dx":0.5,"dy":-0.25}]}`,
		`{"ops":[{"op":"object.set","at":"slide1/s2","rot":-90}]}`,
		`{"ops":[{"op":"object.set","at":"slide1/s2","rot":450}]}`,
		`{"ops":[{"op":"text.replace","at":"slide1/s2","select":"a","with":"b\tc\nd"}]}`,
		`{"ops":[{"op":"text.set","at":"slide1/s2","html":"<ul><li data-char=\"-\" data-bu-size=\"46.985%\">a</li><li data-char=\"-\" data-bu-size=\"25%\">b</li><li data-char=\"-\" data-bu-size=\"400%\">c</li></ul>"}]}`,
	} {
		_, err := Run(filepath.Join(t.TempDir(), "absent.pptx"), []byte(plan), Options{DryRun: true})
		var ce *cli.Error
		if !errors.As(err, &ce) || ce.Code != cli.CodeIO {
			t.Errorf("%s: err = %v, want the plan to compile (and the absent deck to fail with io)", plan, err)
		}
	}
	// A size out of range needs the deck: text.set keeps one the text
	// already holds (docs/contract.md section 7, round trip), so the
	// deck is the fixture; a size in no form read shows needs none.
	for size, deck := range map[string]string{"24.999%": testdeck.Minimal(t), "400.001%": testdeck.Minimal(t), "46.9855%": filepath.Join(t.TempDir(), "absent.pptx")} {
		plan := `{"ops":[{"op":"text.set","at":"slide1/s2","html":"<ul><li data-char=\"-\" data-bu-size=\"` + size + `\">a</li></ul>"}]}`
		_, err := Run(deck, []byte(plan), Options{DryRun: true})
		if e := oneError(err); e == nil || e.Code != cli.CodeInvalidOperation || e.Path != "ops[0].html" {
			t.Errorf("bu-size %s: err = %v, want invalid_operation at ops[0].html", size, err)
		}
	}
}

// TestRotationNormalised: object.set rot takes any number of degrees and
// stores it modulo 360, as read shows it: -90 is 270, 450 is 90 and 360
// is 0, on a top-level object and on a group member, and sending the
// shown value back writes nothing.
func TestRotationNormalised(t *testing.T) {
	for _, c := range []struct {
		rot, want string
	}{{"-90", `"rot":270`}, {"270", `"rot":270`}, {"450", `"rot":90`}, {"-720.5", `"rot":359.5`}, {"360", ``}} {
		path := testdeck.MinimalWith(t, nil)
		res, err := Run(path, []byte(`{"ops":[{"op":"object.set","at":"slide1/s2","rot":`+c.rot+`}]}`), Options{DryRun: true})
		if err != nil {
			t.Errorf("rot %s: %v", c.rot, err)
			continue
		}
		j, err := res.JSON()
		if err != nil {
			t.Fatal(err)
		}
		if c.want == "" {
			if len(res.Parts) != 0 {
				t.Errorf("rot %s: wrote %v, want nothing", c.rot, res.Parts)
			}
			continue
		}
		if !strings.Contains(string(j), c.want) {
			t.Errorf("rot %s: want %s in %s", c.rot, c.want, j)
		}
	}
	// The same through a group: -90 and 270 give the same bytes.
	var outs [2][]byte
	for i, rot := range []string{"-90", "270"} {
		path := testdeck.MinimalWith(t, nil)
		out := filepath.Join(t.TempDir(), "o.pptx")
		plan := `{"ops":[{"op":"group.create","at":["slide1/s2","slide1/s3"],"as":"g","name":"G"},{"op":"object.set","at":"$g","rot":30},{"op":"object.set","at":"slide1/s2","rot":` + rot + `}]}`
		if _, err := Run(path, []byte(plan), Options{Out: out, IDs: ids.Fixed(1, testClock)}); err != nil {
			t.Fatalf("group rot %s: %v", rot, err)
		}
		b, err := os.ReadFile(out) //nolint:gosec // G304: the test's own output
		if err != nil {
			t.Fatal(err)
		}
		outs[i] = b
	}
	if string(outs[0]) != string(outs[1]) {
		t.Error("rot -90 and 270 in a rotated group write different decks")
	}
}
