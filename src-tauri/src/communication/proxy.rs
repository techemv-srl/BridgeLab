//! The proxy BridgeLab's HTTP requests go through: the HTTP tool, SOAP,
//! online activation and usage statistics (MLLP never uses one).
//!
//! reqwest takes the proxy from `HTTPS_PROXY`, `HTTP_PROXY` and
//! `ALL_PROXY`, with `NO_PROXY` for the hosts to reach directly, and when
//! none is set from the manual proxy of the Windows or macOS network
//! settings. Proxy auto-configuration (a PAC script, WPAD) is not read.
//! Of the exceptions in those settings only plain host and domain names
//! work: the Windows `<local>` entry and address patterns such as `10.*`
//! are not understood, and the macOS bypass list is not read at all.

use hyper_util::client::proxy::matcher::Matcher;
use std::net::IpAddr;
use std::sync::Mutex;

/// A client builder for requests to `url`, with the proxy as above,
/// except for a loopback destination (see [`goes_direct`]), which is
/// always reached directly.
pub fn client_builder(url: &str) -> reqwest::ClientBuilder {
    let builder = reqwest::Client::builder();
    if goes_direct(url) {
        builder.no_proxy()
    } else {
        builder
    }
}

/// The proxy a request to `url` goes through, as `scheme://host:port`,
/// without the user name and password it may carry; None when the request
/// goes direct. Read as reqwest reads it for a client made by
/// [`client_builder`], from the same settings: the results name it, since
/// a proxy set in the environment carries patient messages and
/// credentials too, and nothing showed that one had. For a request that
/// follows redirects, see [`Hops`].
pub fn proxy_for(url: &str) -> Option<String> {
    if goes_direct(url) {
        return None;
    }
    via(&Matcher::from_system(), url)
}

/// The proxies the hops of one request go through, each named once, in
/// the order first taken.
///
/// The client picks the proxy for each hop from that hop's URL, so a
/// redirect followed from http to https on the same host goes through the
/// proxy for https (`HTTPS_PROXY`) when the first hop went direct, or
/// through none when only the first hop had one. Every hop the redirect
/// policy follows is noted with [`Hops::take`]: a proxy reached only after
/// a redirect is named like the first.
pub struct Hops {
    /// None when no hop can go through a proxy.
    matcher: Option<Matcher>,
    taken: Mutex<Vec<String>>,
}

impl Hops {
    /// For a request to `url` sent with a client from [`client_builder`]:
    /// when `url` is to this computer no hop goes through a proxy, since
    /// redirects are followed on the same host only.
    pub fn for_client(url: &str) -> Self {
        Self::with(if goes_direct(url) { None } else { Some(Matcher::from_system()) })
    }

    /// With the proxy settings in `matcher` (None: every hop direct).
    pub(crate) fn with(matcher: Option<Matcher>) -> Self {
        Self { matcher, taken: Mutex::new(Vec::new()) }
    }

    /// Note the proxy a hop to `url` goes through, if any.
    pub fn take(&self, url: &str) {
        let Some(proxy) = self.matcher.as_ref().and_then(|m| via(m, url)) else { return };
        let mut taken = self.taken.lock().unwrap_or_else(|e| e.into_inner());
        if !taken.contains(&proxy) {
            taken.push(proxy);
        }
    }

