package ops

import (
	"errors"
	"strconv"
	"strings"

	"github.com/jhnoel/documentdriver/internal/docx/model"
	"github.com/jhnoel/documentdriver/internal/ooxml/tree"
)

// Stories a paragraph address may resolve into besides the main
// document's body. An operation names the ones it takes; a paragraph of
// another story is refused by name (operation_failed), never not_found.
type stories uint8

const (
	// storyChrome is a header or footer.
	storyChrome stories = 1 << iota
	// storyNote is a footnote or endnote.
	storyNote
	// storyComment is a comment.
	storyComment
	// anyStory is every story text and bookmark operations take.
	anyStory = storyChrome | storyNote | storyComment
)

// storyOf names the kind of story paragraph p is in, from the root of
// its part (a header, footer, footnote, endnote or comment), and
// reports false for one of none of them.
func storyOf(p *tree.Node) (stories, string, bool) {
	for a := p; a != nil; a = a.Parent() {
		switch {
		case model.IsW(a, "hdr"):
			return storyChrome, "a header", true
		case model.IsW(a, "ftr"):
			return storyChrome, "a footer", true
		case model.IsW(a, "footnote"):
			return storyNote, "a footnote", true
		case model.IsW(a, "endnote"):
			return storyNote, "an endnote", true
		case model.IsW(a, "comment"):
			return storyComment, "a comment", true
		}
	}
	return 0, "", false
}

// textParagraph resolves a paragraph address for a text or bookmark
// operation: a body paragraph, or a paragraph of any other story
// (storyParagraph with anyStory).
func (env *Env) textParagraph(at ParagraphAddress) (part string, p *tree.Node, id string, err error) {
	return env.storyParagraph(at, anyStory, "")
}

// storyParagraph resolves a paragraph address: a body paragraph
// (env.paragraph), or else a paragraph of another story (headers,
// footers, footnotes, endnotes, comments) by its stored w14:paraId, as
// read shows it; "~n" picks the n-th of several sharing the id, and an
// alias resolves to the id it names (a paragraph an earlier operation
// inserted into a header has one). A paragraph of a story outside
// allow is refused with operation_failed naming the story and op; an
// address found nowhere keeps the body lookup's not_found.
func (env *Env) storyParagraph(at ParagraphAddress, allow stories, op string) (part string, p *tree.Node, id string, err error) {
	p, id, err = env.paragraph(at)
	if err == nil {
		return env.WS.DocumentPart(), p, id, nil
	}
	var r *Rejection
	if !errors.As(err, &r) || strings.Contains(r.Msg, "joined") {
		return "", nil, "", err
	}
	want := strings.ToUpper(string(at))
	if at.IsAlias() {
		v, aerr := env.WS.Registry().Alias(strings.TrimPrefix(string(at), "$"))
		if aerr != nil {
			return "", nil, "", err
		}
		want = strings.ToUpper(v)
	}
	base, nth := want, 1
	if b, n, ok := strings.Cut(want, "~"); ok {
		k, convErr := strconv.Atoi(n)
		if convErr != nil || k < 2 {
			return "", nil, "", err
		}
		base, nth = b, k
	}
	parts, perr := env.WS.StoryParts()
	if perr != nil {
		return "", nil, "", err
	}
	seen := 0
	for _, name := range parts {
		if name == env.WS.DocumentPart() {
			continue
		}
		doc, terr := env.WS.Tree(name)
		if terr != nil || doc.Root() == nil {
			continue
		}
		var found *tree.Node
		doc.Root().Walk(func(n *tree.Node) bool {
			if found != nil {
				return false
			}
			if model.IsW(n, "p") {
				if v, ok := model.Attr(n, "paraId"); ok && strings.ToUpper(v) == base {
					seen++
					if seen == nth {
						found = n
					}
				}
			}
			return found == nil
		})
		if found == nil {
			continue
		}
		if kind, label, ok := storyOf(found); ok && allow&kind == 0 {
			return "", nil, "", reject("operation_failed", "at", "paragraph %s is in %s; %s takes paragraphs of the body%s", want, label, op, storyList(allow))
		}
		if herr := hiddenParagraph(found, want); herr != nil {
			return "", nil, "", herr
		}
		return name, found, want, nil
	}
	return "", nil, "", err
}

// storyList names the stories in allow, as the tail of a refusal
// (", headers and footers").
func storyList(allow stories) string {
	var names []string
	if allow&storyChrome != 0 {
		names = append(names, "headers", "footers")
	}
	if allow&storyNote != 0 {
		names = append(names, "footnotes", "endnotes")
	}
	if allow&storyComment != 0 {
		names = append(names, "comments")
	}
	switch len(names) {
	case 0:
		return " only"
	case 1:
		return " and " + names[0]
	}
	return ", " + strings.Join(names[:len(names)-1], ", ") + " and " + names[len(names)-1]
}
