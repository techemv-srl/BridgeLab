use serde::Serialize;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

/// Result of an HTTP request.
#[derive(Debug, Clone, Serialize)]
pub struct HttpResult {
    pub success: bool,
    pub status_code: u16,
    pub status_text: String,
    pub headers: HashMap<String, String>,
    pub body: String,
    pub response_time_ms: u64,
    pub error: Option<String>,
    /// The URL that answered, when a redirect was followed to it; `None`
    /// when none was.
    #[serde(default)]
    pub final_url: Option<String>,
    /// Why no answer came, for the frontend to say in the user's language;
    /// `None` when one came or the reason is not known.
    pub failure: Option<super::send_error::Failure>,
    /// The proxies the request went through (`http://proxy:3128`), from
    /// the environment or the system settings: the first hop's, and that
    /// of each redirect followed when it differs (an https hop can take
    /// another proxy than the http one before it). Empty when every hop
    /// went direct or nothing was sent.
    pub proxies: Vec<String>,
}

/// Largest response body kept: bigger ones are cut here and reported,
/// rather than held whole in memory and pushed over IPC.
const MAX_BODY_BYTES: usize = 50 * 1024 * 1024;

/// Whether a redirect from `from` to `to` is followed automatically: only
/// on the same origin (scheme, host and port), or from http to https on
/// the same host. Anything else is shown as the 3xx it is, so a request
/// with a patient message or an API key never goes to another server, or
/// to plain http, without the user seeing it.
fn follow_redirect(from: &reqwest::Url, to: &reqwest::Url) -> bool {
    let same_host = from.host_str() == to.host_str();
    (same_host && from.scheme() == to.scheme() && from.port_or_known_default() == to.port_or_known_default())
        || (same_host && from.scheme() == "http" && to.scheme() == "https")
}

/// The response body as text, in the charset its Content-Type declares
/// (`charset=ISO-8859-1`…); UTF-8 when it declares none.
fn decode_body(bytes: &[u8], content_type: Option<&str>) -> String {
    let declared = content_type.and_then(|ct| {
        ct.split(';').skip(1).find_map(|param| {
            let (k, v) = param.split_once('=')?;
            k.trim().eq_ignore_ascii_case("charset").then(|| v.trim().trim_matches('"').to_string())
        })
    });
    match declared.and_then(|c| encoding_rs::Encoding::for_label(c.as_bytes())) {
        Some(enc) if enc != encoding_rs::UTF_8 => enc.decode_with_bom_removal(bytes).0.into_owned(),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// Why a request with this URL and these headers cannot be sent, if it
/// cannot. A header's value is not repeated: it may be a key.
fn invalid_request(url: &str, headers: &HashMap<String, String>) -> Option<String> {
    match reqwest::Url::parse(url.trim()) {
        Err(e) => return Some(format!("Invalid URL: {}", e)),
        Ok(u) if !matches!(u.scheme(), "http" | "https") => {
            return Some(format!("Invalid URL: the scheme is '{}', and only http and https are supported", u.scheme()))
        }
        Ok(_) => {}
    }
    let mut names: Vec<&String> = headers.keys().collect();
    names.sort();
    for name in names {
        if reqwest::header::HeaderName::from_bytes(name.as_bytes()).is_err() {
            return Some(format!(
                "Invalid header name '{}': a header name is letters, digits and - (no spaces, colons or accented letters)",
                name
            ));
        }
        // As bytes: a value with accented letters is sent as its UTF-8
        // bytes (http 1.6 accepts only ASCII in a value made from a string).
        if reqwest::header::HeaderValue::from_bytes(headers[name].as_bytes()).is_err() {
            return Some(format!("Invalid value for header '{}': it holds a line break or another control character", name));
        }
    }
    None
}

/// The URL the request goes to: `url`, less its user:password when an
/// Authorization header is set as well. The client turns user:password
/// into an Authorization header of its own, and with both the request
/// carried two, which servers settle differently (the first, the last, or
/// a 400). The header set is the one sent, as curl does.
fn request_url<'a>(url: &'a str, headers: &HashMap<String, String>) -> std::borrow::Cow<'a, str> {
    if !headers.keys().any(|name| name.eq_ignore_ascii_case("authorization")) {
        return std::borrow::Cow::Borrowed(url);
    }
    match reqwest::Url::parse(url.trim()) {
        Ok(mut u) if !u.username().is_empty() || u.password().is_some() => {
            let _ = u.set_username("");
            let _ = u.set_password(None);
            std::borrow::Cow::Owned(u.into())
        }
        _ => std::borrow::Cow::Borrowed(url),
    }
}

