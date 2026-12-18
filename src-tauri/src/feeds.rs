use crate::{
    audio,
    db::Prefs,
    discovery::{self, Document},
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

#[derive(Deserialize, Default, Clone)]
pub struct Subscription {
    pub url: String,
    pub name: String,
    pub category: Option<i64>,
    pub notify: bool,
    pub favorite: bool,
}
#[derive(Default, Clone)]
struct Job {
    replace: Option<String>,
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
        let sub = &job.sub;
        let name = if sub.name.trim().is_empty() {
            feed.title
                .map(|t| t.content)
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| net::url(base).unwrap().host_str().unwrap().to_owned())
        } else {
            sub.name.clone()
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
    } else if let Some(old) = &job.replace {
        let sub = &job.sub;
        let name = crate::db::name(&sub.name)?;
        if tx.execute(
            "UPDATE feeds SET url=?,name=?,category=?,notify=?,favorite=? WHERE id=? AND url=?",
            params![
                sub.url,
                name,
                sub.category,
                sub.notify,
                sub.favorite,
                id,
                old
            ],
        )? == 0
        {
            return Err("invalid".into());
        }
    }
    if tx.execute(
        "UPDATE feeds SET etag=?,modified=?,checked=unixepoch(),failed=0,failure='' WHERE id=? AND url=?",
        params![etag, modified, id,job.sub.url],
    )? == 0
    {
        return Err("invalid".into());
    }
    let mut inserted = Vec::new();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let cover = feed
        .logo
        .or(feed.icon)
        .and_then(|image| absolute(base, &image.uri));
    for entry in feed.entries.into_iter().take(3000) {
        let (mut image, media, format) = attachments(&entry, base);
        if !format.is_empty() && image.is_none() {
            image = cover.clone()
        }
        if tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM articles WHERE feed=? AND guid=?)",
            params![id, entry.id],
            |r| r.get::<_, bool>(0),
        )? {
            if !format.is_empty() {
                tx.execute("UPDATE articles SET media=?1,audio=?2 WHERE feed=?3 AND guid=?4 AND (media<>?1 OR audio<>?2)",params![media,format,id,entry.id])?;
            }
            continue;
        }
        let link = entry
            .links
            .iter()
            .filter(|l| matches!(l.rel.as_deref(), None | Some("alternate")) && !attachment_link(l))
            .find_map(|l| absolute(base, &l.href))
            .or_else(|| net::url(&entry.id).ok().map(String::from))
            .filter(|link| link != &media)
            .map(|link| net::article_link(&link))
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
            "INSERT INTO articles(feed,guid,title,link,date,author,image,media,snippet,blocks,audio)
             VALUES(?,?,?,?,?,?,?,?,?,?,?)",
            params![
                id,
                entry.id,
                title,
                link,
                date,
                author,
                image,
                media,
                snippet,
                serde_json::to_string(&data)?,format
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
// feed-rs maps JSON Feed attachments to typed links without a relation.
fn attachment_link(link: &feed_rs::model::Link) -> bool {
    link.rel.as_deref() == Some("enclosure")
        || (link.rel.is_none()
            && link.media_type.as_deref().is_some_and(|t| {
                t.starts_with("image/")
                    || t.starts_with("video/")
                    || audio::mime(&link.href, t).is_some()
            }))
}

fn attachments(entry: &feed_rs::model::Entry, base: &str) -> (Option<String>, String, String) {
    let mut image = entry
        .media
        .iter()
        .flat_map(|m| &m.thumbnails)
        .find_map(|t| absolute(base, &t.image.uri));
    let mut media = String::new();
    let mut format = String::new();
    let mut add = |link: &str, kind: &str| {
        let Some(url) = absolute(base, link) else {
            return;
        };
        let kind = kind.to_ascii_lowercase();
        let path = url
            .split(['?', '#'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if let Some(mime) = audio::mime(&url, &kind) {
            if format.is_empty() {
                media = url;
                format = mime.into()
            }
        } else if kind.starts_with("image/")
            || [".jpg", ".jpeg", ".png", ".webp"]
                .iter()
                .any(|s| path.ends_with(s))
        {
            image = Some(url);
        } else if media.is_empty() {
            media = url
        }
    };
    for item in entry.media.iter().flat_map(|m| &m.content) {
        if let Some(url) = &item.url {
            add(
                url.as_str(),
                &item
                    .content_type
                    .as_ref()
                    .map(ToString::to_string)
                    .unwrap_or_default(),
            )
        }
    }
    for l in entry.links.iter().filter(|l| attachment_link(l)) {
        add(&l.href, l.media_type.as_deref().unwrap_or_default());
    }
    (image, media, format)
}

fn unchanged(c: &Connection, job: &Job, etag: &str, modified: &str) -> Result<()> {
    c.execute(
        "UPDATE feeds SET checked=unixepoch(),failed=0,failure='',
        etag=coalesce(nullif(?,''),etag),modified=coalesce(nullif(?,''),modified)
        WHERE id=? AND url=?",
        params![etag, modified, job.id, job.sub.url],
    )?;
    Ok(())
}

async fn update(app: &AppHandle, job: Job) -> Result<(i64, bool)> {
    let state = app.state::<App>();
    let _permit = state.feeds.acquire().await.unwrap();
    let response = net::get(&state.client, &job.sub.url, &job.etag, &job.modified).await?;
    if response.status().as_u16() == 304 {
        if job.id == 0 || job.replace.is_some() {
            return Err("parse".into());
        }
        unchanged(
            &state.db()?,
            &job,
            &net::header(&response, ETAG),
            &net::header(&response, LAST_MODIFIED),
        )?;
        return Ok((job.id, false));
    }
    let base = response.url().to_string();
    let etag = net::header(&response, ETAG);
    let modified = net::header(&response, LAST_MODIFIED);
    if job.id != 0 && job.replace.is_none() {
        let bytes = net::bytes(response, 8_000_000).await?;
        return store(app, job, base, etag, modified, bytes).await;
    }
    match discovery::read(response).await? {
        Document::Feed(bytes) => store(app, job, base, etag, modified, bytes).await,
        Document::Site(links) => {
            let mut error = crate::Error("discovery");
            for url in links {
                let mut attempt = job.clone();
                attempt.sub.url = url.clone();
                let result = async {
                    let response = net::get(&state.client, &url, "", "").await?;
                    let base = response.url().to_string();
                    let etag = net::header(&response, ETAG);
                    let modified = net::header(&response, LAST_MODIFIED);
                    let bytes = net::bytes(response, 8_000_000).await?;
                    store(app, attempt, base, etag, modified, bytes).await
                }
                .await;
                match result {
                    Err(crate::Error("duplicate")) => return result,
                    Ok(_) => return result,
                    Err(e) => error = e,
                }
            }
            Err(error)
        }
    }
}

async fn store(
    app: &AppHandle,
    job: Job,
    base: String,
    etag: String,
    modified: String,
    bytes: Vec<u8>,
) -> Result<(i64, bool)> {
    let state = app.state::<App>();
    let alert = job.id != 0 && !job.first && job.replace.is_none();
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
    Ok((id, !new.is_empty()))
}
#[tauri::command]
pub async fn subscribe(app: AppHandle, mut sub: Subscription, edit: Option<i64>) -> Result<i64> {
    sub.url = net::url(sub.url.trim())?.into();
    let replace = if let Some(id) = edit {
        Some(
            app.state::<App>()
                .db()?
                .query_row("SELECT url FROM feeds WHERE id=?", [id], |r| r.get(0))?,
        )
    } else {
        None
    };
    update(
        &app,
        Job {
            id: edit.unwrap_or(0),
            replace,
            sub,
            ..Default::default()
        },
    )
    .await
    .map(|(id, _)| id)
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
                replace: None,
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
                let url = job.sub.url.clone();
                match update(&app, job).await {
                    Ok((_, changed)) => (0, changed),
                    Err(e) => {
                        if let Ok(c) = app.state::<App>().db() {
                            let _ = c.execute(
                                "UPDATE feeds SET failed=failed+1,failure=? WHERE id=? AND url=?",
                                params![e.0, id, url],
                            );
                        }
                        (1, false)
                    }
                }
            }
        })
        .buffer_unordered(3)
        .collect::<Vec<(usize, bool)>>()
        .await;
    let _ = app.emit("refreshing", false);
    if outcomes.iter().any(|(_, new)| *new) {
        let _ = app.emit("articles-added", ());
    }
    Ok(outcomes.iter().map(|(n, _)| n).sum())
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
fn audio_attachments_keep_signed_urls() {
    let mut c = Connection::open_in_memory().unwrap();
    crate::db::initialize(&c).unwrap();
    for (i,xml) in [
        r#"<rss version="2.0"><channel><title>Cast</title><item><title>Talk</title><guid>x</guid><link>https://host.org/p?utm_source=rss&amp;a=1</link><enclosure type="audio/mpeg" length="490" url="https://cdn.org/file?utm_source=cast&amp;sig=42"/></item></channel></rss>"#,
        r#"<feed xmlns="http://www.w3.org/2005/Atom"><id>urn:a</id><title>Cast</title><entry><id>urn:b</id><title>Talk</title><link rel="alternate" href="https://host.org/p?fbclid=99&amp;a=1"/><link rel="enclosure" type="audio/mpeg" href="https://cdn.org/file?utm_source=cast&amp;sig=42"/></entry></feed>"#,
        r#"{"version":"https://jsonfeed.org/version/1.1","title":"Cast","items":[{"id":"x","url":"https://host.org/p?gclid=test&a=1","title":"Talk","content_text":"notes","attachments":[{"url":"https://cdn.org/file?utm_source=cast&sig=42","mime_type":"audio/mpeg"}]}]}"#
    ].iter().enumerate() {
        let base = format!("https://host.org/rss/{i}");
        let mut job = Job::default();
        job.sub.url = base.clone();
        let (id, _) = ingest(&mut c,job,&base,String::new(),String::new(),xml.as_bytes()).unwrap();
        let row:(String,String,String) = c.query_row("SELECT media,audio,link FROM articles WHERE feed=?", [id],|r| Ok((r.get(0)?,r.get(1)?,r.get(2)?))).unwrap();
        assert_eq!(row,("https://cdn.org/file?utm_source=cast&sig=42".into(),"audio/mpeg".into(),"https://host.org/p?a=1".into()),"case {i}");
    }
}

#[test]
fn migrate_revalidate_and_repair() {
    let mut c = Connection::open_in_memory().unwrap();
    let old = include_str!("schema.sql")
        .replace(", failure TEXT NOT NULL DEFAULT ''", "")
        .replace("audio TEXT NOT NULL DEFAULT '', ", "");
    c.execute_batch(&old).unwrap();
    c.execute_batch(
        "INSERT INTO feeds(name,url,etag) VALUES('test','https://host.org/old','old');
        INSERT INTO articles(feed,guid,title,link,date,author,image,media,snippet,blocks,saved)
        VALUES(1,'1','Test','',0,'','','https://host.org/audio.mp3','','[]',1)",
    )
    .unwrap();
    crate::db::initialize(&c).unwrap();
    assert_eq!(
        c.query_row("SELECT etag FROM feeds", [], |r| r.get::<_, String>(0))
            .unwrap(),
        ""
    );
    c.execute_batch("UPDATE feeds SET failed=3,failure='timeout',modified='yesterday',etag='tag'")
        .unwrap();
    crate::db::initialize(&c).unwrap();
    let mut job = Job {
        id: 1,
        ..Default::default()
    };
    job.sub.url = "https://host.org/old".into();
    unchanged(&c, &job, "", "").unwrap();
    unchanged(&c, &job, "new", "").unwrap();
    assert!(c.query_row("SELECT etag='new' AND modified='yesterday' AND failed=0 AND failure='' AND checked>0 FROM feeds",[],|r|r.get::<_,bool>(0)).unwrap());
    let base = "https://host.org/rss";
    job.replace = Some(job.sub.url);
    job.sub.url = base.into();
    job.sub.name = "fixed".into();
    assert!(ingest(
        &mut c,
        job.clone(),
        base,
        String::new(),
        String::new(),
        b"invalid"
    )
    .is_err());
    ingest(
        &mut c,
        job,
        base,
        String::new(),
        String::new(),
        br#"<rss version="2.0"><channel><title>Cast</title></channel></rss>"#,
    )
    .unwrap();
    assert!(c.query_row("SELECT saved AND url=? AND etag='' AND modified='' FROM articles JOIN feeds ON articles.feed=feeds.id",[base],|r|r.get::<_,bool>(0)).unwrap());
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
 let job=Job{id:if round==0{0}else{i as i64+1},sub:Subscription{url:net::url(&base).unwrap().to_string(),..Default::default()},..Default::default()};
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
