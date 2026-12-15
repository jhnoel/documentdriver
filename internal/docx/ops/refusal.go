package ops

import (
	"errors"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/docx/revise"
	"github.com/jhnoel/documentdriver/internal/docx/span"
)

// Explained returns the Explain text of the first cli.Explainer in
// err's chain, and whether there is one.
func Explained(err error) (string, bool) {
	if x, ok := errors.AsType[cli.Explainer](err); ok {
		return x.Explain(), true
	}
	return "", false
}

// FaultText returns what err says is wrong with a part, for a refusal's
// detail (cli.Explain).
func FaultText(err error) string { return cli.Explain(err) }

// Unreadable returns an unreadable_target refusal (docs/contract.md
// section 10) at field, the field whose value names the unreadable
// thing, or "" when the operation needs a part none of its fields names
// (path ops[n]). msg says in plan terms what the operation cannot do;
// detail says what is wrong with the part, in the document's names.
func Unreadable(field, msg, detail string) *Rejection {
	return &Rejection{Code: "unreadable_target", Field: field, Msg: msg, Detail: detail}
}

// rootFault is the detail for part when reading it failed with err, or
// parsed (err nil) without the root element root (a qualified name).
func rootFault(part string, err error, root string) string {
	if err != nil {
		return FaultText(err)
	}
	return strings.TrimPrefix(part, "/") + " has no " + root + " root"
}

// anchorField is the field a refusal about where a selection or
// insertion point falls is at: select when the operation has one (it
// places the point), else at (the whole paragraph, or its start or end).
func anchorField(sel *string) string {
	if sel != nil {
		return "select"
	}
	return "at"
}

// refuseAt returns a refusal of code at field whose detail is detail.
func refuseAt(code, field, msg, detail string) *Rejection {
	return &Rejection{Code: code, Field: field, Msg: msg, Detail: detail}
}

// deletionFault says in document terms why a paragraph's content
// cannot be deleted as a tracked change (revise.ContentBlocker and
// Reviser.DeleteContent), for a refusal's detail.
func deletionFault(err error) string {
	if errors.Is(err, revise.ErrStructuredTag) {
		return "the paragraph holds a content control (w:sdt), whose content the tool cannot mark deleted unambiguously; remove the control first"
	}
	return FaultText(err)
}

// isolationFault says in document terms why a span end cannot become an
// element boundary (span's isolation errors), for a refusal's detail.
func isolationFault(err error) string {
	switch {
	case errors.Is(err, span.ErrBareText):
		return "an end falls inside text that is not in a run (w:r)"
	case errors.Is(err, span.ErrAlternateContent):
		return "an end falls inside alternative content (mc:AlternateContent)"
	case errors.Is(err, span.ErrNestedLeaf):
		return "an end falls inside text nested below its run (w:r)"
	case errors.Is(err, span.ErrUnknown):
		return "an end falls inside content the tool does not know, which it preserves as it is"
	case errors.Is(err, span.ErrRunOrder):
		return "an end splits a run (w:r) whose properties (w:rPr) follow its content"
	}
	return err.Error()
}
