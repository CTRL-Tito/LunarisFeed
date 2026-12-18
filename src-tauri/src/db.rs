use crate::{App, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::State;

pub fn initialize(c: &Connection) -> rusqlite::Result<()> {
    c.execute_batch(include_str!("schema.sql"))?;
    let tx = c.unchecked_transaction()?;
    if !tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('feeds') WHERE name='failure')",
        [],
        |r| r.get::<_, bool>(0),
    )? {
        tx.execute_batch("ALTER TABLE feeds ADD COLUMN failure TEXT NOT NULL DEFAULT ''")?;
    }
    if !tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('articles') WHERE name='audio')",
        [],
        |r| r.get::<_, bool>(0),
    )? {
        tx.execute_batch("ALTER TABLE articles ADD COLUMN audio TEXT NOT NULL DEFAULT '';
           UPDATE feeds SET etag='',modified='' WHERE id IN (SELECT feed FROM articles WHERE media!='')")?;
    }
    tx.commit()
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Prefs {
    pub minutes: u32,
    pub language: String,
    pub provider: String,
    pub close: String,
    pub dark: bool,
    pub notify: bool,
    #[serde(default = "enabled")]
    pub auto_updates: bool,
}
fn enabled() -> bool {
    true
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            minutes: 20,
            language: "pt".into(),
            provider: "google".into(),
            close: "ask".into(),
            dark: false,
            notify: false,
            auto_updates: true,
        }
    }
}
impl Prefs {
    pub fn save(&self, c: &Connection) -> Result<()> {
        if !(1..=10080).contains(&self.minutes)
            || !matches!(self.language.as_str(), "en" | "es" | "pt")
            || !matches!(self.close.as_str(), "ask" | "quit" | "hide")
            || !matches!(self.provider.as_str(), "google" | "deepl")
        {
            return Err("invalid".into());
        }
        c.execute(
            "REPLACE INTO config VALUES(1,?)",
            [serde_json::to_string(self)?],
        )?;
        Ok(())
    }
    pub fn load(c: &Connection) -> Result<Self> {
        let raw: Option<String> = c
            .query_row("SELECT prefs FROM config WHERE id=1", [], |r| r.get(0))
            .optional()?;
        Ok(raw
            .map(|s| serde_json::from_str(&s))
            .transpose()?
            .unwrap_or_default())
    }
}

