//! Only the selected episode gets a stream. The WebView decodes and buffers
//! media natively; Rust enforces public destinations on every HTTP redirect.
use crate::{net, App, Result};
use std::{sync::Mutex, time::Duration};
use tauri::State;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    task::{JoinHandle, JoinSet},
};

pub fn mime(link: &str, content_type: &str) -> Option<&'static str> {
    if link.is_empty() {
        return None;
    }
    let kind = content_type.split(';').next()?.trim().to_ascii_lowercase();
    if kind.starts_with("video/") || kind.starts_with("image/") {
        return None;
    }
    let ext = link
        .split(['?', '#'])
        .next()?
        .rsplit('.')
        .next()?
        .to_ascii_lowercase();
    Some(match kind.as_str() {
        "audio/mpeg" | "audio/mp3" | "audio/x-mp3" => "audio/mpeg",
        "audio/mp4" | "audio/x-m4a" | "audio/m4a" => "audio/mp4",
        "audio/ogg" | "audio/opus" | "application/ogg" => "audio/ogg",
        "audio/aac" | "audio/x-aac" => "audio/aac",
        "audio/wav" | "audio/x-wav" | "audio/wave" => "audio/wav",
        "audio/webm" => "audio/webm",
        "audio/flac" | "audio/x-flac" => "audio/flac",
        _ => match ext.as_str() {
            "mp3" | "mp2" => "audio/mpeg",
            "m4a" | "m4b" => "audio/mp4",
            "ogg" | "oga" | "opus" => "audio/ogg",
            "aac" => "audio/aac",
            "flac" => "audio/flac",
            "wav" => "audio/wav",
            _ if kind.starts_with("audio/") => "audio/mpeg",
            _ => return None,
        },
    })
}

#[derive(Default)]
pub struct Player(Mutex<Option<JoinHandle<()>>>);
impl Player {
    pub fn stop(&self) {
        if let Some(task) = self.0.lock().unwrap().take() {
            task.abort()
        }
    }
}

#[tauri::command]
pub fn stop_episode(state: State<App>) {
    state.player.stop()
}

#[tauri::command]
pub async fn play_episode(state: State<'_, App>, id: i64) -> Result<String> {
    let (url, format): (String, String) =
        state
            .db()?
            .query_row("SELECT media,audio FROM articles WHERE id=?", [id], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })?;
    let format = mime(&url, &format).ok_or("invalid")?;
    net::url(&url)?;
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let addr = listener.local_addr()?;
    let mut key = [0; 16];
    getrandom::fill(&mut key).map_err(|_| "invalid")?;
    let token = format!("/episode/{:032x}", u128::from_le_bytes(key));
    let source = format!("http://{addr}{token}");
    let client = state.client.clone();
    // An unguessable path maps to one database entry, never to a URL provided
    // by an HTTP caller. Dropping the task also cancels outstanding seeks.
    let task = tokio::spawn(async move {
        let mut requests = JoinSet::new();
        loop {
            tokio::select! {
                Some(_) = requests.join_next(), if !requests.is_empty()=>{},
                incoming=listener.accept(), if requests.len()<4=>{
                    let Ok((socket,_))=incoming else{break};
                    let (url,token,client)=(url.clone(),token.clone(),client.clone());
                    requests.spawn(async move{
                        let _=relay(socket,&token,&client,&url,format).await;
                    });
                }
            }
        }
    });
    if let Some(old) = state.player.0.lock().unwrap().replace(task) {
        old.abort()
    }
    Ok(source)
}

fn parse_request<'a>(raw: &'a [u8], token: &str) -> Option<(bool, &'a str)> {
    let mut headers = [httparse::EMPTY_HEADER; 48];
    let mut req = httparse::Request::new(&mut headers);
    if !req.parse(raw).ok()?.is_complete() || req.path? != token {
        return None;
    }
    let head = match req.method? {
        "GET" => false,
        "HEAD" => true,
        _ => return None,
    };
    let mut range = "";
    for h in req.headers {
        if h.name.eq_ignore_ascii_case("range") {
            range = std::str::from_utf8(h.value).ok()?;
            let (from, to) = range.strip_prefix("bytes=")?.split_once('-')?;
            if from.is_empty() && to.is_empty()
                || [from, to]
                    .iter()
                    .any(|v| !v.is_empty() && v.parse::<u64>().is_err())
            {
                return None;
            }
        }
    }
    Some((head, range))
}

