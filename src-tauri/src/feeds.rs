use crate::{
    db::Prefs,
    net,
    reader::{absolute, blocks, plain},
    App, Result,
};
use futures_util::{stream, StreamExt};
use reqwest::header::{ETAG, LAST_MODIFIED};
use rusqlite::{params, Connection};
use serde::Deserialize;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

#[derive(Deserialize, Default)]
pub struct Subscription {
    pub url: String,
    pub name: String,
    pub category: Option<i64>,
    pub notify: bool,
    pub favorite: bool,
}
#[derive(Default)]
struct Job {
    id: i64,
    sub: Subscription,
    etag: String,
    modified: String,
    first: bool,
}

fn ingest(
    c: &mut Connection,
    job: Job,
    base: &str,
    etag: String,
    modified: String,
    bytes: &[u8],
) -> Result<(i64, Vec<String>)> {
    let feed = feed_rs::parser::Builder::new()
        .base_uri(Some(base))
        .build()
        .parse(bytes)
        .map_err(|_| "parse")?;
    let tx = c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let mut id = job.id;
    if id == 0 {
        let sub = job.sub;
        let name = if sub.name.trim().is_empty() {
            feed.title
                .map(|t| t.content)
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| net::url(base).unwrap().host_str().unwrap().to_owned())
        } else {
            sub.name
        };
        if tx.execute(
            "INSERT OR IGNORE INTO feeds(name,url,category,notify,favorite) VALUES(?,?,?,?,?)",
            params![
                name.trim().chars().take(150).collect::<String>(),
                sub.url,
                sub.category,
                sub.notify,
                sub.favorite
            ],
        )? == 0
        {
            return Err("duplicate".into());
        }
        id = tx.last_insert_rowid();
    }
    if tx.execute(
        "UPDATE feeds SET etag=?,modified=?,checked=unixepoch(),failed=0 WHERE id=?",
        params![etag, modified, id],
    )? == 0
    {
        return Err("invalid".into());
    }
    let mut inserted = Vec::new();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    for entry in feed.entries.into_iter().take(3000) {
        if tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM articles WHERE feed=? AND guid=?)",
            params![id, entry.id],
            |r| r.get::<_, bool>(0),
        )? {
            continue;
        }
        let link = entry
            .links
            .iter()
            .filter(|l| matches!(l.rel.as_deref(), None | Some("alternate")))
            .find_map(|l| absolute(base, &l.href))
            .or_else(|| net::url(&entry.id).ok().map(Into::into))
            .unwrap_or_default();
        let date = entry
            .published
            .or(entry.updated)
            .map(|d| d.timestamp().as_second())
            .unwrap_or(now)
            .min(now);
        let author = entry
            .authors
            .into_iter()
            .filter_map(|p| p.name)
            .collect::<Vec<_>>()
            .join(", ");
        let raw = entry
            .content
            .and_then(|c| c.body)
            .filter(|v| !v.trim().is_empty())
            .or_else(|| entry.summary.map(|s| s.content))
            .or_else(|| {
                entry
                    .media
                    .iter()
                    .find_map(|m| m.description.as_ref().map(|d| d.content.clone()))
            })
            .unwrap_or_default();
        let data = blocks(&raw, if link.is_empty() { base } else { &link });
        let body = plain(&data);
        let snippet = data
            .iter()
            .filter(|b| b.kind == "p" && b.value.len() > 45)
            .map(|b| b.value.as_str())
            .next()
            .unwrap_or(&body)
            .split_whitespace()
            .take(46)
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(230)
            .collect::<String>();
        let title = entry
            .title
            .map(|t| plain(&blocks(&t.content, base)))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| snippet.chars().take(100).collect());
        let mut image = entry
            .media
            .iter()
            .flat_map(|m| &m.thumbnails)
            .find_map(|t| absolute(base, &t.image.uri));
        let mut media = None;
        for item in entry.media.iter().flat_map(|m| &m.content) {
            if let Some(u) = &item.url {
                let mime = item
                    .content_type
                    .as_ref()
                    .map(ToString::to_string)
                    .unwrap_or_default();
                let path = u.path().to_ascii_lowercase();
                if mime.starts_with("image")
                    || [".jpg", ".jpeg", ".png", ".webp"]
                        .iter()
                        .any(|s| path.ends_with(s))
                {
                    image = absolute(base, u.as_str())
                } else if media.is_none() {
                    media = absolute(base, u.as_str())
                }
            }
        }
        for l in entry
            .links
            .iter()
            .filter(|l| l.rel.as_deref() == Some("enclosure"))
        {
            if l.media_type.as_deref().unwrap_or("").starts_with("image") {
                image = absolute(base, &l.href)
            } else {
                media = absolute(base, &l.href)
            }
        }
        let image = image
            .or_else(|| {
                data.iter()
                    .find(|b| b.kind == "img")
                    .map(|b| b.value.clone())
            })
            .unwrap_or_default();
        let title = if title.is_empty() {
            if link.is_empty() {
                entry.id.clone()
            } else {
                link.clone()
            }
        } else {
            title
        };
        let title = title.chars().take(500).collect::<String>();
        tx.execute(
            "INSERT INTO articles(feed,guid,title,link,date,author,image,media,snippet,blocks)
             VALUES(?,?,?,?,?,?,?,?,?,?)",
            params![
                id,
                entry.id,
                title,
                link,
                date,
                author,
                image,
                media.unwrap_or_default(),
                snippet,
                serde_json::to_string(&data)?
            ],
        )?;
        tx.execute(
            "INSERT INTO search(rowid,title,body) VALUES(?,?,?)",
            params![tx.last_insert_rowid(), title, body],
        )?;
        inserted.push(title);
    }
    tx.commit()?;
    Ok((id, inserted))
}
async fn update(app: &AppHandle, job: Job) -> Result<i64> {
    let state = app.state::<App>();
    let _permit = state.feeds.acquire().await.unwrap();
    let response = net::get(&state.client, &job.sub.url, &job.etag, &job.modified).await?;
    if response.status().as_u16() == 304 && job.id != 0 {
        state.db()?.execute(
            "UPDATE feeds SET checked=unixepoch(),failed=0 WHERE id=?",
            [job.id],
        )?;
        return Ok(job.id);
    }
    let base = response.url().to_string();
    let etag = net::header(&response, ETAG);
    let modified = net::header(&response, LAST_MODIFIED);
    let bytes = net::bytes(response, 8_000_000).await?;
    let alert = job.id != 0 && !job.first;
    let mut db = state.db()?;
    let (id, new) =
        tokio::task::spawn_blocking(move || ingest(&mut db, job, &base, etag, modified, &bytes))
            .await
            .map_err(|_| "parse")??;
    if alert && !new.is_empty() {
        let (name, notify): (String, bool) = state.db()?.query_row(
            "SELECT f.name, f.notify OR coalesce(c.notify,0)
             FROM feeds f LEFT JOIN categories c ON c.id=f.category WHERE f.id=?",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        if notify || Prefs::load(&state.db()?)?.notify {
            let body = if new.len() == 1 {
                new[0].clone()
            } else {
                format!("{} (+{})", new[0], new.len() - 1)
            };
            let _ = app.notification().builder().title(name).body(body).show();
        }
    }
    Ok(id)
}
#[tauri::command]
pub async fn subscribe(app: AppHandle, mut sub: Subscription) -> Result<i64> {
    sub.url = net::url(sub.url.trim())?.into();
    update(
        &app,
        Job {
            sub,
            ..Default::default()
        },
    )
    .await
}
#[tauri::command]
pub async fn sync(app: AppHandle) -> Result<usize> {
    let state = app.state::<App>();
    let Ok(_guard) = state.sync.try_lock() else {
        return Err("busy".into());
    };
    let jobs = {
        let db = state.db()?;
        let mut q = db.prepare("SELECT id,url,etag,modified,checked=0 FROM feeds")?;
        let jobs = q.query_map([], |r| {
            Ok(Job {
                id: r.get(0)?,
                sub: Subscription {
                    url: r.get(1)?,
                    ..Default::default()
                },
                etag: r.get(2)?,
                modified: r.get(3)?,
                first: r.get(4)?,
            })
        })?;
        jobs.collect::<rusqlite::Result<Vec<_>>>()?
    };
    if jobs.is_empty() {
        return Ok(0);
    }
    let _ = app.emit("refreshing", true);
    let outcomes = stream::iter(jobs)
        .map(|job| {
            let app = app.clone();
            async move {
                let id = job.id;
                if update(&app, job).await.is_err() {
                    if let Ok(c) = app.state::<App>().db() {
                        let _ = c.execute("UPDATE feeds SET failed=1 WHERE id=?", [id]);
                    }
                    1
                } else {
                    0
                }
            }
        })
        .buffer_unordered(3)
        .collect::<Vec<usize>>()
        .await;
    let _ = app.emit("refreshing", false);
    Ok(outcomes.iter().sum())
}
pub async fn schedule(app: AppHandle) {
    let state = app.state::<App>();
    let _ = sync(app.clone()).await;
    loop {
        let mins = state
            .db()
            .and_then(|c| Prefs::load(&c))
            .unwrap_or_default()
            .minutes;
        tokio::select! {
            _ = state.reset.notified() => continue,
            _ = tokio::time::sleep(Duration::from_secs(u64::from(mins)*60)) => {
                let _ = sync(app.clone()).await;
            }
        }
    }
}

