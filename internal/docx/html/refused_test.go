package html

import (
	"encoding/json"
	"os"
	"path/filepath"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/math"
)

// refusedRow is a row of testdata/refused.json: an html input the
// contract refuses, by one of its sentences (refusalSentences), on the
// surfaces named: t the HTML5 parse, f an operation's html
// (ParseFragment), d a whole document (create, ParseDocument).
type refusedRow struct {
	Sentence string `json:"sentence"`
	Surfaces string `json:"surfaces"`
	Input    string `json:"input"`
}

// refusalSentences are the sentences of docs/contract.md the rows of
// testdata/refused.json follow, by the rows' key.
var refusalSentences = map[string]string{
	"parse-error": `§7 "A tokenizer parse error refuses the plan"`,
	"misnested":   `§7 "Unknown things are refused: … misnested tags, repairs that would move or duplicate content"`,
	"unknown":     `§7 "Unknown things are refused, never dropped or guessed: an element or attribute that is not in" the docx dialect`,
	"mathml":      `§7 "Equations are <equation display="inline|block">LaTeX</equation>"`,
	"handler":     `§7 "Unknown things are refused: … event handlers"`,
	"style":       `§7 "Unknown things are refused: … a style property the format cannot store"; "Style properties"`,
	"link":        `§7 "a target html refuses (a scheme other than http, https, mailto and tel)"`,
	"inline":      `§7 docx create: "any inline content, goes inside a <p> (a top-level one is refused)"`,
	"image":       `§4 create: "images (<img> whose src is a data: URL …)"; "so is an image whose src is read's asset address"`,
}

// TestRefusedHTML: each surface's parser refuses the html the contract
// refuses on it. The code and the field an agent sees are asserted over
// the same rows by apply's TestRefusedHTMLInPlans and create's
// TestRefusedHTMLDocuments.
func TestRefusedHTML(t *testing.T) {
	b, err := os.ReadFile(filepath.Join("testdata", "refused.json"))
	if err != nil {
		t.Fatal(err)
	}
	var rows []refusedRow
	if err := json.Unmarshal(b, &rows); err != nil {
		t.Fatal(err)
	}
	counts := map[string]int{}
	for _, r := range rows {
		cite := refusalSentences[r.Sentence]
		if cite == "" || r.Surfaces == "" {
			t.Errorf("%q: no sentence %q or no surface", r.Input, r.Sentence)
			continue
		}
		for _, s := range r.Surfaces {
			var err error
			switch s {
			case 't':
				_, err = parseHTML(r.Input, false)
			case 'f':
				_, err = ParseFragment(r.Input, math.LaTeXToOMML)
			case 'd':
				_, err = ParseDocument(r.Input, math.LaTeXToOMML)
			default:
				t.Errorf("%q: surface %q", r.Input, s)
				continue
			}
			counts[r.Sentence]++
			if err == nil {
				t.Errorf("%s: accepted on surface %c: %s", cite, s, r.Input)
			}
		}
	}
	for key := range refusalSentences {
		if counts[key] == 0 {
			t.Errorf("no row follows %q", key)
		}
	}
	t.Logf("%d inputs, refusals by sentence %v", len(rows), counts)
}
