//! Where the app's webviews may go, and which links leave the app.
//!
//! The main window and the manual window show the app's own pages and
//! nothing else. The frontend opens web and e-mail links with the system's
//! browser or mail client, but only for the clicks it sees: a link the
//! webview followed by itself (a middle click, its own "Open Link") loaded
//! the URL in the app's window, and on Linux a `mailto:` link replaced the
//! whole app with "The URL can't be shown". Every navigation of a webview
//! now goes through [`allowed_navigation`] first, and every link the
//! frontend opens goes through [`open_external`]: both hand on only what
//! [`is_external_link`] accepts.

use tauri::Url;

/// What happens to a navigation of one of the app's webviews.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Navigation {
    /// The app's own page, or a frame inside it: the webview loads it.
    Allow,
    /// A web or e-mail link: the system's browser or mail client opens it,
    /// and the window stays where it is.
    OpenExternally,
    /// Anything else (`file:`, `data:`, an unknown scheme...): not loaded.
    Refuse,
}

/// The scheme and host the app's pages are served from on this system:
/// `http://tauri.localhost` on Windows (WebView2 serves them there; no
/// window of the app asks for `https`), `tauri://localhost` elsewhere. On
/// Linux and macOS `http(s)://tauri.localhost` is a web address like any
/// other, which a local server could answer.
#[cfg(any(windows, target_os = "android"))]
const APP_ORIGIN: (&str, &str) = ("http", "tauri.localhost");
#[cfg(not(any(windows, target_os = "android")))]
const APP_ORIGIN: (&str, &str) = ("tauri", "localhost");

/// Whether `url` is the origin the app's pages are served from
/// (`app_origin`, see [`APP_ORIGIN`]), or the dev server while running
/// `tauri dev` (`dev_url`).
fn is_app_origin(url: &Url, app_origin: (&str, &str), dev_url: Option<&Url>) -> bool {
    let (scheme, host) = app_origin;
    (url.scheme() == scheme && url.host_str() == Some(host) && url.port().is_none())
        || dev_url.is_some_and(|dev| dev.origin() == url.origin())
}

/// The headers an e-mail link may carry to the mail client: recipients, a
/// subject and a body. Mail clients take others as well, among them
/// `attach` and `attachment`, which put a file of this computer on the new
/// message (Thunderbird, Evolution, KMail): a link that names any other
/// header, however it is written or encoded, is not handed on.
const MAILTO_HEADERS: [&str; 5] = ["to", "cc", "bcc", "subject", "body"];

/// Whether a `mailto:` link names no header but [`MAILTO_HEADERS`], read
/// the way any of the mail clients above may read it. They differ:
///
/// - All of them cut what follows the first `?` at each `&`; Thunderbird
///   decodes the names first (`%61ttach` is `attach`).
/// - Evolution and KMail read a `#` part as more headers. In a `mailto:`
///   link a `#` has no other use (it is written `%23`), so a link with one
///   is not handed on.
/// - KMail decodes the whole link before it cuts it: its `%XX` escapes (a
///   `%26` in a subject becomes a new `&`, a `%3F` in the recipients the
///   first `?`), then MIME encoded words (`=?utf-8?q?...?=`), which can
///   hold any text, then `&#38;` (an `&` already); and it decodes the
///   names once more.
///
/// So the link is read as written and after each round of decoding, until
/// there is nothing left to decode, and each time no encoded word may
/// start in it (`=?`), and every part that follows the first `?`, cut at
/// `&`, must name one of [`MAILTO_HEADERS`] before its `=`. A part without
/// `=` names no header: a subject may hold `;`, `?` or an encoded `&`.
fn is_plain_mailto(url: &Url) -> bool {
    if url.fragment().is_some() {
        return false;
    }
    let mut text = url.as_str().as_bytes()[url.scheme().len() + 1..].to_vec();
    loop {
        if !names_only_mailto_headers(&text) {
            return false;
        }
        match percent_decoded(&text) {
            Some(decoded) => text = decoded,
            None => return true,
        }
    }
}

