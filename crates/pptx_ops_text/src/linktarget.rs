use crate::*;
use gostd::fmt::q;

impl Builder {
    /// checkNewLink returns nil when href may be the target of a run's click
    /// hyperlink: a target linkurl.Allowed takes (http, https, mailto or
    /// tel), or one an external hyperlink of the text body being replaced
    /// already targets, which is kept whatever it is (rulings R4). Any other
    /// target is new and refused (rulings F3; a target with no scheme, such
    /// as a relative or drive path, included): invalid_operation at html,
    /// which the operation's path completes.
    pub(crate) fn check_new_link(&self, href: &str) -> std::result::Result<(), gostd::Error> {
        if linkurl::allowed(href) || self.stored_link(href) {
            return Ok(());
        }
        let e = cli::err!(
            cli::CODE_INVALID_OPERATION,
            "html",
            "<a href={}>: a new link target must be an http, https, mailto or tel URL; a target with no scheme (a relative, drive or UNC path) is refused",
            q(href)
        );
        Err(e.with_hint("send a link the text body already has as read shows it, or use an http, https, mailto or tel URL").into())
    }

    /// storedLink reports whether an a:hlinkClick of the body being replaced
    /// names an external hyperlink relationship whose target is href.
    pub(crate) fn stored_link(&self, href: &str) -> bool {
        let Some(ctx) = &self.ctx else {
            return false;
        };
        link_ids(self.body)
            .iter()
            .any(|id| matches!(ctx.link(id), Some((target, true)) if target == href))
    }
}
