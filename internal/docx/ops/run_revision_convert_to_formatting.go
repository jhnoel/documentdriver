package ops

import (
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/revise"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// ConvertRevisionsToFormatting is revision.convert_to_formatting (docxdriver's convert_revisions_to_formatting).
type ConvertRevisionsToFormatting struct {
	At     *RevisionScope  "json:\"at\" default:\"null\" doc:\"One revision (`revision:7`), or the paragraphs whose revisions are converted. Not with `all`.\""
	All    bool            `json:"all,omitzero" default:"false" doc:"Every revision of the document."`
	Author *RevisionAuthor `json:"author" default:"null" doc:"Only this author's revisions (with all or paragraphs)."`
}

// opRevisionConvertToFormatting is revision.convert_to_formatting's entry in the operation table.
var opRevisionConvertToFormatting = OpDef{
	Name: "revision.convert_to_formatting", Oracle: "convert_revisions_to_formatting", New: func() Spec { return &ConvertRevisionsToFormatting{} },
	Moved: "`at` / `all` / `author` ← `target`, `at`",
	Rules: convertRules, Track: Untracked, Direct: Same,
}

// Run settles the selected revisions into amendment formatting
// (revisions.rs convert_to_formatting): insertions underlined, deletions
// struck through and live again, paragraph marks and rows kept unmarked,
// property changes accepted (revise.Convert). A revision address converts
// the one revision it names (revisionAt, as revision.accept and
// revision.reject resolve it: the revision read lists under that number,
// "N" or "N~k", in the body, a header or footer, or a footnote or
// endnote read shows; none is not_found, only in notes read does not
// show operation_failed; docxdriver
// converts every revision with the id and writes the file when there is
// none). With all (or an author alone), the other stories all covers
// are converted too, as revision.accept and revision.reject settle them
// (revisionStoryParts: the headers and footers the sections use, the
// footnotes and endnotes; docxdriver 0.5.2 leaves the notes). It writes
// no revision, so both change modes run it alike.
func (o *ConvertRevisionsToFormatting) Run(env *Env) error {
	main, x, err := env.Main()
	if err != nil {
		return err
	}
	if o.At != nil && o.At.ID != "" {
		part, px, rev, err := env.revisionAt(env.ReadModel(), main, x, o.At.ID)
		if err != nil {
			return err
		}
		_, err = revise.Convert(env.Story(part, revise.Scope(px)), revise.Scope(px), revise.ConvertOptions{Select: func(n *tree.Node) bool { return n == rev }})
		return err
	}
	var opt revise.ConvertOptions
	if o.Author != nil {
		author := string(*o.Author)
		opt.Select = func(n *tree.Node) bool { return model.AttrOr(n, "author") == author }
	}
	if o.At != nil && o.At.Paragraphs != nil {
		opt.Paragraphs = map[*tree.Node]bool{}
		for _, a := range o.At.Paragraphs {
			p, _, err := env.paragraph(a)
			if err != nil {
				return err
			}
			opt.Paragraphs[p] = true
		}
	}
	if _, err := revise.Convert(env.Story(main, revise.Scope(x)), revise.Scope(x), opt); err != nil {
		return err
	}
	if opt.Paragraphs != nil {
		return nil
	}
	parts, err := env.revisionStoryParts(env.ReadModel(), x)
	if err != nil {
		return err
	}
	for _, part := range parts {
		px, ok := env.part(part)
		if !ok {
			continue
		}
		// The part is opened as a region only when it has something
		// to convert, so that an untouched part stays undeclared.
		if !hasRevision(revise.Scope(px), opt.Select) {
			continue
		}
		if _, err := revise.Convert(env.Story(part, revise.Scope(px)), revise.Scope(px), opt); err != nil {
			return err
		}
	}
	return nil
}

// hasRevision reports whether scope holds a revision element sel picks.
func hasRevision(scope *tree.Node, sel func(*tree.Node) bool) bool {
	return model.Descendants(scope, func(n *tree.Node) bool {
		return model.IsElement(n) && model.IsW(n, n.Local()) && revisionLocal[n.Local()] && (sel == nil || sel(n))
	}) != nil
}

var revisionLocal = map[string]bool{
	"ins": true, "del": true, "moveFrom": true, "moveTo": true, "rPrChange": true, "pPrChange": true,
	"sectPrChange": true, "tblPrChange": true, "trPrChange": true, "tcPrChange": true, "tblGridChange": true,
	"numberingChange": true, "cellIns": true, "cellDel": true, "cellMerge": true,
}
