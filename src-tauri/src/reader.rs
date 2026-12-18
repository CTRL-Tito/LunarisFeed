use crate::{net, App, Result};
use rusqlite::params;
use scraper::{Html, Node};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, time::Duration};
use tauri::State;
use url::Url;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Block {
    pub kind: String,
    pub value: String,
}
pub fn plain(blocks: &[Block]) -> String {
    blocks
        .iter()
        .filter(|b| b.kind != "img")
        .map(|b| b.value.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}
pub fn absolute(base: &str, link: &str) -> Option<String> {
    let u = Url::parse(base).ok()?.join(link.trim()).ok()?;
    net::url(u.as_str()).ok().map(Into::into)
}
fn flush(out: &mut Vec<Block>, buf: &mut String, kind: &str) {
    let s = buf.split_whitespace().collect::<Vec<_>>().join(" ");
    buf.clear();
    if !s.is_empty() {
        out.push(Block {
            kind: kind.into(),
            value: s,
        })
    }
}
// Only text and individually validated images cross the WebView boundary.
pub fn blocks(html: &str, base: &str) -> Vec<Block> {
    let doc = Html::parse_fragment(html);
    let mut out = vec![];
    let mut buf = String::new();
    let mut ignored = 0;
    let mut images = 0;
    let mut kind = "p";
    for edge in doc.tree.root().traverse() {
        if out.len() >= 1200 {
            break;
        }
        let (node, open) = match edge {
            ego_tree::iter::Edge::Open(n) => (n, true),
            ego_tree::iter::Edge::Close(n) => (n, false),
        };
        match node.value() {
            Node::Element(e) => {
                let tag = e.name();
                if matches!(
                    tag,
                    "script"
                        | "noscript"
                        | "style"
                        | "iframe"
                        | "nav"
                        | "footer"
                        | "svg"
                        | "button"
                        | "form"
                        | "template"
                        | "aside"
                        | "audio"
                        | "video"
                ) {
                    if open {
                        ignored += 1
                    } else {
                        ignored -= 1
                    }
                    continue;
                }
                if ignored != 0 {
                    continue;
                }
                if matches!(
                    tag,
                    "p" | "div"
                        | "br"
                        | "h1"
                        | "h2"
                        | "h3"
                        | "h4"
                        | "li"
                        | "blockquote"
                        | "pre"
                        | "figcaption"
                        | "figure"
                        | "section"
                        | "tr"
                ) {
                    flush(&mut out, &mut buf, kind);
                    kind = if !open {
                        "p"
                    } else {
                        match tag {
                            "h1" | "h2" | "h3" | "h4" => "h",
                            "li" => "li",
                            "blockquote" => "quote",
                            "figcaption" => "caption",
                            _ => "p",
                        }
                    };
                }
                if open && tag == "img" && images < 30 {
                    if let Some(value) = ["data-src", "data-original", "src"]
                        .iter()
                        .filter_map(|k| e.attr(k))
                        .filter(|s| !s.is_empty())
                        .find_map(|s| absolute(base, s))
                    {
                        flush(&mut out, &mut buf, kind);
                        out.push(Block {
                            kind: "img".into(),
                            value,
                        });
                        images += 1;
                    }
                }
            }
            Node::Text(t) if open && ignored == 0 => buf.push_str(t),
            _ => (),
        }
    }
    flush(&mut out, &mut buf, kind);
    out
}
fn extract(html: &str, link: &str) -> Option<Vec<Block>> {
    let config = dom_smoothie::Config {
        max_elements_to_parse: 18000,
        ..Default::default()
    };
    let mut parser = dom_smoothie::Readability::new(html, Some(link), Some(config)).ok()?;
    let a = parser.parse().ok()?;
    let mut result = blocks(&a.content, link);
    if !result.iter().any(|b| b.kind == "img") {
        if let Some(value) = a.image.and_then(|s| absolute(link, &s)) {
            result.insert(
                0,
                Block {
                    kind: "img".into(),
                    value,
                },
            );
        }
    }
    Some(result)
}
async fn fetch(state: &App, link: &str) -> Result<Vec<Block>> {
    let _permit = state.readers.acquire().await.unwrap();
    let res = net::get(&state.client, link, "", "").await?;
    let base = res.url().to_string();
    let mime = net::header(&res, reqwest::header::CONTENT_TYPE).to_ascii_lowercase();
    if !mime.is_empty() && !mime.contains("html") {
        return Err("invalid".into());
    }
    let encoding = mime
        .split("charset=")
        .nth(1)
        .and_then(|s| encoding_rs::Encoding::for_label(s.trim_matches('"').as_bytes()))
        .unwrap_or(encoding_rs::UTF_8);
    let raw = net::bytes(res, 3_000_000).await?;
    tokio::task::spawn_blocking(move || extract(&encoding.decode(&raw).0, &base))
        .await
        .map_err(|_| "invalid")?
        .ok_or("invalid".into())
}
#[tauri::command]
pub async fn read(state: State<'_, App>, id: i64) -> Result<(Vec<Block>, bool)> {
    let (link, data, full, audio, media): (String, String, bool, String, String) =
        state.db()?.query_row(
            "SELECT link,blocks,full,audio,media FROM articles WHERE id=?",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )?;
    let original: Vec<Block> = serde_json::from_str(&data)?;
    let podcast = !audio.is_empty() || crate::audio::mime(&media, "").is_some();
    if !full && !link.is_empty() && !podcast {
        if let Ok(parsed) = fetch(&state, &net::article_link(&link)).await {
            let body = plain(&parsed);
            if body.len() > 120 && body.len() >= plain(&original).len() * 2 / 3 {
                let mut c = state.db()?;
                let tx = c.transaction()?;
                tx.execute(
                    "UPDATE articles SET blocks=?, full=1 WHERE id=?",
                    params![serde_json::to_string(&parsed)?, id],
                )?;
                tx.execute("UPDATE search SET body=? WHERE rowid=?", params![body, id])?;
                tx.execute("DELETE FROM translations WHERE article=?", [id])?;
                tx.commit()?;
                return Ok((parsed, true));
            }
        }
    }
    Ok((original, full))
}
const LIMIT: u64 = 96 * 1024 * 1024;
pub fn prune(dir: &Path, reserve: u64) -> std::io::Result<()> {
    let mut total = reserve;
    let mut files = vec![];
    for entry in fs::read_dir(dir)?.flatten() {
        if !entry.file_type()?.is_file() {
            continue;
        }
        // A portable directory can predate the app. Only evict our hash keys.
        let path = entry.path();
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        if stem.len() != 64
            || !stem.bytes().all(|b| b.is_ascii_hexdigit())
            || !matches!(
                path.extension().and_then(|s| s.to_str()),
                Some("jpg" | "png" | "webp" | "part")
            )
        {
            continue;
        }
        let m = entry.metadata()?;
        let when = m.modified()?;
        if when.elapsed().unwrap_or_default() > Duration::from_secs(7 * 86400) {
            let _ = fs::remove_file(entry.path());
            continue;
        }
        total += m.len();
        files.push((when, m.len(), entry.path()));
    }
    if total > LIMIT {
        files.sort_unstable();
        for (_, len, p) in files {
            if fs::remove_file(p).is_ok() {
                total -= len
            }
            if total <= LIMIT * 4 / 5 {
                break;
            }
        }
    }
    Ok(())
}
#[tauri::command]
pub async fn image(state: State<'_, App>, url: String) -> Result<String> {
    let _permit = state.images.acquire().await.unwrap();
    let hash = format!("{:x}", Sha256::digest(url.as_bytes()));
    for ext in ["jpg", "png", "webp"] {
        let path = state.cache.join(format!("{hash}.{ext}"));
        if path.is_file() {
            return Ok(path.to_string_lossy().into());
        }
    }
    let response = net::get(&state.client, &url, "", "").await?;
    let raw = net::bytes(response, 4_000_000).await?;
    let ext = if raw.starts_with(&[255, 216, 255]) {
        "jpg"
    } else if raw.starts_with(b"\x89PNG\r\n\x1a\n") {
        "png"
    } else if raw.starts_with(b"RIFF") && raw.get(8..12) == Some(b"WEBP") {
        "webp"
    } else {
        return Err("invalid".into());
    };
    let size = imagesize::blob_size(&raw).map_err(|_| "invalid")?;
    if !(20..=6000).contains(&size.width)
        || !(20..=6000).contains(&size.height)
        || size.width * size.height > 10_000_000
    {
        return Err("large".into());
    }
    let dir = state.cache.clone();
    let path = dir.join(format!("{hash}.{ext}"));
    let _write = state.write.lock().await;
    tokio::task::spawn_blocking(move || {
        if !path.exists() {
            prune(&dir, raw.len() as u64)?;
            let part = path.with_extension("part");
            fs::write(&part, raw)?;
            fs::rename(part, &path)?;
        }
        Ok(path.to_string_lossy().into_owned())
    })
    .await
    .map_err(|_| "storage")?
}
#[test]
fn strips_active_markup() {
    let result=blocks("<script>alert(1)</script><p onclick=x>Hello <b>world</b></p><img src='/photo.jpg'><img src='data:x'><img src='http://localhost/a'>","https://example.com/post");
    assert_eq!(plain(&result), "Hello world");
    assert_eq!(result.len(), 2);
    assert_eq!(result[1].value, "https://example.com/photo.jpg");
}

#[test]
fn readability_keeps_article_and_rejects_navigation() {
    let paragraph = "A report from the observatory explains how the planet was detected, and why the observations are important for future experiments. ".repeat(5);
    let html = format!("<html><head><title>Observatory</title></head><body><nav>Sign in</nav><article><h1>Observatory</h1><p>{paragraph}</p><img src='/planet.jpg'><p>{paragraph}</p></article><footer>Footer text</footer></body></html>");
    let article = extract(&html, "https://example.com/space/report").unwrap();
    let body = plain(&article);
    assert!(body.contains("planet was detected"));
    assert!(!body.contains("Sign in") && !body.contains("Footer text"));
    assert!(article
        .iter()
        .any(|b| b.value == "https://example.com/planet.jpg"));
}

#[test]
fn cache_reserves_space_before_write() {
    let dir = std::env::temp_dir().join(format!("lunaris-cache-test-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let file = dir.join(format!("{}.jpg", "a".repeat(64)));
    fs::write(&file, [0u8; 100]).unwrap();
    prune(&dir, LIMIT - 50).unwrap();
    assert!(!file.exists());
    fs::remove_dir(dir).unwrap();
}
