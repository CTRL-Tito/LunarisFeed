use crate::{db::Prefs, net, reader::Block, App, Result};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};
use tauri::State;
fn credential(provider: &str) -> Result<keyring::Entry> {
    if !matches!(provider, "deepl" | "google") {
        return Err("invalid".into());
    }
    Ok(keyring::Entry::new("app.lunarisfeed.desktop", provider).map_err(|_| "vault")?)
}
#[tauri::command(async)]
pub fn api_key(provider: String, key: Option<String>) -> Result<bool> {
    let entry = credential(&provider)?;
    if let Some(s) = key {
        if s.trim().is_empty() {
            return match entry.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => Ok(false),
                _ => Err("vault".into()),
            };
        }
        entry.set_password(s.trim()).map_err(|_| "vault")?;
        return Ok(true);
    }
    match entry.get_password() {
        Ok(_) => Ok(true),
        Err(keyring::Error::NoEntry) => Ok(false),
        _ => Err("vault".into()),
    }
}

async fn batch(
    client: &reqwest::Client,
    p: &Prefs,
    key: &str,
    text: &[String],
) -> Result<Vec<String>> {
    let deepl = p.provider == "deepl";
    let req = if deepl {
        let endpoint = if key.ends_with(":fx") {
            "https://api-free.deepl.com/v2/translate"
        } else {
            "https://api.deepl.com/v2/translate"
        };
        let lang = match p.language.as_str() {
            "pt" => "PT-BR",
            "es" => "ES",
            _ => "EN-US",
        };
        client
            .post(endpoint)
            .header("Authorization", format!("DeepL-Auth-Key {key}"))
            .json(&json!({"text":text,"target_lang":lang}))
    } else {
        client
            .post("https://translation.googleapis.com/language/translate/v2")
            .header("X-Goog-Api-Key", key)
            .json(&json!({"q":text,"target":p.language,"format":"text"}))
    };
    let res = req
        .timeout(std::time::Duration::from_secs(20))
        .send()
        .await
        .map_err(|_| "network")?;
    if !res.status().is_success() {
        return Err("translation".into());
    }
    let data: Value =
        serde_json::from_slice(&net::bytes(res, 1_000_000).await?).map_err(|_| "translation")?;
    let values = if deepl {
        &data["translations"]
    } else {
        &data["data"]["translations"]
    };
    let values = values
        .as_array()
        .filter(|v| v.len() == text.len())
        .ok_or("translation")?;
    values
        .iter()
        .map(|v| {
            v[if deepl { "text" } else { "translatedText" }]
                .as_str()
                .map(String::from)
                .ok_or("translation".into())
        })
        .collect()
}

#[tauri::command]
pub async fn translate(state: State<'_, App>, id: i64) -> Result<Vec<Block>> {
    let _lock = state.translator.lock().await;
    let p = Prefs::load(&state.db()?)?;
    let cache: Option<String> = state
        .db()?
        .query_row(
            "SELECT data FROM translations WHERE article=? AND language=? AND provider=?",
            params![id, p.language, p.provider],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(raw) = cache {
        return Ok(serde_json::from_str(&raw)?);
    }
    let provider = p.provider.clone();
    let key = tokio::task::spawn_blocking(move || {
        credential(&provider)?
            .get_password()
            .map_err(|_| crate::Error("missing"))
    })
    .await
    .map_err(|_| "vault")??;
    let (title, raw): (String, String) =
        state
            .db()?
            .query_row("SELECT title,blocks FROM articles WHERE id=?", [id], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })?;
    let mut data: Vec<Block> = serde_json::from_str(&raw)?;
    data.insert(
        0,
        Block {
            kind: "title".into(),
            value: title,
        },
    );
    let mut parts = vec![];
    for (i, b) in data.iter_mut().enumerate() {
        if b.kind == "img" {
            continue;
        }
        let mut s = b.value.as_str();
        while !s.is_empty() {
            let end = s.floor_char_boundary(s.len().min(4500));
            let split = if end == s.len() {
                end
            } else {
                s[..end].rfind(' ').filter(|n| *n > 100).unwrap_or(end)
            };
            parts.push((i, s[..split].to_owned()));
            s = s[split..].trim_start();
        }
        b.value.clear();
    }
    let mut offset = 0;
    while offset < parts.len() {
        let mut bytes = 0;
        let mut texts = vec![];
        for (_, v) in parts.iter().skip(offset).take(45) {
            if bytes + v.len() > 12000 {
                break;
            }
            bytes += v.len();
            texts.push(v.clone());
        }
        for text in batch(&state.client, &p, &key, &texts).await? {
            let dest = &mut data[parts[offset].0].value;
            if !dest.is_empty() {
                dest.push(' ')
            }
            dest.push_str(&text);
            offset += 1;
        }
    }
    state.db()?.execute(
        "REPLACE INTO translations VALUES(?,?,?,?)",
        params![id, p.language, p.provider, serde_json::to_string(&data)?],
    )?;
    Ok(data)
}
