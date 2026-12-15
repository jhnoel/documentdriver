package ops_test

import (
	"bytes"
	"encoding/json"
	"errors"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/vsdx/apply"
	"github.com/jhnoel/documentdriver/internal/vsdx/read"
	"github.com/jhnoel/documentdriver/internal/vsdx/vsdxtest"
)

// gradientMaster is V2 with apache-poi test.vsdx's form (its s7): the
// master stores FillPattern 29 (a gradient) beside its FillForegnd,
// and the instance page0/s1 a foreground cached from it (F='Inh').
func gradientMaster(t *testing.T) string {
	t.Helper()
	return vsdxtest.Patched(t, "v2-master", map[string][2]string{
		"visio/masters/master1.xml": {`<Cell N='FillForegnd' V='#FFFFFF'/>`, `<Cell N='FillForegnd' V='#FFFFFF'/><Cell N='FillPattern' V='29'/>`},
		"visio/pages/page1.xml":     {`<Cell N='PinX' V='2'/><Cell N='PinY' V='9'/></Shape>`, `<Cell N='PinX' V='2'/><Cell N='PinY' V='9'/><Cell N='FillForegnd' V='#ffffff' F='Inh'/></Shape>`},
	})
}

// gradientLocal is V1 with s1 storing FillPattern 30 after its own
// foreground #4472c4.
func gradientLocal(t *testing.T) string {
	t.Helper()
	return vsdxtest.Patched(t, "v1-minimal", map[string][2]string{
		"visio/pages/page1.xml": {`<Cell N='FillForegnd' V='#4472c4'/>`, `<Cell N='FillForegnd' V='#4472c4'/><Cell N='FillPattern' V='30'/>`},
	})
}

// TestGradientFillWrite checks the write rows of ruling D10 on a
// shape whose own sheet stores a gradient and on a master instance
// that inherits one: read shows no fill; a solid fill on it is
// written (FillPattern 1 local) and reads back, the foreground colour
// included (review-batch2 #6: a solid fill in the gradient's own
// foreground is a change, no longer a match); a plan that does not
// name fill leaves the gradient's cells as they were; and a plan that
// sets fill red and then the gradient's foreground ends solid, not a
// restored gradient.
func TestGradientFillWrite(t *testing.T) {
	for _, tc := range []struct {
		name, fg string
		src      func(*testing.T) string
	}{
		{"local", "#4472C4", gradientLocal},
		{"master", "#FFFFFF", gradientMaster},
	} {
		t.Run(tc.name, func(t *testing.T) {
			src := tc.src(t)
			if got := fillOf(t, src, "page0/s1"); got != "" {
				t.Fatalf("gradient fill reads %s, want no fill", got)
			}
			for _, hex := range []string{"#FF0000", tc.fg} {
				plan := `{"ops":[{"op":"object.set","at":"page0/s1","fill":{"hex":"` + hex + `"}}]}`
				out, changed := refusalOut(t, src, plan)
				if len(changed) != 1 || !strings.HasPrefix(changed[0], `{"id":"page0/s1",`) {
					t.Errorf("%s: changed %v, want [page0/s1]", plan, changed)
				}
				if got, want := fillOf(t, out, "page0/s1"), `{"hex":"`+hex+`"}`; got != want {
					t.Errorf("%s: fill reads %s, want %s", plan, got, want)
				}
				if cells := fillCellsOf(t, out, "/visio/pages/page1.xml"); !strings.Contains(cells, "Pattern' V='1'") {
					t.Errorf("%s: no local FillPattern 1 in the page: %s", plan, cells)
				}
			}
			restore := `{"ops":[{"op":"object.set","at":"page0/s1","fill":{"hex":"#FF0000"}},{"op":"object.set","at":"page0/s1","fill":{"hex":"` + tc.fg + `"}}]}`
			out, _ := refusalOut(t, src, restore)
			if got, want := fillOf(t, out, "page0/s1"), `{"hex":"`+tc.fg+`"}`; got != want {
				t.Errorf("red then the foreground: fill reads %s, want %s (solid)", got, want)
			}
			named, changed := refusalOut(t, src, `{"ops":[{"op":"object.set","at":"page0/s1","name":"Renamed"}]}`)
			if len(changed) != 1 {
				t.Fatalf("rename changed %v", changed)
			}
			if got := fillOf(t, named, "page0/s1"); got != "" {
				t.Errorf("a plan not naming fill: fill reads %s, want no fill", got)
			}
			for _, part := range []string{"/visio/pages/page1.xml", "/visio/masters/master1.xml"} {
				if before, after := fillCellsOf(t, src, part), fillCellsOf(t, named, part); before != after {
					t.Errorf("a plan not naming fill changed the fill cells of %s:\n%s\nwant\n%s", part, after, before)
				}
			}
		})
	}
}