async fn relay(
    mut socket: TcpStream,
    token: &str,
    client: &reqwest::Client,
    url: &str,
    format: &str,
) -> Result<()> {
    let mut buf = [0; 8192];
    let raw = tokio::time::timeout(Duration::from_secs(5), async {
        let mut n = 0;
        loop {
            let read = socket.read(&mut buf[n..]).await?;
            if read == 0 {
                return Err(crate::Error("invalid"));
            }
            n += read;
            if buf[..n].windows(4).any(|b| b == b"\r\n\r\n") {
                return Ok(n);
            }
        }
    })
    .await
    .map_err(|_| "timeout")??;
    let (head, range) = parse_request(&buf[..raw], token).ok_or("invalid")?;
    let mut upstream = net::request(client, url, "", "", Some(range)).await?;
    use reqwest::header::*;
    let status = match upstream.status().as_u16() {
        200 => "200 OK",
        206 => "206 Partial Content",
        _ => return Err("network".into()),
    };
    let content_type = net::header(&upstream, CONTENT_TYPE).to_ascii_lowercase();
    if content_type.starts_with("text/")
        || content_type.contains("html")
        || content_type.contains("json")
    {
        return Err("invalid".into());
    }
    let kind = mime("stream", &content_type).unwrap_or(format);
    let mut response=format!("HTTP/1.1 {status}\r\nConnection: close\r\nContent-Type: {kind}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n");
    if let Some(len) = upstream.content_length() {
        response.push_str(&format!("Content-Length: {len}\r\n"))
    }
    if upstream.status().as_u16() == 206
        || net::header(&upstream, ACCEPT_RANGES).eq_ignore_ascii_case("bytes")
    {
        response.push_str("Accept-Ranges: bytes\r\n");
    }
    if upstream.status().as_u16() == 206 {
        let value = net::header(&upstream, CONTENT_RANGE);
        if !value.starts_with("bytes ") {
            return Err("invalid".into());
        }
        response.push_str(&format!("Content-Range: {value}\r\n"));
    }
    response.push_str("\r\n");
    socket.write_all(response.as_bytes()).await?;
    if !head {
        while let Some(chunk) = upstream.chunk().await.map_err(net::network_error)? {
            socket.write_all(&chunk).await?;
        }
    }
    Ok(())
}

#[test]
fn relay_only_accepts_this_episode_and_single_ranges() {
    let good = b"GET /a HTTP/1.1\r\nRange: bytes=123-\r\n\r\n";
    assert_eq!(parse_request(good, "/a"), Some((false, "bytes=123-")));
    assert!(parse_request(good, "/b").is_none());
    assert!(parse_request(b"GET /a HTTP/1.1\r\nRange: bytes=1-5,8-10\r\n\r\n", "/a").is_none());
    assert_eq!(
        mime("https://cdn.org/ABC.M4A?key=42", ""),
        Some("audio/mp4")
    );
    assert_eq!(
        mime("https://cdn.org/stream", "audio/mpeg"),
        Some("audio/mpeg")
    );
    assert_eq!(mime("https://cdn.org/stream", "video/mp4"), None);
}

#[tokio::test]
async fn forwards_seek_without_fetching_the_whole_episode() {
    let origin = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let proxy = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let client = reqwest::Client::builder()
        .no_proxy()
        .resolve("podcast.example", origin.local_addr().unwrap())
        .build()
        .unwrap();
    let server = tokio::spawn(async move {
        let (mut stream, _) = origin.accept().await.unwrap();
        let mut headers = Vec::new();
        while !headers.ends_with(b"\r\n\r\n") {
            headers.push(stream.read_u8().await.unwrap());
        }
        let headers = String::from_utf8(headers).unwrap().to_ascii_lowercase();
        assert!(headers.contains("range: bytes=100-103\r\n"));
        assert!(headers.contains("accept-encoding: identity\r\n"));
        stream.write_all(b"HTTP/1.1 206 Partial Content\r\nContent-Type: audio/mpeg\r\nContent-Length: 4\r\nContent-Range: bytes 100-103/12000\r\n\r\nABCD").await.unwrap();
    });
    let mut browser = TcpStream::connect(proxy.local_addr().unwrap())
        .await
        .unwrap();
    let (socket, _) = proxy.accept().await.unwrap();
    browser
        .write_all(b"GET /token HTTP/1.1\r\nRange: bytes=100-103\r\n\r\n")
        .await
        .unwrap();
    tokio::time::timeout(
        Duration::from_secs(5),
        relay(
            socket,
            "/token",
            &client,
            "http://podcast.example/audio",
            "audio/mpeg",
        ),
    )
    .await
    .unwrap()
    .unwrap();
    server.await.unwrap();
    let mut response = String::new();
    browser.read_to_string(&mut response).await.unwrap();
    assert!(response.starts_with("HTTP/1.1 206 "));
    assert!(response.contains("Content-Range: bytes 100-103/12000\r\n"));
    assert!(response.ends_with("\r\n\r\nABCD"));
}
