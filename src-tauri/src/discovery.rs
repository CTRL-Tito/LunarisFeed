use crate::{net, reader::absolute, Result};
use scraper::{Html, Selector};

const HEAD_LIMIT: usize = 256 * 1024;
const FEED_LIMIT: usize = 8_000_000;

pub enum Document {
    Feed(Vec<u8>),
    Site(Vec<String>),
}

fn candidates(bytes: &[u8], page: &str) -> Vec<String> {
    let html = Html::parse_document(&String::from_utf8_lossy(bytes));
    let base = html
        .select(&Selector::parse("base[href]").unwrap())
        .next()
        .and_then(|node| absolute(page, node.attr("href")?))
        .unwrap_or_else(|| page.to_owned());
    let mut links = Vec::new();
    for node in html.select(&Selector::parse("link[rel][type][href]").unwrap()) {
        let rel = node.attr("rel").unwrap_or("");
        if !rel
            .split_ascii_whitespace()
            .any(|v| v.eq_ignore_ascii_case("alternate"))
        {
            continue;
        }
        let mime = node
            .attr("type")
            .unwrap_or("")
            .split(';')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        if !matches!(
            mime.as_str(),
            "application/rss+xml"
                | "application/atom+xml"
                | "application/feed+json"
                | "application/json"
                | "application/rdf+xml"
                | "application/json+feed"
        ) {
            continue;
        }
        let Some(link) = absolute(&base, node.attr("href").unwrap_or("")) else {
            continue;
        };
        if link != page && !links.contains(&link) {
            links.push(link)
        }
        if links.len() == 3 {
            break;
        }
    }
    links
}

// For HTML, stop downloading as soon as the closing head tag is seen.
// XML and JSON go straight to feed-rs without a second request.
pub async fn read(mut response: reqwest::Response) -> Result<Document> {
    let mut data = Vec::new();
    let mut site = false;
    let html = net::header(&response, reqwest::header::CONTENT_TYPE)
        .to_ascii_lowercase()
        .contains("html");
    while let Some(chunk) = response.chunk().await.map_err(net::network_error)? {
        let before = data.len();
        if before + chunk.len() > FEED_LIMIT {
            return Err("large".into());
        }
        data.extend_from_slice(&chunk);
        if !site && before < 4096 {
            let prefix =
                String::from_utf8_lossy(&data[..data.len().min(4096)]).to_ascii_lowercase();
            let start = prefix.trim_start_matches(['\u{feff}', ' ', '\t', '\r', '\n']);
            let direct = ["<rss", "<feed", "<rdf:rdf", "{"]
                .iter()
                .any(|v| start.starts_with(v))
                || (start.starts_with("<?xml") && !prefix.contains("<html"));
            site = !direct
                && (prefix.contains("<!doctype html")
                    || prefix.contains("<html")
                    || prefix.contains("<head>")
                    || (html && (data.len() >= 4096 || prefix.contains("<link"))));
        }
        if site {
            if let Some(index) = data[before.saturating_sub(6)..]
                .windows(7)
                .position(|w| w.eq_ignore_ascii_case(b"</head>"))
            {
                data.truncate(before.saturating_sub(6) + index + 7);
                break;
            }
            if data.len() >= HEAD_LIMIT {
                data.truncate(HEAD_LIMIT);
                break;
            }
        }
    }
    if !site {
        return Ok(Document::Feed(data));
    }
    let url = response.url().to_string();
    let links = tokio::task::spawn_blocking(move || candidates(&data, &url))
        .await
        .map_err(|_| "discovery")?;
    if links.is_empty() {
        return Err("discovery".into());
    }
    Ok(Document::Site(links))
}

#[test]
fn resolves_relative_alternates_and_ignores_unsafe_links() {
    let html = br#"<html><head><base href="/news/">
        <link rel="alternate" type="application/rss+xml" href="http://127.0.0.1:3000/">
        <link rel="alternate" type="text/html" href="//cdn.org">
        <link rel="ALTERNATE" type="application/rss+xml; charset=utf-8" href="rss?a=1&amp;b=2">
        <link rel="alternate" type="application/rss+xml" href="rss?a=1&amp;b=2">
        <link rel="next alternate" type="application/atom+xml" href="/feed">
        <link rel="alternate" type="application/feed+json" href="//site.org/index.json">
    </head></html>"#;
    assert_eq!(
        candidates(html, "https://site.org/"),
        vec![
            "https://site.org/news/rss?a=1&b=2",
            "https://site.org/feed",
            "https://site.org/index.json"
        ]
    );
}
