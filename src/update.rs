use std::io::Write;
use std::path::Path;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow};
use futures_util::StreamExt;
use reqwest::header;
use serde::{Deserialize, Serialize};

const REPO_OWNER: &str = "Neiroromo";
const REPO_NAME: &str = "Aaru";
const PE_MAGIC: &[u8] = b"MZ";
const ELF_MAGIC: &[u8] = b"\x7fELF";
const MACHO_MAGIC: &[u8] = b"\xcf\xfa\xed\xfe";

#[derive(Clone, Debug, Serialize)]
pub struct UpdateSnapshot {
    pub current_version: String,
    /// One of: "idle", "checking", "up_to_date", "available", "downloading", "installing", "ready", "error"
    pub status: String,
    pub latest_version: Option<String>,
    pub release_name: Option<String>,
    pub release_notes: Option<String>,
    pub release_url: Option<String>,
    pub published_at: Option<String>,
    pub asset_name: Option<String>,
    pub asset_size: u64,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub last_checked_at: Option<i64>,
    pub error: Option<String>,
}

impl Default for UpdateSnapshot {
    fn default() -> Self {
        Self {
            current_version: env!("CARGO_PKG_VERSION").to_owned(),
            status: "idle".to_owned(),
            latest_version: None,
            release_name: None,
            release_notes: None,
            release_url: None,
            published_at: None,
            asset_name: None,
            asset_size: 0,
            downloaded_bytes: 0,
            total_bytes: 0,
            last_checked_at: None,
            error: None,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    html_url: Option<String>,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Clone, Debug, Deserialize)]
struct GhAsset {
    name: String,
    #[serde(default)]
    size: u64,
    browser_download_url: String,
}

#[derive(Clone, Debug)]
struct PendingInstall {
    version: String,
    asset_name: String,
    asset_size: u64,
    download_url: String,
}

pub struct UpdateManager {
    state: RwLock<UpdateSnapshot>,
    pending: RwLock<Option<PendingInstall>>,
    client: reqwest::Client,
}

impl UpdateManager {
    pub fn new() -> Arc<Self> {
        let client = reqwest::Client::builder()
            .gzip(true)
            .connect_timeout(Duration::from_secs(12))
            .timeout(Duration::from_secs(300))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Arc::new(Self {
            state: RwLock::new(UpdateSnapshot::default()),
            pending: RwLock::new(None),
            client,
        })
    }

    pub fn snapshot(&self) -> UpdateSnapshot {
        self.state.read().map(|s| s.clone()).unwrap_or_default()
    }

    fn set_state(&self, f: impl FnOnce(&mut UpdateSnapshot)) {
        if let Ok(mut s) = self.state.write() {
            f(&mut s);
        }
    }