#[tauri::command(async)]
pub fn overview(state: State<App>) -> Result<Value> {
    let c = state.db()?;
    let prefs = Prefs::load(&c)?;
    let mut cats = c.prepare("SELECT id,name,notify FROM categories ORDER BY position,id")?;
    let categories = cats
        .query_map([], |r| {
            Ok(json!({
                "id": r.get::<_,i64>(0)?,
                "name": r.get::<_,String>(1)?,
                "notify": r.get::<_,bool>(2)?
            }))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut stmt = c.prepare(
        "SELECT id,name,category,notify,favorite,checked,failed,
                (SELECT count(*) FROM articles WHERE feed=f.id AND seen=0),url,failure
         FROM feeds f ORDER BY name COLLATE NOCASE",
    )?;
    let feeds = stmt
        .query_map([], |r| {
            Ok(json!({
                "id": r.get::<_,i64>(0)?,
                "name": r.get::<_,String>(1)?,
                "category": r.get::<_,Option<i64>>(2)?,
                "notify": r.get::<_,bool>(3)?,
                "favorite": r.get::<_,bool>(4)?,
                "checked": r.get::<_,i64>(5)?,
                "failed": r.get::<_,i64>(6)? >= 2 || matches!(r.get::<_,String>(9)?.as_str(),"gone"|"notfound"),
                "failures": r.get::<_,i64>(6)?,
                "url":r.get::<_,String>(8)?,
                "failure":r.get::<_,String>(9)?,
                "unread": r.get::<_,i64>(7)?
            }))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let (today, sources): (i64, i64) = c.query_row(
        "SELECT count(*), count(distinct feed) FROM articles
         WHERE date>=unixepoch('now','localtime','start of day','utc')",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let saved: i64 = c.query_row("SELECT count(*) FROM articles WHERE saved=1", [], |r| {
        r.get(0)
    })?;
    Ok(
        json!({ "feeds":feeds,"categories":categories,"prefs":prefs,"today":today,"sources":sources,"saved":saved }),
    )
}
#[derive(Deserialize)]
pub struct Filter {
    view: String,
    id: i64,
    search: String,
    offset: u32,
}
#[derive(Serialize)]
pub struct Row {
    id: i64,
    title: String,
    source: String,
    date: i64,
    snippet: String,
    image: String,
    seen: bool,
    saved: bool,
    favorite: bool,
    link: String,
    author: String,
    media: String,
    audio: bool,
}

#[tauri::command(async)]
pub fn list(state: State<App>, filter: Filter) -> Result<Vec<Row>> {
    query(&state.db()?, filter)
}
fn query(c: &Connection, filter: Filter) -> Result<Vec<Row>> {
    let mut sql = String::from(
        "SELECT a.id,title,f.name,date,snippet,image,seen,saved,f.favorite,link,author,media,audio
         FROM articles a JOIN feeds f ON f.id=a.feed WHERE 1",
    );
    let mut values: Vec<rusqlite::types::Value> = vec![];
    if !filter.search.trim().is_empty() {
        let words = filter
            .search
            .split_whitespace()
            .take(12)
            .map(|s| format!("\"{}\"*", s.replace('"', "\"\"")))
            .collect::<Vec<_>>()
            .join(" ");
        sql.push_str(" AND (a.id IN (SELECT rowid FROM search WHERE search MATCH ?) OR instr(lower(f.name),lower(?))>0)");
        values.push(words.into());
        values.push(filter.search.trim().to_lowercase().into());
    } else {
        match filter.view.as_str() {
            "unread" => sql.push_str(" AND seen=0"),
            "saved" => sql.push_str(" AND saved=1"),
            "feed" | "category" => {
                sql.push_str(if filter.view == "feed" {
                    " AND feed=?"
                } else {
                    " AND category=?"
                });
                values.push(filter.id.into())
            }
            "interest" => sql.push_str(" AND favorite=1"),
            _ => (),
        }
    }
    sql.push_str(" ORDER BY date DESC,a.id DESC LIMIT 30 OFFSET ?");
    values.push((filter.offset as i64).into());
    let mut stmt = c.prepare(&sql)?;
    let rows = stmt.query_map(rusqlite::params_from_iter(values), |r| {
        let media: String = r.get(11)?;
        let audio = !r.get::<_, String>(12)?.is_empty() || crate::audio::mime(&media, "").is_some();
        Ok(Row {
            id: r.get(0)?,
            title: r.get(1)?,
            source: r.get(2)?,
            date: r.get(3)?,
            snippet: r.get(4)?,
            image: r.get(5)?,
            seen: r.get(6)?,
            saved: r.get(7)?,
            favorite: r.get(8)?,
            link: crate::net::article_link(&r.get::<_, String>(9)?),
            author: r.get(10)?,
            // Playback only needs the article ID. Keep signed audio URLs in Rust.
            media: if audio { String::new() } else { media },
            audio,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Change {
    Settings {
        prefs: Prefs,
    },
    Category {
        id: i64,
        name: String,
        notify: bool,
    },
    Move {
        id: i64,
        up: bool,
    },
    Reorder {
        id: i64,
        target: i64,
    },
    MoveFeed {
        id: i64,
        category: Option<i64>,
    },
    Feed {
        id: i64,
        name: String,
        category: Option<i64>,
        notify: bool,
        favorite: bool,
    },
    Delete {
        id: i64,
        feed: bool,
    },
    Mark {
        id: i64,
        scope: String,
        value: bool,
    },
}
pub fn name(s: &str) -> Result<&str> {
    let s = s.trim();
    if s.is_empty() || s.chars().count() > 150 {
        return Err("invalid".into());
    }
    Ok(s)
}
#[tauri::command(async)]
pub fn change(state: State<App>, action: Change) -> Result<()> {
    let mut conn = state.db()?;
    if apply_change(&mut conn, action)? {
        state.reset.notify_one();
    }
    Ok(())
}

// Return whether the refresh timer needs to restart.
fn apply_change(conn: &mut Connection, action: Change) -> Result<bool> {
    let c = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    match action {
        Change::Settings { prefs } => {
            let old = Prefs::load(&c)?;
            prefs.save(&c)?;
            c.commit()?;
            return Ok(old.minutes != prefs.minutes);
        }
        Change::Category {
            id,
            name: s,
            notify,
        } => {
            let n = name(&s)?;
            if id == 0 {
                c.execute("INSERT INTO categories(name,position,notify) VALUES (?,(SELECT coalesce(max(position),0)+1 FROM categories),?)",params![n,notify])?;
            } else {
                c.execute(
                    "UPDATE categories SET name=?,notify=? WHERE id=?",
                    params![n, notify, id],
                )?;
            }
        }
        Change::Move { id, up } => {
            let pos: i64 =
                c.query_row("SELECT position FROM categories WHERE id=?", [id], |r| {
                    r.get(0)
                })?;
            let other: Option<i64> = c.query_row(
                if up {
                    "SELECT max(position) FROM categories WHERE position<?"
                } else {
                    "SELECT min(position) FROM categories WHERE position>?"
                },
                [pos],
                |r| r.get(0),
            )?;
            if let Some(next) = other {
                c.execute("UPDATE categories SET position=CASE position WHEN ?1 THEN ?2 ELSE ?1 END WHERE position IN (?1,?2)",[pos,next])?;
            }
        }
        Change::Reorder { id, target } => {
            // Move to the target's slot, shifting only the intervening categories.
            let (from, to): (i64, i64) = c
                .query_row(
                    "SELECT a.position, b.position FROM categories a, categories b
                 WHERE a.id=? AND b.id=?",
                    [id, target],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?
                .ok_or("invalid")?;
            if from != to {
                let shift = if from < to { -1 } else { 1 };
                c.execute(
                    "UPDATE categories SET position=CASE WHEN id=? THEN ? ELSE position+? END
                     WHERE position BETWEEN ? AND ?",
                    params![id, to, shift, from.min(to), from.max(to)],
                )?;
            }
        }
        Change::MoveFeed { id, category } => {
            if c.execute(
                "UPDATE feeds SET category=?1 WHERE id=?2 AND
                 (?1 IS NULL OR EXISTS (SELECT 1 FROM categories WHERE id=?1))",
                params![category, id],
            )? == 0
            {
                return Err("invalid".into());
            }
        }
        Change::Feed {
            id,
            name: s,
            category,
            notify,
            favorite,
        } => {
            c.execute(
                "UPDATE feeds SET name=?,category=?,notify=?,favorite=? WHERE id=?",
                params![name(&s)?, category, notify, favorite, id],
            )?;
        }
        Change::Delete { id, feed } => {
            c.execute(
                if feed {
                    "DELETE FROM feeds WHERE id=?"
                } else {
                    "DELETE FROM categories WHERE id=?"
                },
                [id],
            )?;
        }
        Change::Mark { id, scope, value } => {
            let sql = match scope.as_str() {
                "saved" => "UPDATE articles SET saved=?1 WHERE id=?2",
                "item" => "UPDATE articles SET seen=?1 WHERE id=?2",
                "feed" => "UPDATE articles SET seen=?1 WHERE feed=?2",
                "category" => "UPDATE articles SET seen=?1 WHERE feed IN(SELECT id FROM feeds WHERE category=?2)",
                "all" => "UPDATE articles SET seen=?1 WHERE seen!=?1 AND ?2=0",
                _ => return Err("invalid".into()),
            };
            c.execute(sql, params![value, id])?;
        }
    }
    c.commit()?;
    Ok(false)
}

#[test]
fn settings_validate_and_only_reset_on_interval_change() {
    let mut c = Connection::open_in_memory().unwrap();
    c.execute_batch(include_str!("schema.sql")).unwrap();
    let mut prefs = Prefs {
        dark: true,
        ..Default::default()
    };
    assert!(!apply_change(
        &mut c,
        Change::Settings {
            prefs: prefs.clone()
        }
    )
    .unwrap());
    prefs.minutes = 35;
    assert!(apply_change(
        &mut c,
        Change::Settings {
            prefs: prefs.clone()
        }
    )
    .unwrap());
    prefs.minutes = 0;
    assert!(apply_change(&mut c, Change::Settings { prefs }).is_err());
    assert_eq!(Prefs::load(&c).unwrap().minutes, 35);
}

#[test]
fn moving_and_removing_categories_preserves_subscriptions() {
    let mut c = Connection::open_in_memory().unwrap();
    c.execute_batch(include_str!("schema.sql")).unwrap();
    c.execute_batch("PRAGMA foreign_keys=ON").unwrap();
    for name in ["News", "Art"] {
        apply_change(
            &mut c,
            Change::Category {
                id: 0,
                name: name.into(),
                notify: false,
            },
        )
        .unwrap();
    }
    c.execute(
        "INSERT INTO feeds(name,url,category) VALUES('A','url',2)",
        [],
    )
    .unwrap();
    apply_change(&mut c, Change::Move { id: 2, up: true }).unwrap();
    let first: String = c
        .query_row(
            "SELECT name FROM categories ORDER BY position LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(first, "Art");
    apply_change(&mut c, Change::Delete { id: 2, feed: false }).unwrap();
    let category: Option<i64> = c
        .query_row("SELECT category FROM feeds", [], |r| r.get(0))
        .unwrap();
    assert_eq!(category, None);
}
#[test]
fn drag_category_in_both_directions_across_gaps() {
    let mut c = Connection::open_in_memory().unwrap();
    initialize(&c).unwrap();
    c.execute_batch(
        "INSERT INTO categories(name,position) VALUES ('A',1),('B',3),('C',4),('D',8);
        INSERT INTO feeds(name,url,category) VALUES('feed','url',1)",
    )
    .unwrap();
    let order = |c: &Connection| {
        c.query_row(
            "SELECT group_concat(name,'') FROM (SELECT name FROM categories ORDER BY position)",
            [],
            |r| r.get::<_, String>(0),
        )
        .unwrap()
    };
    assert!(!apply_change(&mut c, Change::Reorder { id: 1, target: 4 }).unwrap());
    assert_eq!(order(&c), "BCDA");
    apply_change(&mut c, Change::Reorder { id: 4, target: 2 }).unwrap();
    assert_eq!(order(&c), "DBCA");
    assert!(apply_change(&mut c, Change::Reorder { id: 1, target: 0 }).is_err());
    assert_eq!(order(&c), "DBCA");
    assert_eq!(
        c.query_row("SELECT category FROM feeds", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
}

#[test]
fn drag_feed_in_between_and_out_of_categories() {
    let mut c = Connection::open_in_memory().unwrap();
    initialize(&c).unwrap();
    c.execute_batch(
        "PRAGMA foreign_keys=ON;
        INSERT INTO categories(name,position) VALUES ('A',1),('B',2);
        INSERT INTO feeds(name,url,notify,favorite,etag) VALUES('feed','url',1,1,'tag');
        INSERT INTO articles(feed,guid,title,link,date,author,image,media,snippet,blocks,seen,saved)
        VALUES(1,'item','Title','',0,'','','','','[]',1,1)",
    )
    .unwrap();
    for category in [Some(1), Some(2), None] {
        assert!(!apply_change(&mut c, Change::MoveFeed { id: 1, category }).unwrap());
        assert!(apply_change(
            &mut c,
            Change::MoveFeed {
                id: 1,
                category: Some(99)
            }
        )
        .is_err());
        let saved = c
            .query_row(
                "SELECT category FROM feeds JOIN articles ON feeds.id=articles.feed
            WHERE favorite AND notify AND etag='tag' AND seen AND saved",
                [],
                |r| r.get::<_, Option<i64>>(0),
            )
            .unwrap();
        assert_eq!(saved, category);
    }
}

#[test]
fn pagination_and_search() {
    let c = Connection::open_in_memory().unwrap();
    c.execute_batch(include_str!("schema.sql")).unwrap();
    c.execute("INSERT INTO feeds(name,url) VALUES('A','test')", [])
        .unwrap();
    for i in 1..=65 {
        c.execute(
            "INSERT INTO articles VALUES(?,1,?,'Ciência','','1','','','','','[]',0,0,0,'')",
            [i, i],
        )
        .unwrap();
        c.execute(
            "INSERT INTO search(rowid,title,body) VALUES(?,'Ciência','texto')",
            [i],
        )
        .unwrap();
    }
    let page = |offset, search: &str| {
        query(
            &c,
            Filter {
                view: "home".into(),
                id: 0,
                search: search.into(),
                offset,
            },
        )
        .unwrap()
    };
    assert_eq!(page(0, "ciencia").len(), 30);
    assert_eq!(page(30, "")[0].id, 35);
    assert_eq!(page(60, "texto").len(), 5);
    assert!(page(0, "zzz").is_empty());
}
