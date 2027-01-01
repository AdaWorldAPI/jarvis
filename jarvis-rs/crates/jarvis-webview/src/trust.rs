//! Which pages may talk to Jarvis.
//!
//! Every page in a pane can reach the native message handler, including any
//! website. Only pages that Jarvis serves itself (`jarvis://localhost/...`)
//! may use it in full: its messages start shells and read files.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use wry::http::Uri;

/// Where the page that sent a message comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageOrigin {
    /// A panel, game or local plugin that Jarvis serves itself.
    Jarvis,
    /// Everything else: a website, `about:blank`, an unreadable address.
    External,
}

impl PageOrigin {
    /// Classify a page by its address. The host is compared as a whole, so
    /// `http://jarvis.localhost.example.com` is a website.
    pub fn of(uri: &Uri) -> Self {
        // WebView2 serves custom protocols as `http://<scheme>.<host>/`.
        // Elsewhere that address is an ordinary web server on this computer.
        let rewritten = cfg!(windows)
            && uri.scheme_str() == Some("http")
            && uri.host() == Some("jarvis.localhost");
        let native = uri.scheme_str() == Some("jarvis") && uri.host() == Some("localhost");

        if (native || rewritten) && uri.port().is_none() {
            Self::Jarvis
        } else {
            Self::External
        }
    }

    /// Classify a page by its address as text.
    pub fn of_url(url: &str) -> Self {
        url.parse::<Uri>()
            .map_or(Self::External, |uri| Self::of(&uri))
    }
}

/// Remembers whether one WebView has ever shown a website.
///
/// The sender's address alone is not enough: WebKitGTK reports the address
/// being *loaded*, so a website could start loading a Jarvis page and have its
/// own messages look like that page's. A WebView that has shown a website
/// therefore stays external until it is destroyed. Leaving a website with
/// Escape creates a new WebView.
#[derive(Debug, Clone, Default)]
pub(crate) struct PaneTrust {
    external: Arc<AtomicBool>,
}

impl PaneTrust {
    /// Record a page this WebView is about to show or has begun to show.
    pub(crate) fn note_page(&self, url: &str) {
        if PageOrigin::of_url(url) == PageOrigin::External && url != "about:blank" {
            self.external.store(true, Ordering::SeqCst);
        }
    }

    /// Whether this WebView has shown a website.
    pub(crate) fn is_external(&self) -> bool {
        self.external.load(Ordering::SeqCst)
    }

    /// Origin of a message sent from `uri` in this WebView.
    pub(crate) fn sender(&self, uri: &Uri) -> PageOrigin {
        if self.is_external() {
            PageOrigin::External
        } else {
            PageOrigin::of(uri)
        }
    }

    /// A website may not lead its WebView back into a Jarvis page.
    pub(crate) fn allows_navigation(&self, url: &str) -> bool {
        !(self.is_external() && PageOrigin::of_url(url) == PageOrigin::Jarvis)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PANEL: &str = "jarvis://localhost/terminal/index.html";

    #[test]
    fn own_pages_are_recognised() {
        assert_eq!(PageOrigin::of_url(PANEL), PageOrigin::Jarvis);
        assert_eq!(
            PageOrigin::of_url("jarvis://localhost/plugins/clock/index.html?a=1"),
            PageOrigin::Jarvis
        );
    }

    #[test]
    fn rewritten_address_counts_on_windows_only() {
        let expected = if cfg!(windows) {
            PageOrigin::Jarvis
        } else {
            PageOrigin::External
        };
        assert_eq!(
            PageOrigin::of_url("http://jarvis.localhost/terminal/index.html"),
            expected
        );
    }

    #[test]
    fn lookalikes_and_websites_are_external() {
        for url in [
            "https://example.com/",
            "https://example.com/jarvis://localhost/",
            "http://jarvis.localhost.example.com/",
            "http://jarvis.localhost:8080/",
            "http://jarvis.localhost@example.com/",
            "https://jarvis.localhost/",
            "jarvis://localhost.example.com/",
            "jarvis://localhost@example.com/",
            "jarvis://evil/",
            "about:blank",
            "file:///etc/passwd",
            "",
        ] {
            assert_eq!(PageOrigin::of_url(url), PageOrigin::External, "{url}");
        }
    }

    #[test]
    fn a_pane_that_showed_a_website_stays_external() {
        let trust = PaneTrust::default();
        let panel: Uri = PANEL.parse().unwrap();

        trust.note_page("about:blank");
        trust.note_page(PANEL);
        assert_eq!(trust.sender(&panel), PageOrigin::Jarvis);
        assert!(trust.allows_navigation(PANEL));

        trust.note_page("https://example.com/");
        trust.note_page(PANEL);
        assert_eq!(trust.sender(&panel), PageOrigin::External);
        assert!(!trust.allows_navigation(PANEL));
        assert!(trust.allows_navigation("https://example.org/"));
    }

    #[test]
    fn a_foreign_frame_in_an_own_pane_is_external() {
        let trust = PaneTrust::default();
        trust.note_page(PANEL);
        let frame: Uri = "https://example.com/ad".parse().unwrap();
        assert_eq!(trust.sender(&frame), PageOrigin::External);
    }
}
