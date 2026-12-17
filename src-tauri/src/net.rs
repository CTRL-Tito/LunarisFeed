use crate::Result;
use reqwest::{
    dns::{Addrs, Name, Resolve, Resolving},
    header::*,
    Client, Response,
};
use std::{net::IpAddr, sync::Arc, time::Duration};
use url::{Host, Url};

fn public(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(a) => !matches!(
            a.octets(),
            [0 | 10 | 127 | 224..=255, ..]
                | [100, 64..=127, ..]
                | [169, 254, ..]
                | [172, 16..=31, ..]
                | [192, 0 | 168, ..]
                | [192, 88, 99, _]
                | [198, 18 | 19, ..]
                | [198, 51, 100, _]
                | [203, 0, 113, _]
        ),
        IpAddr::V6(a) => {
            matches!(a.segments()[0], 0x2001..=0x3fff)
                && !matches!(
                    a.segments(),
                    [0x2001, 0..=0x1ff | 0xdb8, ..] | [0x2002, ..] | [0x3fff, ..]
                )
        }
    }
}

pub fn url(s: &str) -> Result<Url> {
    let u = Url::parse(s).map_err(|_| "invalid")?;
    let ok = match u.host() {
        Some(Host::Domain(d)) => d.contains('.') && !d.ends_with(".local"),
        Some(Host::Ipv4(a)) => public(a.into()),
        Some(Host::Ipv6(a)) => public(a.into()),
        None => false,
    };
    if !ok
        || !matches!(u.scheme(), "http" | "https")
        || u.password().is_some()
        || !u.username().is_empty()
        || s.len() > 4096
    {
        return Err("invalid".into());
    }
    Ok(u)
}

// Filter the exact addresses used by the connector, including after redirects.
struct Internet;
impl Resolve for Internet {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let addresses = tokio::net::lookup_host((name.as_str(), 0))
                .await?
                .filter(|a| public(a.ip()))
                .collect::<Vec<_>>();
            Ok(Box::new(addresses.into_iter()) as Addrs)
        })
    }
}
pub fn client() -> Client {
    Client::builder()
        .no_proxy()
        .dns_resolver(Arc::new(Internet))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("LunarisFeed/0.1 (RSS Reader)")
        .connect_timeout(Duration::from_secs(6))
        .timeout(Duration::from_secs(20))
        .pool_idle_timeout(Duration::from_secs(12))
        .pool_max_idle_per_host(1)
        .build()
        .unwrap()
}
pub async fn get(client: &Client, s: &str, etag: &str, modified: &str) -> Result<Response> {
    let mut current = url(s)?;
    for _ in 0..6 {
        let mut req = client.get(current.clone());
        if !etag.is_empty() {
            req = req.header(IF_NONE_MATCH, etag)
        }
        if !modified.is_empty() {
            req = req.header(IF_MODIFIED_SINCE, modified)
        }
        let res = req.send().await.map_err(|_| "network")?;
        if res.status().as_u16() == 304 || res.status().is_success() {
            return Ok(res);
        }
        if !res.status().is_redirection() {
            return Err("network".into());
        }
        let location = header(&res, LOCATION);
        let next = current.join(&location).map_err(|_| "invalid")?;
        if current.scheme() == "https" && next.scheme() != "https" {
            return Err("invalid".into());
        }
        current = url(next.as_str())?;
    }
    Err("network".into())
}
pub fn header(r: &Response, name: HeaderName) -> String {
    r.headers()
        .get(name)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_owned()
}
pub async fn bytes(mut r: Response, max: usize) -> Result<Vec<u8>> {
    if r.content_length().unwrap_or(0) > max as u64 {
        return Err("large".into());
    }
    let mut data = Vec::new();
    while let Some(chunk) = r.chunk().await.map_err(|_| "network")? {
        if data.len() + chunk.len() > max {
            return Err("large".into());
        }
        data.extend_from_slice(&chunk);
    }
    Ok(data)
}

#[test]
fn reject_unsafe_urls() {
    for input in [
        "file:///a",
        "javascript:x",
        "http://127.1",
        "http://[::ffff:192.168.1.1]",
        "http://user:secret@site.org",
        "http://169.254.169.254",
        "http://0x7f000001",
        "http://[::1]",
    ] {
        assert!(url(input).is_err(), "{input}")
    }
    assert!(url("https://example.org/rss").is_ok());
}