#[test]
fn formats_and_duplicates() {
    let mut c = Connection::open_in_memory().unwrap();
    c.execute_batch(include_str!("schema.sql")).unwrap();
    c.execute_batch("PRAGMA foreign_keys=ON").unwrap();
    for (i,xml) in [
 r#"<rss version="2.0"><channel><title>RSS</title><item><title>Story</title><link>https://foo.org/post</link><guid>one</guid><description>Story text</description></item></channel></rss>"#,
 r#"<feed xmlns="http://www.w3.org/2005/Atom"><id>urn:1</id><title>Atom</title><entry><id>urn:x</id><title>Story</title></entry></feed>"#,
 r#"{"version":"https://jsonfeed.org/version/1.1","title":"JSON","items":[{"id":"a","title":"Story","content_text":"Story text"}]}"#
 ].iter().enumerate(){
 let base=format!("https://foo.org/{i}");
 for round in 0..2{
 let job=Job{id:if round==0{0}else{i as i64+1},sub:Subscription{url:base.clone(),..Default::default()},..Default::default()};
 let (_,items)=ingest(&mut c,job,&base,String::new(),String::new(),xml.as_bytes()).unwrap();assert_eq!(items.len(),1-round)
 }
 }
    c.execute("DELETE FROM feeds", []).unwrap();
    assert_eq!(
        c.query_row("SELECT count(*) FROM search", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
    );
}