/// Whether `text` (a `mailto:` link without its scheme) starts no MIME
/// encoded word, and every part after its first `?`, cut at `&`, that has
/// an `=` names one of [`MAILTO_HEADERS`] before it.
fn names_only_mailto_headers(text: &[u8]) -> bool {
    if text.windows(2).any(|w| w == b"=?") {
        return false;
    }
    let Some(start) = text.iter().position(|&b| b == b'?') else {
        return true;
    };
    text[start + 1..].split(|&b| b == b'&').all(|part| match part.iter().position(|&b| b == b'=') {
        Some(eq) => MAILTO_HEADERS.iter().any(|h| part[..eq].eq_ignore_ascii_case(h.as_bytes())),
        None => true,
    })
}

/// `text` with every `%` and two hex digits replaced by the byte they
/// stand for, or `None` when it has none. Each round makes the text
/// shorter, so decoding over and over comes to an end.
fn percent_decoded(text: &[u8]) -> Option<Vec<u8>> {
    let hex = |i: usize| text.get(i).and_then(|&b| (b as char).to_digit(16));
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        match (text[i], hex(i + 1), hex(i + 2)) {
            (b'%', Some(hi), Some(lo)) => {
                out.push((hi * 16 + lo) as u8);
                i += 3;
            }
            (b, ..) => {
                out.push(b);
                i += 1;
            }
        }
    }
    (out.len() < text.len()).then_some(out)
}

/// Whether `url` is a link the system's browser or mail client may be
/// given: a web page, a phone number, or an e-mail with nothing more than
/// recipients, a subject and a body.
pub(crate) fn is_external_link(url: &Url) -> bool {
    match url.scheme() {
        "http" | "https" | "tel" => true,
        "mailto" => is_plain_mailto(url),
        _ => false,
    }
}

/// What to do with a navigation of a webview to `url`. `dev_url` is the
/// dev server's address when the app is running from it, `None` otherwise.
pub(crate) fn allowed_navigation(url: &Url, dev_url: Option<&Url>) -> Navigation {
    navigation_for(url, APP_ORIGIN, dev_url)
}

/// [`allowed_navigation`] for the app served from `app_origin`.
fn navigation_for(url: &Url, app_origin: (&str, &str), dev_url: Option<&Url>) -> Navigation {
    if is_app_origin(url, app_origin, dev_url) {
        return Navigation::Allow;
    }
    match url.scheme() {
        // The manual's in-window fallback: a frame whose document is
        // written by the page. `about:blank` is not loaded: in the window
        // itself it would replace the app with an empty page, and no frame
        // of the app's pages loads it.
        "about" if url.path() == "srcdoc" => Navigation::Allow,
        // A blob made by the app's own page; one made elsewhere is not ours.
        "blob" => match Url::parse(url.path()) {
            Ok(inner) if is_app_origin(&inner, app_origin, dev_url) => Navigation::Allow,
            _ => Navigation::Refuse,
        },
        // The links the frontend hands to the system too.
        _ if is_external_link(url) => Navigation::OpenExternally,
        _ => Navigation::Refuse,
    }
}

/// Opens a link the frontend was given (a click in a page, the editor's
/// links, the update and quote buttons) with the system's browser or mail
/// client. `Ok(false)` when it is not a link to hand on (see
/// [`is_external_link`]): nothing is opened, as for an unknown scheme;
/// an error when no program could open it (Linux without xdg-open), so the
/// page can say so and show the address.
///
/// The one app command the manual window may call (see `lib.rs`); no
/// window reaches the opener plugin's own commands.
#[tauri::command]
pub(crate) async fn open_external<R: tauri::Runtime>(app: tauri::AppHandle<R>, url: String) -> Result<bool, String> {
    use tauri_plugin_opener::OpenerExt;
    match Url::parse(&url) {
        Ok(link) if is_external_link(&link) => app
            .opener()
            .open_url(link.as_str(), None::<&str>)
            .map(|()| true)
            .map_err(|e| e.to_string()),
        _ => Ok(false),
    }
}

