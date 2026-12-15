package text

import (
	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/linkurl"
)

// checkNewLink returns nil when href may be the target of a run's click
// hyperlink: a target linkurl.Allowed takes (http, https, mailto or
// tel), or one an external hyperlink of the text body being replaced
// already targets, which is kept whatever it is (rulings R4). Any other
// target is new and refused (rulings F3; a target with no scheme, such
// as a relative or drive path, included): invalid_operation at html,
// which the operation's path completes.
func (b *builder) checkNewLink(href string) error {
	if linkurl.Allowed(href) || b.storedLink(href) {
		return nil
	}
	e := cli.Errorf(cli.CodeInvalidOperation, "html", "<a href=%q>: a new link target must be an http, https, mailto or tel URL; a target with no scheme (a relative, drive or UNC path) is refused", href)
	e.Hint = "send a link the text body already has as read shows it, or use an http, https, mailto or tel URL"
	return e
}

// storedLink reports whether an a:hlinkClick of the body being replaced
// names an external hyperlink relationship whose target is href.
func (b *builder) storedLink(href string) bool {
	if b.ctx == nil {
		return false
	}
	for _, id := range linkIDs(b.body) {
		if target, ext, ok := b.ctx.Link(id); ok && ext && target == href {
			return true
		}
	}
	return false
}
