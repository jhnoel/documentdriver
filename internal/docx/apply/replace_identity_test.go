package apply

import (
	"bytes"
	"errors"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/create"
	"github.com/jhnoel/documentdriver/internal/laws"
	"github.com/jhnoel/documentdriver/internal/repo"
)

// tableDoc writes a document create made with a paragraph, a table of
// two rows of two cells (one with a link and bold text) and a closing
// paragraph, and returns its path.
func tableDoc(t *testing.T) string {
	t.Helper()
	out, err := create.Build(`<p>Intro <b>bold</b> and <a href="http://t.example/">a link</a>.</p>` +
		`<table><tr><td><p>A1</p></td><td><p>B1 <i>it</i></p></td></tr><tr><td><p>A2</p><p>A2 second</p></td><td><p>B2</p></td></tr></table><p>Outro</p>`)
	if err != nil {
		t.Fatal(err)
	}
	path := filepath.Join(t.TempDir(), "table.docx")
	if err := os.WriteFile(path, out, 0o600); err != nil {
		t.Fatal(err)
	}
	return path
}

// markupIDs are the paragraph ids read's markup of the document at path
// shows, in order.
func markupIDs(t *testing.T, path string) []string {
	t.Helper()
	var ids []string
	for _, m := range regexp.MustCompile(`<(?:p|h[1-6]) id="([0-9A-F]{8}(?:~\d+)?)"`).FindAllStringSubmatch(readMarkup(t, path), -1) {
		ids = append(ids, m[1])
	}
	return ids
}

// TestReplaceIdentityTrack: paragraph.replace of a paragraph with read's
// own markup is a no-op in track mode whenever it is one in direct mode:
// no revision, no part changed, the file untouched. Every paragraph read
// shows of the rich fixture, a table fixture (body and cell paragraphs)
// and a header and footer fixture; on the last two every paragraph is a
// no-op in both modes. A refusal is only for the target (operation_failed
// at the address), in both modes alike.
func TestReplaceIdentityTrack(t *testing.T) {
	root, err := repo.Root()
	if err != nil {
		t.Fatal(err)
	}
	ins := []struct {
		path string
		all  bool
	}{{filepath.Join(root, "testdata", "docx", "rich.docx"), false}, {tableDoc(t), true}, {chromeParagraphsDoc(t), true}}
	for _, in := range ins {
		name := filepath.Base(in.path)
		ids := markupIDs(t, in.path)
		markup := paragraphMarkup(t, in.path, ids)
		noops := 0
		for _, id := range ids {
			m, ok := markup[id]
			if !ok {
				continue
			}
			outcome := map[string]string{}
			for _, mode := range []string{laws.Direct, laws.Track} {
				path := laws.Private(t, in.path)
				before, err := os.ReadFile(path) //nolint:gosec // G304: the test's own copy
				if err != nil {
					t.Fatal(err)
				}
				r, err := runText(path, opsText(t, path, mode, replaceOp(id, m)), Options{View: viewOpt})
				if err != nil {
					t.Fatal(err)
				}
				switch {
				case r.Outcome == Rejected:
					outcome[mode] = "refused"
					if r.Diagnostic.Code != "operation_failed" || r.Diagnostic.Path != "ops[0].at" {
						t.Errorf("%s %s %s: read's markup refused: %+v\n%s", name, id, mode, r.Diagnostic, m)
					}
				case len(r.Parts) == 0 && len(r.Changed) == 0:
					outcome[mode] = "no-op"
				default:
					outcome[mode] = "wrote"
					if mode == laws.Track || in.all {
						t.Logf("%s %s %s: changed %v:\n%s", name, id, mode, r.Parts, r.Markup[id])
					}
				}
				if after, err := os.ReadFile(path); err != nil || !bytes.Equal(before, after) { //nolint:gosec // G304: the test's own copy
					t.Errorf("%s %s %s: the review changed the file (%v)", name, id, mode, err)
				}
			}
			switch {
			case outcome[laws.Direct] == "no-op" && outcome[laws.Track] == "no-op":
				noops++
			case outcome[laws.Direct] == "no-op" || in.all:
				t.Errorf("%s %s: read's markup sent back: direct %s, track %s:\n%s", name, id, outcome[laws.Direct], outcome[laws.Track], m)
			case outcome[laws.Direct] != outcome[laws.Track] && outcome[laws.Direct] == "refused":
				t.Errorf("%s %s: refused directly only: track %s", name, id, outcome[laws.Track])
			}
		}
		if noops == 0 || in.all && noops != len(ids) {
			t.Errorf("%s: %d of %d paragraphs sent back as a no-op in both modes", name, noops, len(ids))
		}
		t.Logf("%s: %d paragraphs, %d no-ops in both modes", name, len(ids), noops)
	}
}

// TestReplaceTrackStillRevises: a track-mode paragraph.replace that
// changes anything (a letter, a format, the style) still records the
// change as the author's deletion and insertion or property change.
func TestReplaceTrackStillRevises(t *testing.T) {
	in := tableDoc(t)
	ids := markupIDs(t, in)
	// A style change alone keeps the content (paragraph.replace keeps
	// what read shows unchanged) and is a w:pPrChange, which read's
	// markup does not show: it is checked in document.xml.
	for _, c := range []struct {
		html, want string
		xml        bool
	}{
		{`Intro <b>bold</b> and <a href="http://t.example/">a link</a>!`, "<ins", false},
		{`Intro bold and <a href="http://t.example/">a link</a>.`, "<ins", false},
		{`<h1>Intro <b>bold</b> and <a href="http://t.example/">a link</a>.</h1>`, `<w:pPrChange `, true},
	} {
		path := laws.Private(t, in)
		r := commit(t, path, opsText(t, path, laws.Track, replaceOp(ids[0], c.html)))
		if r.Outcome != Committed {
			t.Fatalf("%s: %s %+v", c.html, r.Outcome, r.Diagnostic)
		}
		if c.xml {
			if x := documentXML(t, path); !strings.Contains(x, c.want) || !strings.Contains(x, `w:val="Heading1"`) {
				t.Errorf("%s: no property change recorded:\n%s", c.html, x[:min(len(x), 1200)])
			}
		} else if m := readMarkup(t, path); !regexp.MustCompile(regexp.QuoteMeta(c.want)).MatchString(m) {
			t.Errorf("%s: no revision recorded:\n%s", c.html, m[:min(len(m), 600)])
		}
	}
	if err := runPlan(in, filepath.Join(t.TempDir(), "out.docx"), laws.Track, replaceOp("0FFFFFF0", "x")); !errors.As(err, new(refusal)) {
		t.Errorf("an unknown id: %v, want a refusal", err)
	}
}

// TestReplaceTrackLaws runs paragraph.replace's text value laws in track
// mode on the header and footer paragraphs: identity (read's text sent
// back writes nothing, the law this mode broke), inverse, untargeted,
// atomicity and sequencing.
func TestReplaceTrackLaws(t *testing.T) {
	s := chromeTextSuite()
	s.Name += " (track)"
	s.Apply = func(src, dst string, ops []laws.Op) error {
		var list []string
		for _, o := range ops {
			list = append(list, o.(string))
		}
		return applyInPlace(src, dst, laws.Track, list)
	}
	var rep laws.Report
	s.Check(t, chromeParagraphsDoc(t), 1, &rep)
	if rep.Targets != 5 || rep.IdentityPlans != 1 || rep.InverseOK != 5 {
		t.Errorf("the laws did not exercise every header and footer paragraph: %s", rep)
	}
	t.Logf("%s", rep)
}
