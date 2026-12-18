use crate::{net, App, Error, Result};
use semver::Version;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};
use tokio::sync::Mutex;

const REPO: &str = "CTRL-Tito/LunarisFeed";
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Debug, Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Edition {
    Portable,
    Installed,
    AppImage,
}

impl Edition {
    pub fn current() -> Self {
        if cfg!(target_os = "linux") {
            Self::AppImage
        } else if cfg!(feature = "portable") {
            Self::Portable
        } else {
            Self::Installed
        }
    }

    // Prefer the stable filenames emitted by desktop.yml. Also recognize
    // Tauri's x64 bundle names when uploaded directly to GitHub.
    fn packages(self, version: &Version, arch: &str) -> Vec<String> {
        if arch != "x86_64" {
            return vec![];
        }
        let mut names = vec![match self {
            Self::Portable => "LunarisFeed-portable.exe",
            Self::Installed => "LunarisFeed-setup.exe",
            Self::AppImage => "LunarisFeed.AppImage",
        }
        .to_string()];
        if self != Self::Portable {
            let suffix = if self == Self::Installed {
                "x64-setup.exe"
            } else {
                "amd64.AppImage"
            };
            for prefix in [
                "Lunaris.Feed",
                "Lunaris-Feed",
                "LunarisFeed",
                "lunaris-feed",
                "Lunaris_Feed",
            ] {
                names.push(format!("{prefix}_{version}_{suffix}"));
            }
        }
        names
    }
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    state: String,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Clone, Serialize, Debug)]
pub struct Offer {
    version: String,
    notes: String,
    download: Option<String>,
}

fn select(
    release: Release,
    current: &Version,
    edition: Edition,
    arch: &str,
) -> Result<Option<Offer>> {
    if release.draft || release.prerelease {
        return Ok(None);
    }
    let tag = release.tag_name;
    let version =
        Version::parse(tag.strip_prefix(['v', 'V']).unwrap_or(&tag)).map_err(|_| "badRelease")?;
    if !version.pre.is_empty() || !version.cmp_precedence(current).is_gt() {
        return Ok(None);
    }
    let package = edition
        .packages(&version, arch)
        .into_iter()
        .find_map(|name| {
            release
                .assets
                .iter()
                .find(|a| a.state == "uploaded" && a.size > 0 && a.name.eq_ignore_ascii_case(&name))
        });
    // Build links only from the fixed repository, validated SemVer tag and
    // exact allowlisted filename. Never follow a URL supplied in release notes.
    let base = format!("https://github.com/{REPO}/releases");
    Ok(Some(Offer {
        version: version.to_string(),
        notes: format!("{base}/tag/{tag}"),
        download: package.map(|a| format!("{base}/download/{tag}/{}", a.name)),
    }))
}

#[derive(Default)]
pub struct Checks(Mutex<Option<(Instant, Option<Offer>)>>);

#[tauri::command]
pub fn build_info(app: AppHandle) -> (String, Edition) {
    (app.package_info().version.to_string(), Edition::current())
}

#[tauri::command]
pub async fn check_update(app: AppHandle, manual: bool) -> Result<Option<Offer>> {
    let state = app.state::<App>();
    let mut cache = state.updates.0.lock().await;
    if !manual {
        if let Some((time, result)) = &*cache {
            if time.elapsed() < DAY {
                return Ok(result.clone());
            }
        }
    }
    let response = state
        .client
        .get(format!(
            "https://api.github.com/repos/{REPO}/releases/latest"
        ))
        .header("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(12))
        .send()
        .await
        .map_err(|_| "updateFailed")?;
    match response.status().as_u16() {
        200 => (),
        404 => return Err(Error("noRelease")),
        403 | 429 => return Err(Error("releaseLimit")),
        _ => return Err(Error("updateFailed")),
    }
    let body = net::bytes(response, 1_000_000)
        .await
        .map_err(|_| "updateFailed")?;
    let release = serde_json::from_slice(&body).map_err(|_| "badRelease")?;
    let result = select(
        release,
        &app.package_info().version,
        Edition::current(),
        std::env::consts::ARCH,
    )?;
    *cache = Some((Instant::now(), result.clone()));
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Edition::*;

    fn release(tag: &str, names: &[&str]) -> Release {
        Release {
            tag_name: tag.into(),
            draft: false,
            prerelease: false,
            assets: names
                .iter()
                .map(|name| Asset {
                    name: name.to_string(),
                    size: 123,
                    state: "uploaded".into(),
                })
                .collect(),
        }
    }
    fn check(r: Release, edition: Edition) -> Result<Option<Offer>> {
        select(r, &Version::new(0, 2, 0), edition, "x86_64")
    }
    #[test]
    fn selects_only_this_edition() {
        let files = [
            "LunarisFeed-setup.exe",
            "LunarisFeed-portable.exe",
            "LunarisFeed.AppImage",
        ];
        for (edition, file) in [Installed, Portable, AppImage].into_iter().zip(files) {
            let offer = check(release("v0.10.0", &files), edition).unwrap().unwrap();
            assert_eq!(
                offer.download.unwrap(),
                format!(
                    "https://github.com/CTRL-Tito/LunarisFeed/releases/download/v0.10.0/{file}"
                )
            );
        }
    }
    #[test]
    fn compares_versions_and_ignores_previews() {
        for tag in ["0.1.9", "v0.2.0", "0.2.0+build", "v0.3.0-rc.1"] {
            assert!(check(release(tag, &[]), Portable).unwrap().is_none())
        }
        let mut r = release("1.0.0", &[]);
        r.draft = true;
        assert!(check(r, Installed).unwrap().is_none());
        let mut r = release("1.0.0", &[]);
        r.prerelease = true;
        assert!(check(r, Installed).unwrap().is_none());
        assert!(check(release("v3.0.0/../bad", &[]), Installed).is_err());
    }
    #[test]
    fn no_fallback_to_another_edition_or_incomplete_asset() {
        let mut r = release(
            "1.0.0",
            &[
                "LunarisFeed-portable.exe",
                "LunarisFeed-setup.exe",
                "LunarisFeed-portable.exe.zip",
            ],
        );
        r.assets[0].state = "starter".into();
        assert!(check(r, Portable).unwrap().unwrap().download.is_none());
        let r = release("v1.0.0", &["LunarisFeed-portable.exe"]);
        assert!(check(r, Installed).unwrap().unwrap().download.is_none());
        let r = release("v1.0.0", &["Lunaris.Feed_1.0.0_x64-setup.exe"]);
        assert!(check(r, Installed).unwrap().unwrap().download.is_some());
    }
    #[test]
    fn existing_preferences_still_load() {
        let old = r#"{"minutes":30,"language":"es","provider":"google","close":"ask","dark":true,"notify":false}"#;
        let prefs: crate::db::Prefs = serde_json::from_str(old).unwrap();
        assert!(prefs.auto_updates && prefs.dark);
    }
}