/// The plugin that applies [`allowed_navigation`] to every webview.
pub(crate) fn init<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("navigation-guard")
        .on_navigation(|webview, url| {
            use tauri::Manager;
            let app = webview.app_handle();
            let dev_url = if tauri::is_dev() { app.config().build.dev_url.as_ref() } else { None };
            match allowed_navigation(url, dev_url) {
                Navigation::Allow => true,
                Navigation::OpenExternally => {
                    use tauri_plugin_opener::OpenerExt;
                    // Without a program to open it (no xdg-open), nothing
                    // happens, as for a click the frontend handles.
                    let _ = app.opener().open_url(url.as_str(), None::<&str>);
                    false
                }
                Navigation::Refuse => false,
            }
        })
        .build()
}

#[cfg(test)]
mod tests {
    use super::{allowed_navigation, is_external_link, navigation_for, Navigation, APP_ORIGIN};
    use tauri::Url;

    const UNIX: (&str, &str) = ("tauri", "localhost");
    const WINDOWS: (&str, &str) = ("http", "tauri.localhost");

    fn decide(url: &str) -> Navigation {
        allowed_navigation(&Url::parse(url).unwrap(), None)
    }

    fn decide_on(origin: (&str, &str), url: &str) -> Navigation {
        navigation_for(&Url::parse(url).unwrap(), origin, None)
    }

    #[test]
    fn the_apps_own_pages_load() {
        for url in [
            "tauri://localhost",
            "tauri://localhost/",
            "tauri://localhost/manual?lang=en&keys=%5B%5D",
            "tauri://localhost/#section",
            "about:srcdoc",
            "blob:tauri://localhost/2f1c8a3e-0000-4000-8000-000000000000",
        ] {
            assert_eq!(decide_on(UNIX, url), Navigation::Allow, "{url}");
        }
        for url in [
            "http://tauri.localhost/",
            "http://tauri.localhost/manual?lang=it",
            "about:srcdoc",
            "blob:http://tauri.localhost/2f1c8a3e-0000-4000-8000-000000000000",
        ] {
            assert_eq!(decide_on(WINDOWS, url), Navigation::Allow, "{url}");
        }
        // And on the system the tests run on, its own origin.
        let (scheme, host) = APP_ORIGIN;
        assert_eq!(decide(&format!("{scheme}://{host}/manual?lang=en")), Navigation::Allow);
    }

    /// `http(s)://tauri.localhost` is the app only on Windows, and there
    /// only over `http`. Elsewhere it is a web address that a local
    /// server could answer: it goes to the browser, like any web link,
    /// and never into the app's window.
    #[test]
    fn the_app_is_served_from_one_origin_per_system() {
        for url in ["http://tauri.localhost/", "https://tauri.localhost/manual?lang=it"] {
            assert_eq!(decide_on(UNIX, url), Navigation::OpenExternally, "{url}");
        }
        assert_eq!(decide_on(WINDOWS, "https://tauri.localhost/"), Navigation::OpenExternally);
        assert_eq!(decide_on(WINDOWS, "tauri://localhost/"), Navigation::Refuse);
        assert_eq!(decide_on(UNIX, "blob:http://tauri.localhost/2f1c8a3e-0000-4000-8000-000000000000"), Navigation::Refuse);
    }

    /// The window going to an empty page would leave the app with nothing
    /// in it; no frame of the app's pages loads one.
    #[test]
    fn an_empty_page_is_not_loaded() {
        for origin in [UNIX, WINDOWS] {
            assert_eq!(decide_on(origin, "about:blank"), Navigation::Refuse);
            assert_eq!(decide_on(origin, "about:blank#x"), Navigation::Refuse);
        }
    }