    /// Check GitHub Releases for a newer version of Aaru.
    pub async fn check_now(&self, notify: &(dyn Fn() + Send + Sync)) -> UpdateSnapshot {
        // Don't interrupt an active download/install or overwrite ready-to-restart state.
        {
            let cur = self.snapshot();
            if matches!(
                cur.status.as_str(),
                "checking" | "downloading" | "installing" | "ready"
            ) {
                return cur;
            }
        }

        self.set_state(|s| {
            s.status = "checking".to_owned();
            s.error = None;
        });
        notify();

        let now_ts = chrono::Utc::now().timestamp();
        match self.fetch_latest_release().await {
            Ok(rel) => {
                let latest_ver = normalize_version(&rel.tag_name);
                let current_ver = env!("CARGO_PKG_VERSION");
                if is_newer_version(current_ver, &latest_ver) {
                    if let Some(asset) = pick_asset_for_platform(&rel.assets) {
                        if let Ok(mut p) = self.pending.write() {
                            *p = Some(PendingInstall {
                                version: latest_ver.clone(),
                                asset_name: asset.name.clone(),
                                asset_size: asset.size,
                                download_url: asset.browser_download_url.clone(),
                            });
                        }
                        self.set_state(|s| {
                            s.status = "available".to_owned();
                            s.latest_version = Some(latest_ver);
                            s.release_name = rel.name.filter(|n| !n.trim().is_empty());
                            s.release_notes = rel.body.filter(|b| !b.trim().is_empty());
                            s.release_url = rel.html_url;
                            s.published_at = rel.published_at;
                            s.asset_name = Some(asset.name.clone());
                            s.asset_size = asset.size;
                            s.downloaded_bytes = 0;
                            s.total_bytes = asset.size;
                            s.last_checked_at = Some(now_ts);
                            s.error = None;
                        });
                    } else {
                        self.set_state(|s| {
                            s.status = "error".to_owned();
                            s.latest_version = Some(latest_ver);
                            s.release_url = rel.html_url;
                            s.last_checked_at = Some(now_ts);
                            s.error = Some(
                                "В новом релизе не найден исполняемый файл для вашей платформы."
                                    .to_owned(),
                            );
                        });
                    }
                } else {
                    if let Ok(mut p) = self.pending.write() {
                        *p = None;
                    }
                    self.set_state(|s| {
                        s.status = "up_to_date".to_owned();
                        s.latest_version = Some(latest_ver);
                        s.release_name = rel.name.filter(|n| !n.trim().is_empty());
                        s.release_notes = rel.body.filter(|b| !b.trim().is_empty());
                        s.release_url = rel.html_url;
                        s.published_at = rel.published_at;
                        s.last_checked_at = Some(now_ts);
                        s.error = None;
                    });
                }
            }
            Err(e) => {
                tracing::warn!("update check failed: {e:#}");
                self.set_state(|s| {
                    s.status = "error".to_owned();
                    s.last_checked_at = Some(now_ts);
                    s.error = Some(format!("Не удалось проверить обновления: {e}"));
                });
            }
        }

        notify();
        self.snapshot()
    }

    /// Download the pending release asset and atomically replace the current executable.
    pub async fn download_and_install(&self, notify: &(dyn Fn() + Send + Sync)) -> UpdateSnapshot {
        {
            let cur = self.snapshot();
            if matches!(cur.status.as_str(), "downloading" | "installing" | "ready") {
                return cur;
            }
        }

        let pending = match self.pending.read().ok().and_then(|p| p.clone()) {
            Some(p) => p,
            None => {
                let checked = self.check_now(notify).await;
                if checked.status != "available" {
                    return checked;
                }
                match self.pending.read().ok().and_then(|p| p.clone()) {
                    Some(p) => p,
                    None => return checked,
                }
            }
        };

        self.set_state(|s| {
            s.status = "downloading".to_owned();
            s.downloaded_bytes = 0;
            s.total_bytes = pending.asset_size;
            s.error = None;
        });
        notify();

        match self.perform_download_and_replace(&pending, notify).await {
            Ok(()) => {
                tracing::info!("update {} installed, waiting for restart", pending.version);
                self.set_state(|s| {
                    s.status = "ready".to_owned();
                    if s.total_bytes > 0 {
                        s.downloaded_bytes = s.total_bytes;
                    }
                    s.error = None;
                });
            }
            Err(e) => {
                tracing::error!("update install failed: {e:#}");
                self.set_state(|s| {
                    s.status = "error".to_owned();
                    s.error = Some(format!("Ошибка установки обновления: {e}"));
                });
            }
        }

        notify();
        self.snapshot()
    }

    async fn fetch_latest_release(&self) -> Result<GhRelease> {
        let url = format!(
            "https://api.github.com/repos/{REPO_OWNER}/{REPO_NAME}/releases/latest"
        );
        let resp = self
            .client
            .get(&url)
            .header(
                header::USER_AGENT,
                format!("Aaru/{}", env!("CARGO_PKG_VERSION")),
            )
            .header(header::ACCEPT, "application/vnd.github+json")
            .send()
            .await
            .context("сеть недоступна")?;

        if !resp.status().is_success() {
            return Err(anyhow!("GitHub API вернул статус {}", resp.status()));
        }

        let rel: GhRelease = resp
            .json()
            .await
            .context("некорректный ответ GitHub API")?;
        if rel.draft || rel.prerelease {
            return Err(anyhow!("последний релиз является черновиком"));
        }
        Ok(rel)
    }