    /// Every proxy a hop went through; empty when each went direct.
    pub fn taken(&self) -> Vec<String> {
        self.taken.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

/// The proxy `matcher` sends a request to `url` through. The destination
/// is given to it as reqwest gives it, without user:password.
fn via(matcher: &Matcher, url: &str) -> Option<String> {
    let mut url = reqwest::Url::parse(url.trim()).ok()?;
    let _ = url.set_username("");
    let _ = url.set_password(None);
    url.set_fragment(None);
    let destination: http::Uri = url.as_str().parse().ok()?;
    let proxy = matcher.intercept(&destination)?;
    Some(proxy.uri().to_string().trim_end_matches('/').to_string())
}

/// Whether a request to `url` must not go through a proxy: `localhost`
/// (and names under it), 127.0.0.0/8 and `::1`. Windows and macOS leave
/// them out of the proxy themselves, but the exceptions of their settings
/// are not read here and an environment proxy without `NO_PROXY` covers
/// them too: a request to a test server on this computer went to the
/// company proxy, and the proxy's error page came back as the server's
/// answer. Private addresses (10.x, 192.168.x) and single-label intranet
/// names are left to the proxy settings: some networks reach those only
/// through the proxy.
pub fn goes_direct(url: &str) -> bool {
    reqwest::Url::parse(url.trim())
        .ok()
        .and_then(|u| u.host_str().map(is_loopback_host))
        .unwrap_or(false)
}

/// `host` as a URL gives it (an IPv6 address in brackets).
fn is_loopback_host(host: &str) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    if host == "localhost" || host.ends_with(".localhost") {
        return true;
    }
    match host.trim_start_matches('[').trim_end_matches(']').parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => ip.is_loopback(),
        Ok(IpAddr::V6(ip)) => ip.is_loopback() || ip.to_ipv4_mapped().is_some_and(|v4| v4.is_loopback()),
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{goes_direct, proxy_for, via, Hops};
    use hyper_util::client::proxy::matcher::Matcher;

    /// The proxy named is the one the settings give for the URL's scheme
    /// and host, without its password; none for a host to reach directly.
    #[test]
    fn the_proxy_named_is_the_one_a_request_goes_through() {
        let matcher = Matcher::builder()
            .http("http://alice:s3cret@proxy.example.org:3128")
            .https("https://gw.example.org:8443/ignored/path")
            .no("direct.example.org,10.0.0.0/8")
            .build();
        assert_eq!(via(&matcher, "http://fhir.example.org/Patient").as_deref(), Some("http://proxy.example.org:3128"));
        assert_eq!(
            via(&matcher, " https://bob:pw@fhir.example.org:9443/x?a=1#f ").as_deref(),
            Some("https://gw.example.org:8443")
        );
        assert_eq!(via(&matcher, "http://direct.example.org/"), None);
        assert_eq!(via(&matcher, "http://api.direct.example.org/"), None);
        assert_eq!(via(&matcher, "http://10.1.2.3:8080/"), None);
        assert_eq!(via(&matcher, "not a url"), None);
        let only_http = Matcher::builder().http("proxy.example.org:3128").build();
        assert_eq!(via(&only_http, "https://fhir.example.org/"), None);
        assert_eq!(via(&only_http, "http://fhir.example.org/").as_deref(), Some("http://proxy.example.org:3128"));
        let all = Matcher::builder().all("socks5://user:pw@socks.example.org:1080").build();
        assert_eq!(via(&all, "https://fhir.example.org/").as_deref(), Some("socks5://socks.example.org:1080"));
        // This computer is always reached directly, whatever the settings.
        assert_eq!(proxy_for("http://127.0.0.1:8080/fhir"), None);
        assert_eq!(proxy_for("http://localhost/"), None);
    }

    /// Each proxy a hop goes through is named once, in order, whatever hop
    /// first took it; a hop that goes direct adds none.
    #[test]
    fn every_proxy_a_hop_goes_through_is_named_once() {
        let hops = Hops::with(Some(Matcher::builder().https("http://gw.example.org:8443").build()));
        hops.take("http://fhir.example.org/Patient");
        assert!(hops.taken().is_empty());
        hops.take("https://fhir.example.org/Patient");
        hops.take("https://fhir.example.org/Patient/2");
        assert_eq!(hops.taken(), ["http://gw.example.org:8443"]);
        let both = Hops::with(Some(Matcher::builder().http("http://a.example.org:3128").https("http://b.example.org:3128").build()));
        both.take("http://fhir.example.org/");
        both.take("https://fhir.example.org/");
        assert_eq!(both.taken(), ["http://a.example.org:3128", "http://b.example.org:3128"]);
        // A request to this computer: no hop goes through a proxy.
        let local = Hops::for_client("http://127.0.0.1:8080/fhir");
        local.take("https://127.0.0.1/fhir");
        assert!(local.taken().is_empty());
    }

    #[test]
    fn loopback_goes_direct_and_everything_else_follows_the_proxy_settings() {
        for url in [
            "http://localhost:8080/fhir",
            "https://LOCALHOST/",
            "http://localhost./x",
            "http://app.localhost:3000/",
            "http://127.0.0.1:2575/",
            "http://127.1.2.3/",
            "http://[::1]:8080/fhir",
            "http://[::ffff:127.0.0.1]/",
            " http://user:pw@127.0.0.1/ ",
        ] {
            assert!(goes_direct(url), "{url}");
        }
        for url in [
            "https://fhir.example.org/",
            "http://10.0.0.5:8080/",
            "http://192.168.1.5/",
            "http://intranet/",
            "http://localhost.example.org/",
            "http://notlocalhost/",
            "http://[::2]/",
            "not a url",
        ] {
            assert!(!goes_direct(url), "{url}");
        }
    }
}
