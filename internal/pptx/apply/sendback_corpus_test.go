package apply

import (
	"encoding/json"
	"errors"
	"fmt"
	"maps"
	"os"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/corpustest"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/pptx/model"
	"github.com/jhnoel/documentdriver/internal/pptx/view"
	"github.com/jhnoel/documentdriver/internal/testdeck"
)

// sendBackFields are the object.set fields read --detail full shows
// that the sweep sends back: every field object.set takes but html
// (sent as text.set) and image and svg (input only).
var sendBackFields = []string{
	"name", "box", "rot", "flip_h", "flip_v", "geom", "adj", "path", "custom", "fill", "line", "text",
	"from_glue", "to_glue", "from", "to", "first", "elbows", "crop", "fit", "fill_rect", "locks",
	"descr", "title", "hidden", "tx_box",
}

// sendBackCounts are one deck's tallies: ops sent back that were
// accepted and wrote nothing, and the others by cause.
type sendBackCounts struct {
	ok, unread, readOnly int
	refused              map[string]int
	wrote                map[string]int
}

// reSendBackNum is a number, an object id or a quoted value in a
// refusal, replaced to group refusals by cause.
var reSendBackNum = regexp.MustCompile(`"[^"]*"|\bs[0-9]+\b|-?[0-9]+(\.[0-9]+)?`)

// sendBackCause groups a refusal by op, code, path without indexes and
// message with its numbers and quoted values replaced.
func sendBackCause(op string, err error) string {
	var es cli.Errors
	var e *cli.Error
	switch {
	case errors.As(err, &es) && len(es) > 0:
		e = es[0]
	case errors.As(err, &e):
	default:
		return op + ": " + reSendBackNum.ReplaceAllString(err.Error(), "N")
	}
	path := regexp.MustCompile(`\[[0-9]+\]`).ReplaceAllString(e.Path, "[]")
	return op + ": " + e.Code + " " + path + ": " + reSendBackNum.ReplaceAllString(e.Message, "N")
}

// sendBackOps returns the identity ops of one slide as read --detail
// full shows it: text.set of every object's and table cell's html,
// object.set of every object's own fields, and slide.set_speaker_notes of its
// notes; each op's JSON with a label naming it.
func sendBackOps(t *testing.T, d *model.Deck, part string) ([]string, []string, error) {
	t.Helper()
	s, err := d.ReadSlide(part)
	if err != nil {
		return nil, nil, err
	}
	b, err := view.JSON(s, view.Options{Detail: "full"})
	if err != nil {
		return nil, nil, err
	}
	var shown struct {
		Objects []map[string]json.RawMessage `json:"objects"`
	}
	if err := json.Unmarshal(b, &shown); err != nil {
		return nil, nil, err
	}
	var ops, labels []string
	add := func(label string, op map[string]any) {
		j, err := cli.Marshal(op)
		if err != nil {
			t.Fatal(err)
		}
		ops, labels = append(ops, string(j)), append(labels, label)
	}
	for _, o := range shown.Objects {
		var id string
		if err := json.Unmarshal(o["id"], &id); err != nil {
			t.Fatal(err)
		}
		if h, ok := o["html"]; ok {
			add(id+" html", map[string]any{"op": "text.set", "at": id, "html": h})
		}
		if c, ok := o["cells"]; ok {
			var rows [][]map[string]json.RawMessage
			if err := json.Unmarshal(c, &rows); err != nil {
				t.Fatal(err)
			}
			for r, row := range rows {
				for k, cell := range row {
					if h, ok := cell["html"]; ok {
						at := id + "/row:" + strconv.Itoa(r+1) + "/cell:" + strconv.Itoa(k+1)
						add(at+" html", map[string]any{"op": "text.set", "at": at, "html": h})
					}
				}
			}
		}
		op := map[string]any{"op": "object.set", "at": id}
		for _, f := range sendBackFields {
			if v, ok := o[f]; ok {
				op[f] = v
			}
		}
		if len(op) > 2 {
			add(id+" fields", op)
		}
	}
	n, err := d.Notes(part)
	if err == nil && n.Shown {
		add(model.ShortName(part)+" notes", map[string]any{"op": "slide.set_speaker_notes", "at": model.ShortName(part), "html": n.HTML})
	}
	return ops, labels, nil
}

