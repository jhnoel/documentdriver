package ops

import (
	"strings"

	"github.com/jhnoel/documentdriver/internal/docx/build"
	"github.com/jhnoel/documentdriver/internal/docx/html"
	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/docx/span"
)

// text.insert's html: text and new notes at an insertion point. The text
// is what with would insert; each <footnote> or <endnote> is a reference
// run there and a new note (noteWriter). Formatting, links, equations,
// images and placeholders are refused: they are paragraph.replace's.

// htmlPiece is one piece of text.insert's html: text (tabs and line
// breaks as "\t" and "\n") or a new note's body and kind.
type htmlPiece struct {
	text string
	note []html.Atom
	kind build.NoteKind
	// isNote tells an empty note from text.
	isNote bool
}

// insertPieces parses text.insert's html into pieces, refusing whatever
// is not text, a line break, a tab, a footnote or an endnote.
func insertPieces(s string) ([]htmlPiece, error) {
	c, err := parseParagraphHTML(s)
	if err != nil {
		return nil, parseRejection(err, "html")
	}
	if c.Attrs != nil {
		return nil, reject("invalid_operation", "html", "text.insert html is inline content: text, <footnote> and <endnote>, not a <%s>; paragraph.insert adds a paragraph", c.Attrs.Tag)
	}
	var out []htmlPiece
	var text strings.Builder
	flush := func() {
		if text.Len() > 0 {
			out = append(out, htmlPiece{text: text.String()})
			text.Reset()
		}
	}
	for _, a := range c.Atoms {
		switch {
		case a.Link.OK:
			return nil, reject("invalid_operation", "html<a>", "text.insert html holds text, <footnote> and <endnote> only; write a link with paragraph.replace")
		case a.Kind == html.AtomChar && a.Fmt == html.Fmt{}:
			text.WriteString(a.Text)
		case a.Kind == html.AtomChar:
			return nil, reject("invalid_operation", "html", "text.insert html holds text, <footnote> and <endnote> only: its text takes the formatting with's would; format it with text.format, or write formatted content with paragraph.replace")
		case a.Kind == html.AtomTab:
			text.WriteByte('\t')
		case a.Kind == html.AtomBr && a.Br == html.BrLine:
			text.WriteByte('\n')
		case a.Kind == html.AtomNote:
			flush()
			out = append(out, htmlPiece{note: a.Body, kind: build.KindOf(a.Endnote), isNote: true})
		default:
			return nil, reject("invalid_operation", "html", "text.insert html holds text, line breaks, <footnote> and <endnote> only; write an equation, a page or column break or other content with paragraph.replace")
		}
	}
	flush()
	for _, p := range out {
		if err := checkWith("html", p.text); err != nil {
			return nil, err
		}
	}
	return out, nil
}

// insertPieces inserts pieces at final-view character point of t's
// paragraph: the text wearing the run properties of the text before the
// point (else after it), as insertText gives them, and each new note's
// reference, as one insertion. No pieces write nothing. A point that
// cannot be isolated is refused at field, the field that placed it; text
// with U+FFFC, an object's character, at html.
func (env *Env) insertPieces(t *textTarget, point int, pieces []htmlPiece, field string) error {
	if len(pieces) == 0 {
		return nil
	}
	for _, p := range pieces {
		if strings.Contains(p.text, model.ObjectChar) {
			return reject("operation_failed", "html", "blocked in paragraph %s: html holds U+FFFC, which stands for an equation or other object — text.insert cannot create one", t.id)
		}
	}
	para := span.Read(t.p)
	like := typingRPr(para, point, false)
	off, err := para.Point(model.Current, point)
	if err != nil {
		return err
	}
	if err := rubyGuard(para, t.id, span.Span{Para: t.p, Start: off, End: off}, field); err != nil {
		return err
	}
	write := env.noteWriter(t.part, t.p, t.id)
	runs := make([]runPiece, 0, len(pieces))
	for _, p := range pieces {
		if !p.isNote {
			runs = append(runs, runPiece{text: p.text})
			continue
		}
		n, err := write(p.kind, p.note)
		if err != nil {
			return buildRejection(err, "html")
		}
		runs = append(runs, runPiece{note: &n})
	}
	return env.insertRuns(t, off, env.anchorDirection(t, para, point), runs, like, true, field)
}
