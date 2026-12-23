package apply

import (
	"os"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/read"
)

// twoForms is an mc:AlternateContent outside a run, holding choice and
// fallback.
func twoForms(choice, fallback string) string {
	return `<mc:AlternateContent><mc:Choice Requires="wps">` + choice + `</mc:Choice><mc:Fallback>` + fallback + `</mc:Fallback></mc:AlternateContent>`
}

// notesAt are the addresses of the notes of the document at path whose
// reason holds text.
func notesAt(t *testing.T, path, text string) string {
	t.Helper()
	var at []string
	notes, _ := readObject(t, path, "document")["notes"].([]any)
	for _, n := range notes {
		o := n.(read.Object)
		if reason, _ := o["reason"].(string); strings.Contains(reason, text) {
			s, _ := o["at"].(string)
			at = append(at, s)
		}
	}
	return strings.Join(at, " ")
}

// TestOtherFormsAreLeftAlone: content stored in a form read leaves out is
// named in a note, and no operation changes it: its paragraphs have no
// address, and neither a replacement in the whole body nor the settling
// of every revision reaches it. A text box in each form is shown once.
func TestOtherFormsAreLeftAlone(t *testing.T) {
	hidden := []string{
		boxPara("00000011", "Hidden Acme", annInserted("31", "new")),
		boxPara("00000012", "Only Acme", ""),
		`<w:r><w:t>Hidden Acme</w:t></w:r>` + annInserted("32", "new"),
		boxPara("00000013", "Hidden Acme", ""),
	}
	body := boxPara("00000001", "First Acme", "") +
		twoForms(hidden[0], boxPara("00000021", "Shown Acme", annInserted("41", "new"))) + twoForms(hidden[1], "") +
		boxPara("00000002", "Host", twoForms(hidden[2], `<w:r><w:t>Shown</w:t></w:r>`)) +
		boxPara("00000003", "Boxes", twoForms(twoCopies(1, hidden[3], ""), twoCopies(2, boxPara("00000023", "Shown Acme", ""), ""))) +
		boxPara("00000004", "Last", "")
	path := writeDocxNS(t, boxNS, body)
	if got := notesAt(t, path, "several forms"); got != "word/document.xml 00000002 00000003" {
		t.Errorf("notes at %s", got)
	}
	markup, _ := readObject(t, path, "document")["markup"].(string)
	if strings.Contains(markup, "Hidden") || strings.Count(markup, "<aside") != 1 {
		t.Errorf("read shows a form it should leave out: %s", markup)
	}
	for _, mode := range []string{"track", "direct"} {
		for _, op := range []string{
			`{"op":"text.revise","all":true,"edits":[{"select":"Acme","with":"Zed","all":true}]}`,
			`{"op":"revision.accept","all":true}`, `{"op":"revision.reject","all":true}`,
			`{"op":"revision.convert_to_formatting","all":true}`,
		} {
			r, err := runText(path, opsText(t, path, mode, "["+op+"]"), Options{View: viewOpt})
			if err != nil || r.Outcome == Rejected {
				t.Errorf("%s %s: %v %+v", mode, op, err, r)
				continue
			}
			out := string(zipEntries(t, r.Snapshot)["word/document.xml"])
			for _, h := range hidden {
				if !strings.Contains(out, h) {
					t.Errorf("%s %s changed %s", mode, op, h)
				}
			}
		}
		for _, id := range []string{"00000011", "00000012", "00000013"} {
			for _, op := range []string{
				`{"op":"text.replace","at":"` + id + `","select":"Acme","with":"Zed"}`,
				`{"op":"paragraph.delete","at":["` + id + `"]}`,
				`{"op":"paragraph.format","at":"` + id + `","alignment":"center"}`,
				`{"op":"paragraph.insert","at":"` + id + `","position":"after","html":"<p>n</p>"}`,
				`{"op":"revision.accept","at":["` + id + `"]}`,
			} {
				r, err := runText(path, opsText(t, path, mode, "["+op+"]"), Options{View: viewOpt})
				if err != nil {
					t.Fatal(err)
				}
				if r.Outcome != Rejected || r.Diagnostic.Code != "not_found" {
					t.Errorf("%s %s: %+v, want not_found", mode, op, r.Diagnostic)
				}
			}
		}
	}
}

// TestCommentTextBox: the words of a text box in a comment are in the
// comment's text once, a note says no operation changes them, and none
// does.
func TestCommentTextBox(t *testing.T) {
	src := writeDocxNS(t, boxNS, boxPara("00000001", "Host", ""))
	r, err := runText(src, opsText(t, src, "direct", `[{"op":"comment.add","at":"00000001","text":"c"}]`), Options{View: viewOpt})
	if err != nil || r.Outcome == Rejected {
		t.Fatalf("%v %+v", err, r)
	}
	if err := os.WriteFile(src, r.Snapshot, 0o600); err != nil {
		t.Fatal(err)
	}
	boxed := boxPara("0000000B", "Boxed Acme", "")
	path := withPart(t, src, t.TempDir(), "word/comments.xml", `<w:comments `+boxNS+`><w:comment w:id="0" w:author="Ann" w:initials="A">`+
		boxPara("0000000A", "Said ", twoCopies(1, boxed, boxed))+`</w:comment></w:comments>`)
	if got := notesAt(t, path, "text box"); got != "comment:0" {
		t.Errorf("notes at %q", got)
	}
	comments, _ := readObject(t, path, "document")["comments"].([]any)
	if len(comments) != 1 || comments[0].(read.Object)["root"].(read.Object)["text"] != "Said Boxed Acme" {
		t.Errorf("comments: %v", comments)
	}
	for _, mode := range []string{"track", "direct"} {
		for _, id := range []string{"0000000B", "0000000B~2"} {
			r, err := runText(path, opsText(t, path, mode, `[{"op":"text.replace","at":"`+id+`","select":"Acme","with":"Zed"}]`), Options{View: viewOpt})
			if err != nil {
				t.Fatal(err)
			}
			if r.Outcome != Rejected || r.Diagnostic.Code != "not_found" || !strings.Contains(r.Diagnostic.Message, "comment") {
				t.Errorf("%s %s: %+v, want not_found naming the comment", mode, id, r.Diagnostic)
			}
		}
	}
}
