//! Web access for Hina: search (Brave Search API with the user's key, else DuckDuckGo) and
//! reading a public web page as text.
//!
//! Only public http(s) addresses are fetched: this computer, the local network and other
//! private addresses are refused (also after redirects and DNS), so a page or the model can't
//! make Hina poke at the user's router or local services.

use serde::Serialize;
use std::net::IpAddr;
use std::sync::OnceLock;
use std::time::Duration;

/// Keyring entry for the Brave Search API key.
pub const BRAVE_KEY: &str = "web:brave";

const MAX_PAGE_BYTES: usize = 3 * 1024 * 1024;
const MAX_REDIRECTS: usize = 5;
const USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Safari/537.36 Hina";

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Hit {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Page {
    pub url: String,
    pub title: String,
    pub text: String,
    pub truncated: bool,
}

/// A client that refuses redirects to private addresses.
fn client() -> &'static reqwest::Client {
    static C: OnceLock<reqwest::Client> = OnceLock::new();
    C.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(25))
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                if attempt.previous().len() >= MAX_REDIRECTS {
                    attempt.error("too many redirects")
                } else if blocked_url(attempt.url()).is_some() {
                    attempt.error("redirected to a private address")
                } else {
                    attempt.follow()
                }
            }))
            .build()
            .expect("web client")
    })
}

/// Private, loopback, link-local and other non-public addresses.
pub fn private_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let o = v.octets();
            v.is_private()
                || v.is_loopback()
                || v.is_link_local()
                || v.is_unspecified()
                || v.is_broadcast()
                || v.is_multicast()
                || v.is_documentation()
                || o[0] == 0
                || (o[0] == 100 && (64..128).contains(&o[1])) // carrier-grade NAT
                || (o[0] == 198 && (o[1] == 18 || o[1] == 19)) // benchmarking
                || o[0] >= 240
        }
        IpAddr::V6(v) => {
            if let Some(v4) = v.to_ipv4_mapped() {
                return private_ip(IpAddr::V4(v4));
            }
            let s = v.segments();
            v.is_loopback()
                || v.is_unspecified()
                || v.is_multicast()
                || (s[0] & 0xfe00) == 0xfc00 // unique local
                || (s[0] & 0xffc0) == 0xfe80 // link local
        }
    }
}

/// Why a URL may not be fetched (without looking up the name), if it may not.
pub fn blocked_url(url: &reqwest::Url) -> Option<&'static str> {
    if !matches!(url.scheme(), "http" | "https") {
        return Some("only http and https addresses can be opened");
    }
    match url.host() {
        None => Some("the address has no host"),
        Some(url::Host::Ipv4(ip)) if private_ip(IpAddr::V4(ip)) => Some("addresses on this computer or the local network can't be opened"),
        Some(url::Host::Ipv6(ip)) if private_ip(IpAddr::V6(ip)) => Some("addresses on this computer or the local network can't be opened"),
        Some(url::Host::Domain(d)) => {
            let d = d.trim_end_matches('.').to_lowercase();
            let local = d == "localhost"
                || [".localhost", ".local", ".lan", ".home", ".internal", ".intranet", ".corp", ".home.arpa"].iter().any(|s| d.ends_with(s))
                || !d.contains('.');
            local.then_some("addresses on this computer or the local network can't be opened")
        }
        _ => None,
    }
}

/// Check the name resolves only to public addresses.
async fn check_dns(url: &reqwest::Url) -> Result<(), String> {
    let Some(url::Host::Domain(host)) = url.host() else { return Ok(()) };
    let port = url.port_or_known_default().unwrap_or(443);
    let addrs = tokio::net::lookup_host((host, port)).await.map_err(|e| format!("can't find {host}: {e}"))?;
    let mut any = false;
    for a in addrs {
        any = true;
        if private_ip(a.ip()) {
            return Err("that address points to this computer or the local network".into());
        }
    }
    if any { Ok(()) } else { Err(format!("can't find {host}")) }
}

/// Search the web. Uses Brave Search when a key is given, else DuckDuckGo.
pub async fn search(query: &str, brave_key: Option<String>) -> Result<(Vec<Hit>, &'static str), String> {
    let query = query.trim();
    if query.is_empty() {
        return Err("empty search".into());
    }
    if let Some(key) = brave_key.filter(|k| !k.trim().is_empty()) {
        return brave(query, key.trim()).await.map(|h| (h, "Brave Search"));
    }
    duckduckgo(query).await.map(|h| (h, "DuckDuckGo"))
}

async fn brave(query: &str, key: &str) -> Result<Vec<Hit>, String> {
    let r = client()
        .get("https://api.search.brave.com/res/v1/web/search")
        .query(&[("q", query), ("count", "8")])
        .header("Accept", "application/json")
        .header("X-Subscription-Token", key)
        .send()
        .await
        .map_err(|e| format!("Brave Search: {e}"))?;
    let status = r.status();
    if status.as_u16() == 401 || status.as_u16() == 403 {
        return Err("Brave Search refused the API key (check it in Settings → AI → Internet)".into());
    }
    if !status.is_success() {
        return Err(format!("Brave Search answered {status}"));
    }
    let v: serde_json::Value = r.json().await.map_err(|e| format!("Brave Search: {e}"))?;
    Ok(parse_brave(&v))
}

