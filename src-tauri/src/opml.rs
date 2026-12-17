use crate::{net, App, Result};
use rusqlite::{params, Connection};
use std::{fmt::Write, fs};
use tauri::State;

fn import(c: &mut Connection, xml: &str) -> Result<usize> {
    let doc = roxmltree::Document::parse_with_options(
        xml,
        roxmltree::ParsingOptions {
            nodes_limit: 30000,
            ..Default::default()
        },
    )
    .map_err(|_| "parse")?;
    if doc.root_element().tag_name().name() != "opml" {
        return Err("parse".into());
    }
    let tx = c.transaction()?;
    let mut n = 0;
    for node in doc.descendants().filter(|n| n.has_tag_name("outline")) {
        let Some(url) = node
            .attribute("xmlUrl")
            .or_else(|| node.attribute("xmlurl"))
            .and_then(|s| net::url(s).ok())
        else {
            continue;
        };
        let title = node
            .attribute("title")
            .or_else(|| node.attribute("text"))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| url.host_str().unwrap());
        let cat = node
            .parent_element()
            .filter(|p| p.has_tag_name("outline"))
            .and_then(|p| p.attribute("text").or_else(|| p.attribute("title")))
            .filter(|s| !s.trim().is_empty());
        let mut id: Option<i64> = None;
        if let Some(s) = cat {
            let name = s.chars().take(150).collect::<String>();
            tx.execute("INSERT OR IGNORE INTO categories(name,position) VALUES(?,(SELECT coalesce(max(position),0)+1 FROM categories))",[&name])?;
            id = Some(
                tx.query_row("SELECT id FROM categories WHERE name=?", [name], |r| {
                    r.get(0)
                })?,
            );
        }
        n += tx.execute(
            "INSERT OR IGNORE INTO feeds(name,url,category) VALUES(?,?,?)",
            params![
                title.chars().take(150).collect::<String>(),
                url.as_str(),
                id
            ],
        )?;
    }
    tx.commit()?;
    Ok(n)
}
fn escape(s: String) -> String {
    s.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
fn export(c: &Connection) -> Result<String> {
    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="utf-8"?><opml version="2.0"><head><title>Lunaris Feed</title></head><body>"#,
    );
    let mut query=c.prepare("SELECT c.name,f.name,f.url FROM feeds f LEFT JOIN categories c ON f.category=c.id ORDER BY c.position,f.name")?;
    let mut rows = query.query([])?;
    let mut last: Option<String> = None;
    while let Some(row) = rows.next()? {
        let cat: Option<String> = row.get(0)?;
        if last != cat {
            if last.is_some() {
                xml.push_str("</outline>")
            }
            if let Some(name) = cat.clone() {
                write!(xml, r#"<outline text="{}">"#, escape(name)).unwrap()
            }
            last = cat;
        }
        write!(
            xml,
            r#"<outline type="rss" text="{}" xmlUrl="{}"/>"#,
            escape(row.get(1)?),
            escape(row.get(2)?)
        )
        .unwrap();
    }
    if last.is_some() {
        xml.push_str("</outline>")
    }
    xml.push_str("</body></opml>");
    Ok(xml)
}
#[tauri::command(async)]
pub fn opml(state: State<App>, load: bool) -> Result<Option<usize>> {
    let dialog = rfd::FileDialog::new().add_filter("OPML", &["opml", "xml"]);
    if load {
        if let Some(path) = dialog.pick_file() {
            if fs::metadata(&path)?.len() > 4_000_000 {
                return Err("large".into());
            }
            return Ok(Some(import(&mut state.db()?, &fs::read_to_string(path)?)?));
        }
    } else if let Some(path) = dialog.set_file_name("Lunaris.opml").save_file() {
        fs::write(path, export(&state.db()?)?)?;
        return Ok(Some(0));
    }
    Ok(None)
}
#[test]
fn roundtrip() {
    let mut c = Connection::open_in_memory().unwrap();
    c.execute_batch(include_str!("schema.sql")).unwrap();
    let xml = r#"<opml><body><outline text="A &amp; B"><outline text="&quot;News&quot;" xmlUrl="https://news.org/feed?a=2&amp;b=3"/></outline></body></opml>"#;
    assert_eq!(import(&mut c, xml).unwrap(), 1);
    let output = export(&c).unwrap();
    assert_eq!(import(&mut c, &output).unwrap(), 0);
    assert!(output.contains("A &amp; B"));
}