    /// No window of the app asks WebView2 for `https://tauri.localhost`,
    /// which [`APP_ORIGIN`] would not let load.
    #[test]
    fn no_window_is_served_over_https_on_windows() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        for w in conf["app"]["windows"].as_array().unwrap() {
            assert_ne!(w["useHttpsScheme"], serde_json::Value::Bool(true), "{w}");
        }
        assert!(!include_str!("../../src/lib/components/layout/HelpWindow.svelte").contains("useHttpsScheme"));
    }

    #[test]
    fn web_and_mail_links_open_outside_the_app() {
        for url in [
            "mailto:info@techemv.it",
            "MAILTO:info@techemv.it?subject=Quote",
            "mailto:info@techemv.it?subject=Quote%20request&body=Hardware%20ID%3A%20BL-1&CC=a@b.it&bcc=c@d.it&To=e@f.it",
            "mailto:info@techemv.it?subject=a;b",
            "tel:+390000000",
            "https://www.techemv.it",
            "http://example.com/x",
            // Look-alikes of the app's origin are other hosts.
            "http://tauri.localhost.example.com/",
            "https://tauri.localhost:8443/",
            "http://localhost:1420/",
        ] {
            assert_eq!(decide(url), Navigation::OpenExternally, "{url}");
        }
    }

    /// A mail client that takes `attach` puts a file of this computer on
    /// the new message: such a link is neither opened nor loaded, however
    /// the header is spelled.
    #[test]
    fn an_email_link_that_asks_for_anything_but_recipients_subject_and_body_is_refused() {
        for url in [
            "mailto:?attach=/etc/passwd",
            "mailto:x@example.com?attach=/home/user/.ssh/id_rsa",
            "mailto:x@example.com?subject=Report&attachment=file:///C:/Users/me/patients.hl7",
            "mailto:x@example.com?ATTACH=~/.bash_history",
            "mailto:x@example.com?%61ttach=/etc/passwd",
            "mailto:x@example.com?body=hi&&attach=/etc/passwd",
            "mailto:x@example.com?X-Mailer=1",
        ] {
            assert!(!is_external_link(&Url::parse(url).unwrap()), "{url}");
            assert_eq!(decide(url), Navigation::Refuse, "{url}");
        }
        // A bare word names no header and attaches nothing.
        assert!(is_external_link(&Url::parse("mailto:x@example.com?subject=a&attach").unwrap()));
    }

    /// Evolution and KMail read a `#` part as more headers, and KMail
    /// decodes the whole link (escapes, encoded words, `&#38;`) before it
    /// cuts it into headers: an `attach` hidden that way is refused too,
    /// and the link as written goes nowhere.
    #[test]
    fn an_attachment_hidden_from_a_plain_reading_of_the_link_is_refused() {
        for url in [
            // After a `#`.
            "mailto:x@example.com?subject=a#&attach=/etc/passwd",
            "mailto:x@example.com#?attach=/etc/passwd",
            "mailto:x@example.com?subject=a#attach",
            // Behind percent escapes, once or twice.
            "mailto:x@example.com?subject=a%26attach%3D%2Fetc%2Fpasswd",
            "mailto:x@example.com?subject=a%2526attach%253D%252Fetc%252Fpasswd",
            "mailto:x@example.com?%2561ttach=/etc/passwd",
            "mailto:x%3Fattach=/etc/passwd",
            "mailto:x@example.com?subject=a%23%26attach=/etc/passwd",
            "mailto:x@example.com?body=a%26%2338%3Battach%3D%2Fetc%2Fpasswd",
            // In a MIME encoded word: `a&attach=/etc/passwd`, Q and B, and
            // `x@example.com?attach=/etc/passwd` as the recipient.
            "mailto:x@example.com?subject==?us-ascii?Q?a=26attach=3D=2Fetc=2Fpasswd?=",
            "mailto:=?utf-8?B?eEBleGFtcGxlLmNvbT9hdHRhY2g9L2V0Yy9wYXNzd2Q=?=",
            "mailto:x@example.com?subject==?utf-8?B?YSZhdHRhY2g9L2V0Yy9wYXNzd2Q=?=",
            "mailto:x@example.com?subject=%3D%3Futf-8%3FB%3FYSZhdHRhY2g9L2V0Yy9wYXNzd2Q%3D%3F%3D",
        ] {
            assert!(!is_external_link(&Url::parse(url).unwrap()), "{url}");
            assert_eq!(decide(url), Navigation::Refuse, "{url}");
        }
        // A subject or body may still hold these characters as text.
        for url in [
            "mailto:x@example.com?subject=Why%3F&body=Tom%20%26%20Jerry",
            "mailto:x@example.com?subject=Issue%20%2342%3B%20a%3Db&body=100%25%20done",
            "mailto:x@example.com?subject=a=b",
            "mailto:x@example.com?subject=a?b;c",
            "mailto:x@example.com?body=%2525",
        ] {
            assert!(is_external_link(&Url::parse(url).unwrap()), "{url}");
        }
    }

    /// The app's own e-mail links: About and the manual, and the quote
    /// request of the trial banner in every language (built as
    /// TrialBanner.svelte builds it, with encodeURIComponent).
    #[test]
    fn the_apps_own_email_links_are_handed_on() {
        fn encode_uri_component(s: &str) -> String {
            s.bytes()
                .map(|b| match b {
                    b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')' => {
                        (b as char).to_string()
                    }
                    _ => format!("%{b:02X}"),
                })
                .collect()
        }
        assert!(is_external_link(&Url::parse("mailto:info@techemv.it").unwrap()));
        for (lang, json) in [
            ("en", include_str!("../../src/lib/i18n/en.json")),
            ("it", include_str!("../../src/lib/i18n/it.json")),
            ("de", include_str!("../../src/lib/i18n/de.json")),
            ("fr", include_str!("../../src/lib/i18n/fr.json")),
            ("es", include_str!("../../src/lib/i18n/es.json")),
        ] {
            let strings: serde_json::Value = serde_json::from_str(json).unwrap();
            let subject = strings["banner.quoteSubject"].as_str().unwrap();
            let body = strings["banner.quoteBody"]
                .as_str()
                .unwrap()
                .replace("{hwid}", "BL-0123456789ABCDEF")
                .replace("{version}", "2.2.0 (build 4f2a9c1)");
            let url = format!(
                "mailto:info@techemv.it?subject={}&body={}",
                encode_uri_component(subject),
                encode_uri_component(&body)
            );
            assert!(is_external_link(&Url::parse(&url).unwrap()), "{lang}: {url}");
        }
    }

    #[test]
    fn every_other_scheme_is_refused() {
        for url in [
            "file:///etc/passwd",
            "data:text/html,<h1>x</h1>",
            "javascript:alert(1)",
            "ftp://example.com/",
            "tauri://evil/",
            "tauri://localhost:9000/",
            "ipc://localhost/open_file",
            "about:config",
            "blob:https://example.com/2f1c8a3e-0000-4000-8000-000000000000",
            "vscode://file/etc/passwd",
            "ms-settings:privacy",
            "bl-e2e-nowhere:test",
        ] {
            assert_eq!(decide(url), Navigation::Refuse, "{url}");
            assert!(!is_external_link(&Url::parse(url).unwrap()), "{url}");
        }
    }

    #[test]
    fn the_dev_server_loads_only_while_running_from_it() {
        let dev = Url::parse("http://localhost:1420").unwrap();
        let page = Url::parse("http://localhost:1420/manual?lang=en").unwrap();
        assert_eq!(allowed_navigation(&page, Some(&dev)), Navigation::Allow);
        assert_eq!(allowed_navigation(&page, None), Navigation::OpenExternally);
        // Another port on the same host is not the dev server.
        let other = Url::parse("http://localhost:1421/").unwrap();
        assert_eq!(allowed_navigation(&other, Some(&dev)), Navigation::OpenExternally);
    }
}
