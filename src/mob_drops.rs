//! Auto-updating internal table of monster drops (Mora, EXP, and material IDs).
//!
//! Fetches monster families and their reward tables from `api.lunaris.moe` whenever
//! the game version changes, maps each family to its HoYoLAB interactive-map enemy
//! label (via `mob_watch::label_of` or localized name match against `markers::data()`),
//! and caches the compact gzipped table on disk so it works offline and automatically
//! picks up new enemies/materials in future Genshin Impact versions.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock, RwLock};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::APP_ID;

const API: &str = "https://api.lunaris.moe/data";
const CHECK_EVERY: Duration = Duration::from_secs(12 * 3600);
const ENEMIES_GROUP: u32 = 50;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct MobDrop {
    /// Monster family key (`monster_id / 100`).
    pub family: u32,
    /// Representative monster ID from Lunaris.
    pub sample_id: u32,
    /// Matched HoYoLAB map label ID (group 50 = Enemies), if present on the interactive map.
    pub label_id: Option<u32>,
    pub en: String,
    pub ru: String,
    pub icon: String,
    pub sub_type: String,
    /// Drops Mora (`202` or open-world combat enemy).
    pub drops_mora: bool,
    /// Drops Character/Adventure EXP (`102`/`105` or open-world combat enemy).
    pub drops_exp: bool,
    /// Material/item IDs dropped by this monster family (excluding 102/105/202).
    pub items: Vec<u32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct MobDropTable {
    pub version: String,
    pub updated_at: i64,
    pub mobs: Vec<MobDrop>,
    /// Reverse index: material `item_id` -> HoYoLAB enemy `label_id`s.
    #[serde(skip)]
    item_to_labels: HashMap<u32, Vec<u32>>,
}

impl MobDropTable {
    fn rebuild_index(&mut self) {
        let mut idx: HashMap<u32, Vec<u32>> = HashMap::new();
        for m in &self.mobs {
            let Some(lid) = m.label_id else { continue };
            for &item in &m.items {
                let entry = idx.entry(item).or_default();
                if !entry.contains(&lid) {
                    entry.push(lid);
                }
            }
        }
        self.item_to_labels = idx;
    }
}

fn cache_path() -> Option<PathBuf> {
    Some(crate::storage_dir(APP_ID)?.join("mob_drops.json.gz"))
}

fn load_disk() -> MobDropTable {
    let Some(path) = cache_path() else {
        return MobDropTable::default();
    };
    let Ok(bytes) = std::fs::read(&path) else {
        return MobDropTable::default();
    };
    let mut dec = flate2::read::GzDecoder::new(bytes.as_slice());
    let mut table: MobDropTable = serde_json::from_reader(&mut dec).unwrap_or_default();
    table.rebuild_index();
    table
}

fn save_disk(table: &MobDropTable) {
    let Some(path) = cache_path() else { return };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let temp = path.with_extension("gz.tmp");
    let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    if serde_json::to_writer(&mut enc, table).is_ok()
        && let Ok(gz) = enc.finish()
        && std::fs::write(&temp, gz).is_ok()
    {
        let _ = std::fs::rename(&temp, &path);
    }
}

fn store() -> &'static RwLock<Arc<MobDropTable>> {
    static STORE: OnceLock<RwLock<Arc<MobDropTable>>> = OnceLock::new();
    STORE.get_or_init(|| RwLock::new(Arc::new(load_disk())))
}

/// Current snapshot of the auto-updating mob drops table.
pub fn current() -> Arc<MobDropTable> {
    store().read().unwrap().clone()
}

/// Enemy map label IDs known (from the live mob drops table) to drop `item_id`.
pub fn labels_for_item(item_id: u32) -> Vec<u32> {
    store()
        .read()
        .ok()
        .and_then(|t| t.item_to_labels.get(&item_id).cloned())
        .unwrap_or_default()
}