// planOf returns a plan holding ops.
func planOf(ops ...string) []byte {
	return []byte(`{"ops":[` + strings.Join(ops, ",") + `]}`)
}

// TestSendBackCorpus (PPTX_CORPUS) holds docs/contract.md section 7,
// "read never writes markup that apply refuses", and its section 10
// rule for values a file stores outside their range, on every corpus
// deck: for every object of every slide, read's html sent back with
// text.set (each table cell's too), read's own fields (--detail full)
// sent back with object.set and the slide's notes with
// slide.set_speaker_notes, each as a dry run, are accepted and write nothing.
// object.set on an object it does not edit (a graphic frame: a table,
// chart, SmartArt or OLE object, read-only by the contract) is counted
// apart. It logs the refusals and writes by cause.
func TestSendBackCorpus(t *testing.T) {
	files := corpustest.Files(testdeck.Corpus(t), os.Getenv("PPTX_CORPUS"))
	t.Parallel()
	res := corpustest.Run(t, files, func(t *testing.T, f corpustest.File, c *sendBackCounts) {
		c.refused, c.wrote = map[string]int{}, map[string]int{}
		p, err := opc.Open(f.Path)
		if err != nil {
			c.unread++
			return
		}
		defer p.Close()
		d, err := model.OpenDeck(p)
		if err != nil {
			c.unread++
			return
		}
		for _, part := range d.Slides {
			ops, labels, err := sendBackOps(t, d, part)
			if err != nil {
				c.unread++
				continue
			}
			if len(ops) == 0 {
				continue
			}
			got, err := Run(f.Path, planOf(ops...), Options{DryRun: true})
			if err == nil && len(got.Parts) == 0 {
				c.ok += len(ops)
				continue
			}
			// One at a time, to name each refusal and write.
			for i, op := range ops {
				kind := strings.Fields(labels[i])[1]
				got, err := Run(f.Path, planOf(op), Options{DryRun: true})
				switch {
				case err != nil && kind == "fields" && strings.Contains(err.Error(), "the object is read-only"):
					// A graphic frame: object.set refuses the object
					// itself, whatever the values (docs/contract.md).
					c.readOnly++
				case err != nil:
					cause := sendBackCause(kind, err)
					c.refused[cause]++
					t.Logf("refused: %s %s: %v\n%s", part, labels[i], err, op)
				case len(got.Parts) != 0:
					c.wrote[kind]++
					t.Logf("wrote %v: %s %s\n%s", got.Parts, part, labels[i], op)
				default:
					c.ok++
				}
			}
		}
	})
	var sum sendBackCounts
	sum.refused, sum.wrote = map[string]int{}, map[string]int{}
	for _, r := range res {
		sum.ok += r.Value.ok
		sum.unread += r.Value.unread
		sum.readOnly += r.Value.readOnly
		for k, v := range r.Value.refused {
			sum.refused[k] += v
		}
		for k, v := range r.Value.wrote {
			sum.wrote[k] += v
		}
	}
	var b strings.Builder
	for _, m := range []map[string]int{sum.refused, sum.wrote} {
		for _, k := range slices.Sorted(maps.Keys(m)) {
			fmt.Fprintf(&b, "\n  %6d  %s", m[k], k)
		}
		b.WriteString("\n  --")
	}
	t.Logf("%d decks: sent back unchanged %d, object.set on a read-only object (a graphic frame) %d, decks or slides unread %d; refused, then wrote, by cause:%s",
		len(files), sum.ok, sum.readOnly, sum.unread, b.String())
	if n := total(sum.refused) + total(sum.wrote); n != 0 {
		t.Errorf("%d ops of read's own values were refused or wrote", n)
	}
}

// total sums the counts of m.
func total(m map[string]int) int {
	n := 0
	for _, v := range m {
		n += v
	}
	return n
}