pub fn parse_brave(v: &serde_json::Value) -> Vec<Hit> {
    v["web"]["results"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|r| {
                    Some(Hit {
                        title: strip_tags(r["title"].as_str()?),
                        url: r["url"].as_str()?.to_string(),
                        snippet: strip_tags(r["description"].as_str().unwrap_or("")),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

async fn duckduckgo(query: &str) -> Result<Vec<Hit>, String> {
    let r = client()
        .post("https://html.duckduckgo.com/html/")
        .form(&[("q", query), ("kl", "wt-wt")])
        .send()
        .await
        .map_err(|e| format!("DuckDuckGo: {e}"))?;
    if !r.status().is_success() {
        return Err(format!("DuckDuckGo answered {}; try again later, or add a Brave Search key in Settings", r.status()));
    }
    let html = r.text().await.map_err(|e| e.to_string())?;
    let hits = parse_duckduckgo(&html);
    if hits.is_empty() && html.contains("anomaly") {
        return Err("DuckDuckGo is blocking automatic searches right now; add a Brave Search key in Settings → AI → Internet".into());
    }
    Ok(hits)
}

/// Results of DuckDuckGo's HTML page (ads left out).
pub fn parse_duckduckgo(html: &str) -> Vec<Hit> {
    let mut hits = Vec::new();
    let mut rest = html;
    while let Some(at) = rest.find("class=\"result__a\"") {
        let tag_start = rest[..at].rfind('<').unwrap_or(at);
        let tag_end = rest[at..].find('>').map(|e| at + e + 1).unwrap_or(rest.len());
        let tag = &rest[tag_start..tag_end];
        let close = rest[tag_end..].find("</a>").map(|e| tag_end + e).unwrap_or(tag_end);
        let title = strip_tags(&rest[tag_end..close]);
        let href = attr(tag, "href").unwrap_or_default();
        let next = rest[close..].find("class=\"result__a\"").map(|e| close + e).unwrap_or(rest.len());
        let block = &rest[close..next];
        let snippet = block
            .find("class=\"result__snippet\"")
            .and_then(|s| {
                let start = block[s..].find('>').map(|e| s + e + 1)?;
                let end = block[start..].find("</a>").or_else(|| block[start..].find("</td>")).map(|e| start + e)?;
                Some(strip_tags(&block[start..end]))
            })
            .unwrap_or_default();
        if let Some(url) = ddg_target(&href)
            && !url.contains("duckduckgo.com/y.js")
            && !title.is_empty()
        {
            hits.push(Hit { title, url, snippet });
        }
        rest = &rest[close..];
        if hits.len() >= 10 {
            break;
        }
    }
    hits
}

/// The real address behind a DuckDuckGo result link.
fn ddg_target(href: &str) -> Option<String> {
    let href = decode_entities(href);
    if let Some(q) = href.split_once("uddg=").map(|(_, q)| q) {
        let enc = q.split('&').next().unwrap_or(q);
        return Some(percent_decode(enc));
    }
    (href.starts_with("http://") || href.starts_with("https://")).then_some(href)
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let key = format!(" {name}=\"");
    let s = tag.find(&key)? + key.len();
    let e = tag[s..].find('"')?;
    Some(tag[s..s + e].to_string())
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => {
                match std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                    Some(v) => {
                        out.push(v);
                        i += 3;
                        continue;
                    }
                    None => out.push(b'%'),
                }
            }
            b'+' => out.push(b' '),
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn decode_entities(s: &str) -> String {
    s.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#x27;", "'").replace("&#39;", "'").replace("&nbsp;", " ")
}

fn strip_tags(s: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in s.chars() {
        match c {
            '<' => inside = true,
            '>' => inside = false,
            c if !inside => out.push(c),
            _ => {}
        }
    }
    decode_entities(&out).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Read a public web page as text (HTML, plain text, JSON or PDF), at most `max_chars`.
pub async fn read_page(address: &str, max_chars: usize) -> Result<Page, String> {
    let mut address = address.trim().to_string();
    if !address.contains("://") {
        address = format!("https://{address}");
    }
    let url = reqwest::Url::parse(&address).map_err(|_| format!("\"{address}\" is not a web address"))?;
    if let Some(why) = blocked_url(&url) {
        return Err(why.into());
    }
    check_dns(&url).await?;
    let mut r = client().get(url.clone()).send().await.map_err(|e| format!("couldn't open the page: {e}"))?;
    let final_url = r.url().clone();
    check_dns(&final_url).await?;
    if !r.status().is_success() {
        return Err(format!("the site answered {}", r.status()));
    }
    let kind = r.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_lowercase();
    let mut body = Vec::new();
    let mut cut = false;
    while let Some(chunk) = r.chunk().await.map_err(|e| e.to_string())? {
        body.extend_from_slice(&chunk);
        if body.len() > MAX_PAGE_BYTES {
            body.truncate(MAX_PAGE_BYTES);
            cut = true;
            break;
        }
    }
    let (title, text) = if kind.contains("pdf") || body.starts_with(b"%PDF") {
        if cut {
            return Err("the PDF is too big to read here (over 3 MB); download it and send it to me".into());
        }
        let tmp = std::env::temp_dir().join(format!("hina-web-{}.pdf", std::process::id()));
        std::fs::write(&tmp, &body).map_err(|e| e.to_string())?;
        let text = crate::docs::extract(&tmp);
        let _ = std::fs::remove_file(&tmp);
        (String::new(), text?)
    } else if kind.contains("html") || kind.is_empty() {
        let html = String::from_utf8_lossy(&body);
        let title = html
            .find("<title")
            .and_then(|s| {
                let start = html[s..].find('>').map(|e| s + e + 1)?;
                let end = html[start..].find("</title>").map(|e| start + e)?;
                Some(strip_tags(&html[start..end]))
            })
            .unwrap_or_default();
        (title, crate::docs::html(&html))
    } else if kind.starts_with("text/") || kind.contains("json") || kind.contains("xml") {
        (String::new(), String::from_utf8_lossy(&body).into_owned())
    } else {
        return Err(format!("this page is not text ({kind}); I can only read web pages, text and PDFs"));
    };
    let total = text.chars().count();
    Ok(Page {
        url: final_url.to_string(),
        title,
        text: text.chars().take(max_chars).collect(),
        truncated: cut || total > max_chars,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(s: &str) -> reqwest::Url {
        reqwest::Url::parse(s).unwrap()
    }

    #[test]
    fn private_addresses_are_refused() {
        for bad in [
            "http://localhost:8080/",
            "http://127.0.0.1/",
            "http://192.168.1.1/admin",
            "http://10.0.0.5",
            "http://172.20.0.1",
            "http://169.254.169.254/latest/meta-data",
            "http://[::1]/",
            "http://[fd00::1]/",
            "http://[::ffff:127.0.0.1]/",
            "http://router.lan/",
            "http://printer.local/",
            "http://intranet/",
            "file:///etc/passwd",
            "ftp://example.com/",
            "http://0.0.0.0/",
            "http://100.64.0.1/",
        ] {
            assert!(blocked_url(&u(bad)).is_some(), "{bad}");
        }
        for ok in ["https://vi.wikipedia.org/wiki/Hà_Nội", "http://example.com/a?b=c", "https://8.8.8.8/"] {
            assert!(blocked_url(&u(ok)).is_none(), "{ok}");
        }
    }

    #[test]
    fn duckduckgo_results_are_parsed() {
        let html = r#"
        <div class="result results_links"><h2 class="result__title">
          <a rel="nofollow" class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Fexample.com%2Fa%3Fx%3D1%26y%3D2&amp;rut=abc">Example <b>Site</b></a></h2>
          <a class="result__snippet" href="x">The <b>best</b> example &amp; more.</a></div>
        <div class="result"><a class="result__a" href="https://duckduckgo.com/y.js?ad_domain=ads.com">Ad</a></div>
        <div class="result"><a class="result__a" href="https://second.org/">Second</a>
          <a class="result__snippet">Two</a></div>"#;
        let hits = parse_duckduckgo(html);
        assert_eq!(
            hits,
            vec![
                Hit { title: "Example Site".into(), url: "https://example.com/a?x=1&y=2".into(), snippet: "The best example & more.".into() },
                Hit { title: "Second".into(), url: "https://second.org/".into(), snippet: "Two".into() },
            ]
        );
    }

    #[test]
    fn brave_results_are_parsed() {
        let v = serde_json::json!({"web": {"results": [
            {"title": "Hà <strong>Nội</strong>", "url": "https://a.vn", "description": "Thủ đô"},
            {"title": "no url"}
        ]}});
        assert_eq!(parse_brave(&v), vec![Hit { title: "Hà Nội".into(), url: "https://a.vn".into(), snippet: "Thủ đô".into() }]);
    }

    #[test]
    fn percent_decoding() {
        assert_eq!(percent_decode("https%3A%2F%2Fvi.wikipedia.org%2Fwiki%2FH%C3%A0_N%E1%BB%99i"), "https://vi.wikipedia.org/wiki/Hà_Nội");
        assert_eq!(percent_decode("a%2"), "a%2");
    }

    /// `cargo test web_live -- --ignored --nocapture` (needs the internet).
    #[tokio::test]
    #[ignore]
    async fn web_live() {
        let (hits, engine) = search("Tauri desktop framework", None).await.unwrap();
        println!("{engine}: {hits:#?}");
        assert!(!hits.is_empty());
        let p = read_page("https://example.com", 2000).await.unwrap();
        println!("{} — {}", p.title, p.text);
        assert_eq!(p.title, "Example Domain");
        assert!(p.text.contains("documentation examples"));
        assert!(read_page("http://localhost:1420", 100).await.is_err());
    }
}