// fillCellsOf returns the Fill* cell elements of part of the drawing at
// path, in stored order, one per line ("" for a part it lacks), with
// double quotes shown as single ones (a written cell uses double).
func fillCellsOf(t *testing.T, path, part string) string {
	t.Helper()
	parts, err := laws.Parts(path)
	if err != nil {
		t.Fatal(err)
	}
	var b strings.Builder
	text := strings.ReplaceAll(string(parts[part]), `"`, "'")
	for _, chunk := range strings.Split(text, "<Cell N='Fill")[1:] {
		end := strings.Index(chunk, "/>")
		if end < 0 {
			t.Fatalf("%s: unterminated Fill cell", part)
		}
		b.WriteString(chunk[:end] + "\n")
	}
	return b.String()
}

// TestFillReadBackCorpus checks, on every page of every VSDX_CORPUS
// drawing, that each object's fill as read shows it, sent back alone
// in object.set, writes nothing (ruling D10: a gradient now reads as
// no fill, so it is never sent back as a solid colour), and logs how
// many objects read their fill as a gradient left out. An op refused at
// its object (a container, a Foreign shape) is dropped and the rest
// run again. It skips only when VSDX_CORPUS is unset.
func TestFillReadBackCorpus(t *testing.T) {
	if os.Getenv("VSDX_CORPUS") == "" {
		t.Skip("no vsdx corpus (set VSDX_CORPUS)")
	}
	dir := corpusDir(t)
	paths := corpusDrawings(dir)
	if len(paths) == 0 {
		t.Fatalf("VSDX_CORPUS=%q: no drawings under %s", os.Getenv("VSDX_CORPUS"), dir)
	}
	sent, gradients, refused := 0, 0, 0
	for _, path := range paths {
		data, err := os.ReadFile(path) //nolint:gosec // G304: corpus path from VSDX_CORPUS, never from a document
		if err != nil {
			t.Fatalf("read %s: %v", path, err)
		}
		sum, err := read.Document(data, "B")
		if err != nil {
			continue
		}
		rel, _ := filepath.Rel(dir, path)
		for _, p := range sum.Pages {
			raw, err := read.Page(data, "B", p.ID, read.Options{Detail: "full"})
			if err != nil {
				continue
			}
			var v struct {
				Objects []struct {
					ID      string          `json:"id"`
					Fill    json.RawMessage `json:"fill"`
					Omitted []struct {
						Prop   string `json:"prop"`
						Reason string `json:"reason"`
					} `json:"omitted"`
				} `json:"objects"`
			}
			if err := json.Unmarshal(raw, &v); err != nil {
				t.Fatalf("%s %s: %v", rel, p.ID, err)
			}
			var opsText []string
			for _, o := range v.Objects {
				for _, om := range o.Omitted {
					if om.Prop == "fill" && om.Reason == "gradient fill not derived" {
						gradients++
					}
				}
				if len(o.Fill) == 0 {
					continue
				}
				opsText = append(opsText, `{"op":"object.set","at":"`+o.ID+`","fill":`+string(o.Fill)+`}`)
			}
			n, r := fillReadBack(t, rel+" "+p.ID, path, opsText)
			sent += n
			refused += r
		}
	}
	t.Logf("fill read-back: %d fills sent back, %d refused at the object, %d gradients left out", sent, refused, gradients)
	if sent == 0 {
		t.Error("no corpus fill was sent back")
	}
}

// fillReadBack applies the object.set ops of opsText to the drawing at
// path as one plan and fails when it writes anything; an op refused
// at its object (operation_failed at ops[i].at) is dropped and the
// rest run again. It returns how many ops ran and how many were
// dropped.
func fillReadBack(t *testing.T, name, path string, opsText []string) (sent, refused int) {
	t.Helper()
	for len(opsText) > 0 {
		plan := `{"ops":[` + strings.Join(opsText, ",") + `]}`
		res, err := apply.Run(path, parsePlan(t, plan), apply.Options{DryRun: true})
		var ce *cli.Error
		if errors.As(err, &ce) && ce.Code == cli.CodeOperationFailed && strings.HasPrefix(ce.Path, "ops[") && strings.HasSuffix(ce.Path, "].at") {
			i, convErr := strconv.Atoi(ce.Path[len("ops[") : len(ce.Path)-len("].at")])
			if convErr != nil || i >= len(opsText) {
				t.Fatalf("%s: refusal at %s", name, ce.Path)
			}
			opsText = append(opsText[:i], opsText[i+1:]...)
			refused++
			continue
		}
		if err != nil {
			t.Errorf("%s: %v\nplan %s", name, err, plan)
			return sent, refused
		}
		if len(res.Parts) != 0 || len(res.Changed) != 0 {
			var b bytes.Buffer
			for _, c := range res.Changed {
				b.WriteString(" " + string(c))
			}
			t.Errorf("%s: read's fills sent back wrote %v, changed%s", name, res.Parts, b.String())
		}
		return len(opsText), refused
	}
	return 0, refused
}