    async fn perform_download_and_replace(
        &self,
        pending: &PendingInstall,
        notify: &(dyn Fn() + Send + Sync),
    ) -> Result<()> {
        let current_exe =
            std::env::current_exe().context("не удалось определить путь к aaru.exe")?;
        let exe_dir = current_exe
            .parent()
            .context("не удалось определить папку приложения")?;

        let tmp_dir = tempfile::Builder::new()
            .prefix("aaru_update_")
            .tempdir_in(exe_dir)
            .context("нет прав на запись в папку с программой")?;
        let tmp_exe_path = tmp_dir.path().join(&pending.asset_name);
        let mut tmp_exe =
            std::fs::File::create(&tmp_exe_path).context("не удалось создать временный файл")?;

        let resp = self
            .client
            .get(&pending.download_url)
            .header(
                header::USER_AGENT,
                format!("Aaru/{}", env!("CARGO_PKG_VERSION")),
            )
            .send()
            .await
            .context("не удалось скачать файл обновления")?;

        if !resp.status().is_success() {
            return Err(anyhow!("сервер вернул статус {}", resp.status()));
        }

        let total = resp.content_length().unwrap_or(pending.asset_size);
        self.set_state(|s| {
            s.total_bytes = total;
            s.downloaded_bytes = 0;
        });
        notify();

        let mut downloaded: u64 = 0;
        let mut last_notify = Instant::now();
        let mut stream = resp.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.context("обрыв соединения при загрузке")?;
            tmp_exe
                .write_all(&chunk)
                .context("ошибка записи файла обновления")?;
            downloaded += chunk.len() as u64;
            if last_notify.elapsed() >= Duration::from_millis(120) {
                last_notify = Instant::now();
                self.set_state(|s| s.downloaded_bytes = downloaded);
                notify();
            }
        }
        tmp_exe.flush()?;
        drop(tmp_exe);

        if downloaded == 0 {
            return Err(anyhow!("скачан пустой файл обновления"));
        }
        if total > 0 && downloaded != total {
            return Err(anyhow!(
                "размер файла не совпадает ({downloaded} из {total} байт)"
            ));
        }

        self.set_state(|s| {
            s.downloaded_bytes = downloaded;
            s.status = "installing".to_owned();
        });
        notify();

        check_is_native_executable(&tmp_exe_path)?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&tmp_exe_path, std::fs::Permissions::from_mode(0o755))
                .context("не удалось выставить права на запуск")?;
        }

        self_update::self_replace::self_replace(&tmp_exe_path)
            .context("не удалось заменить исполняемый файл")?;

        Ok(())
    }
}

/// Start periodic background update checker (5s after launch, then every 4 hours).
pub fn start_background(
    rt: &tokio::runtime::Handle,
    mgr: Arc<UpdateManager>,
    get_flags: Arc<dyn Fn() -> (bool, bool) + Send + Sync>,
    notify: Arc<dyn Fn(Option<String>) + Send + Sync>,
) {
    rt.spawn(async move {
        tokio::time::sleep(Duration::from_secs(5)).await;
        let mut notified_version: Option<String> = None;

        loop {
            let (auto_check, auto_install) = get_flags();
            if auto_check {
                let snap = mgr.check_now(&|| notify(None)).await;
                if snap.status == "available" {
                    let ver = snap.latest_version.clone().unwrap_or_default();
                    if auto_install {
                        let done = mgr.download_and_install(&|| notify(None)).await;
                        if done.status == "ready" && notified_version.as_deref() != Some(&ver) {
                            notified_version = Some(ver.clone());
                            notify(Some(format!(
                                "Обновление Aaru v{ver} установлено — перезапустите приложение"
                            )));
                        }
                    } else if notified_version.as_deref() != Some(&ver) {
                        notified_version = Some(ver.clone());
                        notify(Some(format!("Доступна новая версия Aaru v{ver}")));
                    }
                }
            }
            tokio::time::sleep(Duration::from_secs(4 * 3600)).await;
        }
    });
}

