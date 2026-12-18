//! The pictures of characters, weapons and items.
//!
//! They are taken from the open collections of the game's icons (Enka.Network,
//! gi.yatta.moe, lunaris.moe) once each and kept on disk so they are not
//! downloaded again.

use std::path::PathBuf;

use anyhow::{Context as _, Result, anyhow};

use crate::APP_ID;

/// Where the pictures are kept. `IRMINSUL_ICONS_DIR` replaces it.
pub fn icons_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("IRMINSUL_ICONS_DIR") {
        return Some(dir.into());
    }
    let mut dir = crate::storage_dir(APP_ID)?;
    dir.push("icons");
    Some(dir)
}

/// Reads an icon from the disk cache, or downloads and caches it, returning the
/// raw bytes and MIME type for direct serving in the Tauri webview.
pub async fn load_raw_bytes(
    client: &reqwest::Client,
    name: &str,
) -> Result<(Vec<u8>, &'static str)> {
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(anyhow!("not a picture name"));
    }
    let dir = icons_dir();
    for (ext, mime) in [("png", "image/png"), ("webp", "image/webp")] {
        if let Some(dir) = &dir
            && let Ok(bytes) = tokio::fs::read(dir.join(format!("{name}.{ext}"))).await
        {
            return Ok((bytes, mime));
        }
    }
    let raw = download(client, name).await?;
    // Downscale oversized PNG icons to 128x128 WebP to save ~70% disk space.
    let (bytes, ext, mime) = if raw.starts_with(b"RIFF") {
        (raw, "webp", "image/webp")
    } else if let Some(webp) = compress_icon_to_webp(&raw) {
        (webp, "webp", "image/webp")
    } else {
        (raw, "png", "image/png")
    };
    if let Some(dir) = &dir {
        let path = dir.join(format!("{name}.{ext}"));
        let _ = tokio::fs::create_dir_all(dir).await;
        let temp = path.with_extension(format!("{ext}.tmp"));
        if tokio::fs::write(&temp, &bytes).await.is_ok() {
            let _ = tokio::fs::rename(&temp, path).await;
        }
    }
    Ok((bytes, mime))
}

fn compress_icon_to_webp(raw: &[u8]) -> Option<Vec<u8>> {
    let img = image::load_from_memory(raw).ok()?;
    let resized = if img.width() > 128 || img.height() > 128 {
        img.resize(128, 128, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let mut out = std::io::Cursor::new(Vec::new());
    resized.write_to(&mut out, image::ImageFormat::WebP).ok()?;
    let webp = out.into_inner();
    (webp.len() < raw.len()).then_some(webp)
}

async fn download(client: &reqwest::Client, name: &str) -> Result<Vec<u8>> {
    let from_yatta = if name.starts_with("UI_RelicIcon_") {
        format!("https://gi.yatta.moe/assets/UI/reliquary/{name}.png")
    } else {
        format!("https://gi.yatta.moe/assets/UI/{name}.png")
    };
    let folder = if name.starts_with("UI_AvatarIcon_Side_") {
        "avatarside"
    } else if name.starts_with("UI_AvatarIcon_") {
        "avataricon"
    } else if name.starts_with("UI_EquipIcon_") {
        "weaponicon"
    } else if name.starts_with("UI_RelicIcon_") {
        "artifacts"
    } else if name.starts_with("Skill_") || name.starts_with("UI_Talent_") {
        "skills"
    } else {
        "items"
    };
    let urls = [
        format!("https://enka.network/ui/{name}.png"),
        from_yatta,
        format!("https://api.lunaris.moe/data/assets/{folder}/{name}.webp"),
    ];

    let mut last_error = anyhow!("no source");
    for url in urls {
        let attempt = async {
            let response = client.get(&url).send().await?.error_for_status()?;
            anyhow::Ok(response.bytes().await?.to_vec())
        };
        match attempt.await.with_context(|| format!("{url} failed")) {
            Ok(bytes) => return Ok(bytes),
            Err(e) => last_error = e,
        }
    }
    Err(last_error)
}