fn normalize_name(s: &str) -> String {
    s.trim()
        .to_lowercase()
        .replace([':', '-', '—', '–', '«', '»', '"', '\''], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Spawns the background auto-updater for mob drops (runs once on startup, then every 12 hours).
pub fn start(rt: &tokio::runtime::Handle) {
    rt.spawn(async {
        // Brief startup delay so main UI & markers load first.
        tokio::time::sleep(Duration::from_secs(4)).await;
        loop {
            if let Err(e) = refresh_once().await {
                tracing::debug!("mob_drops refresh skipped: {e}");
            }
            tokio::time::sleep(CHECK_EVERY).await;
        }
    });
}

async fn refresh_once() -> anyhow::Result<()> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent("Aaru/0.6")
        .build()?;

    let ver_json: Value = client
        .get(format!("{API}/version.json"))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let version = ver_json
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_owned();
    if version.is_empty() {
        return Ok(());
    }

    {
        let cur = current();
        if cur.version == version && !cur.mobs.is_empty() {
            return Ok(());
        }
    }

    let list_json: Value = client
        .get(format!("{API}/{version}/monsterlist.json"))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let Some(obj) = list_json.as_object() else {
        return Ok(());
    };

    // Deduplicate monster variants by family (`id / 100`), skipping passive wildlife (`28xxxxxx`).
    let mut families: BTreeMap<u32, (u32, String, String, String, String)> = BTreeMap::new();
    for (k, v) in obj {
        let Ok(id) = k.parse::<u32>() else { continue };
        if id / 1_000_000 == 28 {
            continue;
        }
        let fam = id / 100;
        let en = v.get("enName").and_then(|x| x.as_str()).unwrap_or("").to_owned();
        let ru = v.get("ruName").and_then(|x| x.as_str()).unwrap_or("").to_owned();
        let icon = v.get("icon").and_then(|x| x.as_str()).unwrap_or("").to_owned();
        let sub_type = v.get("subType").and_then(|x| x.as_str()).unwrap_or("").to_owned();
        if en.is_empty() && ru.is_empty() {
            continue;
        }
        families.entry(fam).or_insert((id, en, ru, icon, sub_type));
    }

    // Build normalized name -> HoYoLAB enemy label lookup for matching brand-new enemies.
    let name_to_label: HashMap<String, u32> = {
        let mdata = crate::markers::data();
        let mut map = HashMap::new();
        for lbl in &mdata.labels {
            if lbl.parent != ENEMIES_GROUP {
                continue;
            }
            if !lbl.en.is_empty() {
                map.entry(normalize_name(&lbl.en)).or_insert(lbl.id);
            }
            if !lbl.ru.is_empty() {
                map.entry(normalize_name(&lbl.ru)).or_insert(lbl.id);
            }
        }
        map
    };

    let sem = Arc::new(tokio::sync::Semaphore::new(8));
    let mut handles = Vec::with_capacity(families.len());
    for (fam, (sample_id, en, ru, icon, sub_type)) in families {
        let client = client.clone();
        let version = version.clone();
        let sem = sem.clone();
        let label_id = crate::mob_watch::label_of(sample_id)
            .or_else(|| name_to_label.get(&normalize_name(&en)).copied())
            .or_else(|| name_to_label.get(&normalize_name(&ru)).copied());
        handles.push(tokio::spawn(async move {
            let _permit = sem.acquire().await.ok()?;
            let url = format!("{API}/{version}/en/monster/{sample_id}.json");
            let resp = client.get(&url).send().await.ok()?;
            if !resp.status().is_success() {
                return None;
            }
            let detail: Value = resp.json().await.ok()?;
            let rewards: Vec<u32> = detail
                .get("rewards")
                .and_then(|r| r.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_u64().map(|n| n as u32))
                        .collect()
                })
                .unwrap_or_default();
            let drops_mora = rewards.contains(&202) || !rewards.is_empty();
            let drops_exp = rewards.contains(&102) || rewards.contains(&105) || !rewards.is_empty();
            let items: Vec<u32> = rewards
                .into_iter()
                .filter(|&id| id != 102 && id != 105 && id != 202)
                .collect();
            Some(MobDrop {
                family: fam,
                sample_id,
                label_id,
                en,
                ru,
                icon,
                sub_type,
                drops_mora,
                drops_exp,
                items,
            })
        }));
    }

    let mut mobs = Vec::new();
    for h in handles {
        if let Ok(Some(entry)) = h.await {
            mobs.push(entry);
        }
    }
    if mobs.is_empty() {
        return Ok(());
    }

    let mut table = MobDropTable {
        version: version.clone(),
        updated_at: chrono::Utc::now().timestamp(),
        mobs,
        item_to_labels: HashMap::new(),
    };
    table.rebuild_index();
    save_disk(&table);
    tracing::info!(
        "mob_drops updated for version {version}: {} monster families",
        table.mobs.len()
    );
    *store().write().unwrap() = Arc::new(table);
    Ok(())
}