/// Spawn the newly replaced executable so the current instance can exit cleanly.
pub fn spawn_restarted_exe() -> Result<()> {
    let exe = std::env::current_exe().context("не удалось определить путь к aaru.exe")?;
    std::process::Command::new(&exe)
        .spawn()
        .context("не удалось запустить обновлённую версию Aaru")?;
    Ok(())
}

pub fn normalize_version(raw: &str) -> String {
    raw.trim().trim_start_matches(['v', 'V']).to_owned()
}

fn parse_semver(v: &str) -> Option<(u64, u64, u64)> {
    let clean = normalize_version(v);
    let core = clean.split('-').next().unwrap_or(&clean);
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(c), Some(l)) => l > c,
        _ => normalize_version(latest) != normalize_version(current),
    }
}

fn pick_asset_for_platform(assets: &[GhAsset]) -> Option<&GhAsset> {
    if cfg!(windows) {
        assets
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case("aaru.exe"))
            .or_else(|| {
                assets.iter().find(|a| {
                    let lower = a.name.to_ascii_lowercase();
                    lower.contains("windows") && lower.ends_with(".exe")
                })
            })
            .or_else(|| {
                assets
                    .iter()
                    .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
            })
    } else if cfg!(target_os = "linux") {
        assets
            .iter()
            .find(|a| a.name.to_ascii_lowercase().contains("linux"))
    } else if cfg!(target_os = "macos") {
        assets
            .iter()
            .find(|a| a.name.to_ascii_lowercase().contains("macos"))
    } else {
        None
    }
}

fn check_is_native_executable(path: &Path) -> Result<()> {
    use std::io::Read;

    let magic = if cfg!(windows) {
        PE_MAGIC
    } else if cfg!(target_os = "linux") {
        ELF_MAGIC
    } else if cfg!(target_os = "macos") {
        MACHO_MAGIC
    } else {
        return Err(anyhow!("неподдерживаемая платформа"));
    };

    let mut header = [0u8; 4];
    let read = std::fs::File::open(path)?.read(&mut header)?;
    if !header[..read].starts_with(magic) {
        return Err(anyhow!(
            "скачанный файл не является исполняемым файлом для этой платформы"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(name: &str) -> GhAsset {
        GhAsset {
            name: name.to_owned(),
            size: 1024,
            browser_download_url: format!("https://example.invalid/{name}"),
        }
    }

    #[test]
    fn semver_comparison_handles_v_prefix_and_multidigit() {
        assert!(is_newer_version("0.8.0", "v0.8.1"));
        assert!(is_newer_version("0.8.0", "v0.10.0"));
        assert!(is_newer_version("0.8.0", "1.0.0"));
        assert!(!is_newer_version("0.8.0", "v0.8.0"));
        assert!(!is_newer_version("0.8.0", "0.7.9"));
    }

    #[test]
    fn picks_windows_aaru_exe_first() {
        let assets = vec![
            asset("aaru-linux-x64"),
            asset("aaru-windows-x64.exe"),
            asset("aaru.exe"),
        ];
        let picked = pick_asset_for_platform(&assets).expect("asset for platform");
        #[cfg(windows)]
        assert_eq!(picked.name, "aaru.exe");
        #[cfg(target_os = "linux")]
        assert_eq!(picked.name, "aaru-linux-x64");
    }

    #[test]
    fn rejects_wrong_platform_assets() {
        #[cfg(windows)]
        let assets = vec![asset("aaru-linux-x64"), asset("aaru-macos-arm64")];
        #[cfg(target_os = "linux")]
        let assets = vec![asset("aaru.exe")];
        #[cfg(target_os = "macos")]
        let assets = vec![asset("aaru.exe")];

        assert!(pick_asset_for_platform(&assets).is_none());
    }
}