/// A request that was not sent, with the reason.
fn not_sent(start: Instant, error: String) -> HttpResult {
    HttpResult {
        success: false,
        status_code: 0,
        status_text: String::new(),
        headers: HashMap::new(),
        body: String::new(),
        response_time_ms: start.elapsed().as_millis() as u64,
        error: Some(error),
        final_url: None,
        failure: None,
        proxies: Vec::new(),
    }
}

/// Supported HTTP methods.
#[derive(Debug, Clone)]
pub enum HttpMethod {
    Get,
    Post,
    Put,
    Delete,
    Patch,
}

impl HttpMethod {
    pub fn from_str(s: &str) -> Option<Self> {
        match s.to_uppercase().as_str() {
            "GET" => Some(Self::Get),
            "POST" => Some(Self::Post),
            "PUT" => Some(Self::Put),
            "DELETE" => Some(Self::Delete),
            "PATCH" => Some(Self::Patch),
            _ => None,
        }
    }
}

/// Send an HTTP request. `follow_redirects: false` returns the 3xx
/// response as-is (useful to inspect Location headers of integration
/// endpoints); `true` follows up to 10 hops on the same server (see
/// [`follow_redirect`]) and returns the first redirect elsewhere as is.
pub async fn send_request(
    url: &str,
    method: HttpMethod,
    headers: &HashMap<String, String>,
    body: Option<&str>,
    timeout_secs: u64,
    follow_redirects: bool,
) -> HttpResult {
    let route = (super::proxy::client_builder(url), super::proxy::Hops::for_client(url));
    send_with(route, url, method, headers, body, timeout_secs, follow_redirects).await
}

/// [`send_request`] with a client builder and the proxies its hops take
/// given, so that a test can send through proxies of its own.
async fn send_with(
    (builder, hops): (reqwest::ClientBuilder, super::proxy::Hops),
    url: &str,
    method: HttpMethod,
    headers: &HashMap<String, String>,
    body: Option<&str>,
    timeout_secs: u64,
    follow_redirects: bool,
) -> HttpResult {
    let start = Instant::now();
    let hops = Arc::new(hops);

    // Whether a redirect was followed, as the policy decided it: the URL
    // that answered is named only then. Comparing it with the one typed
    // took a URL with a fragment (`…/Patient/1#name`), which the client
    // does not send, for a redirect.
    let followed = Arc::new(AtomicBool::new(false));
    let redirect_policy = if follow_redirects {
        let followed = followed.clone();
        let hops = hops.clone();
        reqwest::redirect::Policy::custom(move |attempt| {
            if attempt.previous().len() >= 10 {
                return attempt.error("too many redirects");
            }
            match attempt.previous().last() {
                Some(from) if !follow_redirect(from, attempt.url()) => attempt.stop(),
                _ => {
                    followed.store(true, Ordering::SeqCst);
                    hops.take(attempt.url().as_str());
                    attempt.follow()
                }
            }
        })
    } else {
        reqwest::redirect::Policy::none()
    };

    // Checked before anything is built: for a URL or a header it cannot
    // use, reqwest says only "builder error", with the reason further down
    // its sources and never which header.
    if let Some(reason) = invalid_request(url, headers) {
        return not_sent(start, reason);
    }

    let client = match builder
        .timeout(std::time::Duration::from_secs(timeout_secs))
        .redirect(redirect_policy)
        .danger_accept_invalid_certs(false)
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            return not_sent(start, format!("Failed to create HTTP client: {}", super::send_error::full_message(&e)));
        }
    };

    let target = request_url(url, headers);
    let target = target.as_ref();
    hops.take(target);
    let mut request = match method {
        HttpMethod::Get => client.get(target),
        HttpMethod::Post => client.post(target),
        HttpMethod::Put => client.put(target),
        HttpMethod::Delete => client.delete(target),
        HttpMethod::Patch => client.patch(target),
    };

    // Add custom headers
    for (key, value) in headers {
        request = request.header(key.as_str(), value.as_bytes());
    }

    // Add body for methods that support it
    if let Some(body_text) = body {
        request = request.body(body_text.to_string());
    }

    // Send request
    let response = match request.send().await {
        Ok(r) => r,
        Err(e) => {
            // The reason from the error's sources: reqwest's own message
            // is the same for a refused certificate and a closed port.
            let (error_msg, failure) = super::send_error::message(&e);
            return HttpResult {
                success: false,
                status_code: 0,
                status_text: String::new(),
                headers: HashMap::new(),
                body: String::new(),
                response_time_ms: start.elapsed().as_millis() as u64,
                error: Some(error_msg),
                final_url: None,
                failure,
                proxies: hops.taken(),
            };
        }
    };

    let status_code = response.status().as_u16();
    let status_text = response.status().canonical_reason().unwrap_or("").to_string();

    // Collect response headers
    let resp_headers: HashMap<String, String> = response
        .headers()
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string()))
        .collect();

    let final_url = followed.load(Ordering::SeqCst).then(|| response.url().to_string());
    let content_type = resp_headers.get("content-type").cloned();

    // Read the body, up to the cap.
    let mut response = response;
    let mut bytes: Vec<u8> = Vec::new();
    let mut error = None;
    loop {
        match response.chunk().await {
            Ok(Some(chunk)) => {
                if bytes.len() + chunk.len() > MAX_BODY_BYTES {
                    bytes.extend_from_slice(&chunk[..MAX_BODY_BYTES - bytes.len()]);
                    error = Some(format!(
                        "The response is larger than {} MB: only the first {} MB are shown",
                        MAX_BODY_BYTES >> 20,
                        MAX_BODY_BYTES >> 20
                    ));
                    break;
                }
                bytes.extend_from_slice(&chunk);
            }
            Ok(None) => break,
            Err(e) => {
                error = Some(format!("Failed to read response body: {}", e));
                break;
            }
        }
    }
    let body = decode_body(&bytes, content_type.as_deref());

    HttpResult {
        success: status_code >= 200 && status_code < 400,
        status_code,
        status_text,
        headers: resp_headers,
        body,
        response_time_ms: start.elapsed().as_millis() as u64,
        error,
        final_url,
        failure: None,
        proxies: hops.taken(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    /// Tiny HTTP/1.1 server: reads a single request, extracts the method +
    /// body, replies with 200 + JSON echo. Enough to exercise the client.
    async fn serve_one(listener: TcpListener, expect_body: &'static str) {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut buf = vec![0u8; 16 * 1024];
        let n = stream.read(&mut buf).await.unwrap();
        let req = String::from_utf8_lossy(&buf[..n]).to_string();

        // Parse request line (first line)
        let first = req.lines().next().unwrap_or("");
        let method = first.split_whitespace().next().unwrap_or("GET").to_string();

        // Parse body (after blank line)
        let body = req.split("\r\n\r\n").nth(1).unwrap_or("");
        if !expect_body.is_empty() {
            assert!(body.contains(expect_body),
                    "server did not receive expected body '{}', got '{}'",
                    expect_body, body);
        }

        let resp_body = format!("{{\"method\":\"{}\",\"echo\":\"{}\"}}", method, body);
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            resp_body.len(), resp_body
        );
        stream.write_all(response.as_bytes()).await.unwrap();
        let _ = stream.flush().await;
    }

    /// A listener on a free port, kept open: picking a port, closing it
    /// and binding it again let a concurrent test or CI job take it in
    /// between ("Address already in use").
    async fn listen_free() -> (TcpListener, u16) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        (listener, port)
    }

    #[tokio::test]
    async fn test_http_get_roundtrip() {
        let (listener, port) = listen_free().await;
        let server = tokio::spawn(async move { serve_one(listener, "").await });

        let headers = HashMap::new();
        let url = format!("http://127.0.0.1:{}/ping", port);
        let res = send_request(&url, HttpMethod::Get, &headers, None, 5, true).await;
        server.await.unwrap();

        assert!(res.success, "GET failed: {:?}", res.error);
        assert_eq!(res.status_code, 200);
        assert!(res.body.contains("\"method\":\"GET\""),
                "body did not reflect GET method: {}", res.body);
        // This computer is reached directly, and the result says so.
        assert!(res.proxies.is_empty(), "{:?}", res.proxies);
    }

    #[tokio::test]
    async fn test_http_post_with_body_and_header() {
        let (listener, port) = listen_free().await;
        let payload = "MSH|^~\\&|Sender|Fac|Recv|Fac|20260415||ADT^A01|CTRL|P|2.5";
        let server = tokio::spawn(async move { serve_one(listener, "ADT^A01").await });

        let mut headers = HashMap::new();
        headers.insert("Content-Type".to_string(), "application/hl7-v2".to_string());
        headers.insert("X-Test".to_string(), "bridgelab".to_string());

        let url = format!("http://127.0.0.1:{}/submit", port);
        let res = send_request(&url, HttpMethod::Post, &headers, Some(payload), 5, true).await;
        server.await.unwrap();

        assert!(res.success, "POST failed: {:?}", res.error);
        assert_eq!(res.status_code, 200);
        assert!(res.body.contains("\"method\":\"POST\""));
    }

    #[tokio::test]
    async fn test_http_connection_refused() {
        // A port that was free a moment ago, with nothing listening on it.
        let port = listen_free().await.1;
        let headers = HashMap::new();
        let url = format!("http://127.0.0.1:{}/nobody-home", port);
        // Windows retries the SYN before it reports a refused loopback
        // port (about two seconds): the timeout must outlast that, or the
        // test sees a timeout instead of the refusal it checks for.
        let res = send_request(&url, HttpMethod::Get, &headers, None, 10, true).await;
        assert!(!res.success);
        // Said as such, not as "error sending request for url".
        assert!(res.error.as_deref().is_some_and(|e| e.starts_with("Connection refused")), "{:?}", res.error);
        assert_eq!(res.failure.map(|f| f.kind), Some("refused"));
    }

    #[test]
    fn the_body_is_decoded_in_the_declared_charset() {
        assert_eq!(decode_body(b"M\xfcller", Some("text/plain; charset=ISO-8859-1")), "Müller");
        assert_eq!(decode_body(b"M\xfcller", Some("application/hl7-v2;charset=\"windows-1252\"")), "Müller");
        assert_eq!(decode_body("Müller".as_bytes(), Some("application/json")), "Müller");
        assert_eq!(decode_body("Müller".as_bytes(), None), "Müller");
    }

    /// user:password in the URL is not a redirect to another URL.
    #[tokio::test]
    async fn a_url_with_credentials_is_not_reported_as_redirected() {
        let (listener, port) = listen_free().await;
        let server = tokio::spawn(async move { serve_one(listener, "").await });
        let url = format!("http://bob:pw9@127.0.0.1:{}/creds", port);
        let res = send_request(&url, HttpMethod::Get, &HashMap::new(), None, 5, true).await;
        server.await.unwrap();
        assert!(res.success, "{:?}", res.error);
        assert_eq!(res.final_url, None);
    }

    /// Answer the requests on `listener`, one per connection, each with
    /// `answers[i]` (a status line and headers), and return their heads.
    async fn serve_heads(listener: TcpListener, answers: Vec<&'static str>) -> Vec<String> {
        let mut heads = Vec::new();
        for answer in answers {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut got = Vec::new();
            let mut buf = [0u8; 4096];
            while !got.windows(4).any(|w| w == b"\r\n\r\n") {
                let n = stream.read(&mut buf).await.unwrap();
                assert!(n > 0, "the request ended early");
                got.extend_from_slice(&buf[..n]);
            }
            heads.push(String::from_utf8_lossy(&got).into_owned());
            let response = format!("{answer}\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok");
            stream.write_all(response.as_bytes()).await.unwrap();
            let _ = stream.shutdown().await;
        }
        heads
    }

    /// The values of header `name` in a request head.
    fn header_values(head: &str, name: &str) -> Vec<String> {
        head.lines()
            .filter_map(|line| line.split_once(':'))
            .filter(|(n, _)| n.trim().eq_ignore_ascii_case(name))
            .map(|(_, v)| v.trim().to_string())
            .collect()
    }

    /// user:password in the URL and an Authorization header: only the
    /// header is sent. Two Authorization headers went out, which servers
    /// settle differently.
    #[tokio::test]
    async fn an_authorization_header_takes_the_place_of_user_and_password_in_the_url() {
        let (listener, port) = listen_free().await;
        let server = tokio::spawn(serve_heads(listener, vec!["HTTP/1.1 200 OK"; 3]));
        let url = format!("http://bob:pw9@127.0.0.1:{}/creds", port);
        for name in ["Authorization", "authorization"] {
            let headers = HashMap::from([(name.to_string(), "Bearer tok-1".to_string())]);
            let res = send_request(&url, HttpMethod::Get, &headers, None, 5, true).await;
            assert!(res.success, "{:?}", res.error);
            assert_eq!(res.final_url, None);
        }
        // Without the header, user:password is sent as Basic credentials.
        let res = send_request(&url, HttpMethod::Get, &HashMap::new(), None, 5, true).await;
        assert!(res.success, "{:?}", res.error);
        let heads = server.await.unwrap();
        for head in &heads[..2] {
            assert_eq!(header_values(head, "authorization"), ["Bearer tok-1"], "{head}");
        }
        assert_eq!(header_values(&heads[2], "authorization"), ["Basic Ym9iOnB3OQ=="], "{}", heads[2]);
        assert!(heads.iter().all(|h| !h.contains("pw9")));
    }

    /// The result names the URL that answered only when a redirect was
    /// followed: a fragment, which is not sent, is no redirect.
    #[tokio::test]
    async fn only_a_redirect_followed_is_reported_as_one() {
        let (listener, port) = listen_free().await;
        let server = tokio::spawn(serve_heads(
            listener,
            vec!["HTTP/1.1 200 OK", "HTTP/1.1 302 Found\r\nLocation: /moved", "HTTP/1.1 200 OK"],
        ));
        let base = format!("http://127.0.0.1:{}", port);
        let res = send_request(&format!("{base}/Patient/1#name"), HttpMethod::Get, &HashMap::new(), None, 5, true).await;
        assert!(res.success, "{:?}", res.error);
        assert_eq!(res.final_url, None);
        let res = send_request(&format!("{base}/old#name"), HttpMethod::Get, &HashMap::new(), None, 5, true).await;
        assert!(res.success, "{:?}", res.error);
        assert_eq!(res.final_url.as_deref(), Some(format!("{base}/moved").as_str()));
        let heads = server.await.unwrap();
        assert!(heads[2].starts_with("GET /moved "), "{}", heads[2]);
    }

    /// A client that sends http URLs through the proxy `http` and https
    /// URLs through `https` ("" for none), with the hops it takes read from
    /// the same settings, as the system's are for [`send_request`].
    fn through(http: &str, https: &str) -> (reqwest::ClientBuilder, crate::communication::proxy::Hops) {
        let mut builder = reqwest::Client::builder().no_proxy();
        if !http.is_empty() {
            builder = builder.proxy(reqwest::Proxy::http(http).unwrap());
        }
        if !https.is_empty() {
            builder = builder.proxy(reqwest::Proxy::https(https).unwrap());
        }
        let matcher = hyper_util::client::proxy::matcher::Matcher::builder().http(http).https(https).build();
        (builder, crate::communication::proxy::Hops::with(Some(matcher)))
    }

    /// A redirect followed from http to https can go through another proxy
    /// than the first hop (the https one, when only that is set): the
    /// result names every proxy a hop went through, not only the first
    /// hop's.
    #[tokio::test]
    async fn every_proxy_a_followed_redirect_goes_through_is_named() {
        const TO_HTTPS: &str = "HTTP/1.1 308 Permanent Redirect\r\nLocation: https://127.0.0.1/Patient";
        const NO_TUNNEL: &str = "HTTP/1.1 403 Forbidden";

        // Only an https proxy: the first hop goes direct, the second
        // through the proxy.
        let (server, port) = listen_free().await;
        let (https_proxy, https_port) = listen_free().await;
        let server = tokio::spawn(serve_heads(server, vec![TO_HTTPS]));
        let https_proxy = tokio::spawn(serve_heads(https_proxy, vec![NO_TUNNEL]));
        let https = format!("http://127.0.0.1:{https_port}");
        let url = format!("http://127.0.0.1:{port}/Patient");
        let res = send_with(through("", &https), &url, HttpMethod::Get, &HashMap::new(), None, 5, true).await;
        assert!(!res.success && res.error.is_some(), "{res:?}");
        assert_eq!(res.proxies, [https.clone()]);
        assert!(server.await.unwrap()[0].starts_with("GET /Patient "));
        assert!(https_proxy.await.unwrap()[0].starts_with("CONNECT 127.0.0.1:443 "));

        // A proxy for each scheme: both are named, in the order taken.
        let (http_proxy, http_port) = listen_free().await;
        let (https_proxy, https_port) = listen_free().await;
        let http_proxy = tokio::spawn(serve_heads(http_proxy, vec![TO_HTTPS]));
        let https_proxy = tokio::spawn(serve_heads(https_proxy, vec![NO_TUNNEL]));
        let (http, https) = (format!("http://127.0.0.1:{http_port}"), format!("http://127.0.0.1:{https_port}"));
        let url = "http://127.0.0.1:9/Patient";
        let res = send_with(through(&http, &https), url, HttpMethod::Get, &HashMap::new(), None, 5, true).await;
        assert!(!res.success, "{res:?}");
        assert_eq!(res.proxies, [http, https]);
        assert!(http_proxy.await.unwrap()[0].starts_with("GET http://127.0.0.1:9/Patient "));
        assert!(https_proxy.await.unwrap()[0].starts_with("CONNECT 127.0.0.1:443 "));

        // Redirects not followed: only the first hop's proxy.
        let (http_proxy, http_port) = listen_free().await;
        let http_proxy = tokio::spawn(serve_heads(http_proxy, vec![TO_HTTPS]));
        let http = format!("http://127.0.0.1:{http_port}");
        let res = send_with(through(&http, "http://127.0.0.1:9"), url, HttpMethod::Get, &HashMap::new(), None, 5, false).await;
        assert_eq!(res.status_code, 308, "{res:?}");
        assert_eq!(res.proxies, [http]);
        http_proxy.await.unwrap();
    }

    /// A header or a URL reqwest cannot use is named, with the reason, not
    /// reported as "builder error".
    #[tokio::test]
    async fn a_request_that_cannot_be_built_says_why() {
        let send = |url: &'static str, name: &'static str, value: &'static str| async move {
            let headers = HashMap::from([(name.to_string(), value.to_string())]);
            send_request(url, HttpMethod::Get, &headers, None, 5, true).await
        };
        let res = send("http://127.0.0.1:9/x", "Bad Header", "v").await;
        assert!(!res.success);
        assert!(res.error.as_deref().is_some_and(|e| e.starts_with("Invalid header name 'Bad Header'")), "{:?}", res.error);
        let res = send("http://127.0.0.1:9/x", "X-Key", "secret\nvalue").await;
        let error = res.error.unwrap_or_default();
        assert!(error.starts_with("Invalid value for header 'X-Key'") && !error.contains("secret"), "{error}");
        let res = send("http://127.0.0.1:99999/x", "Accept", "*/*").await;
        assert_eq!(res.error.as_deref(), Some("Invalid URL: invalid port number"));
        let res = send("ftp://127.0.0.1/x", "Accept", "*/*").await;
        assert!(res.error.as_deref().is_some_and(|e| e.contains("'ftp'")), "{:?}", res.error);
        // A value with accented letters is sent as its UTF-8 bytes.
        assert_eq!(invalid_request("http://h/x", &HashMap::from([("X-Name".into(), "Müller".into())])), None);
    }

    #[test]
    fn redirects_are_followed_only_on_the_same_server() {
        let u = |s: &str| reqwest::Url::parse(s).unwrap();
        assert!(follow_redirect(&u("http://a:8080/x"), &u("http://a:8080/y")));
        assert!(follow_redirect(&u("http://a/x"), &u("https://a/y")));
        assert!(!follow_redirect(&u("http://a:8080/x"), &u("http://b:8080/y")));
        assert!(!follow_redirect(&u("http://a:8080/x"), &u("http://a:9090/y")));
        assert!(!follow_redirect(&u("https://a/x"), &u("http://a/y")));
    }
}
