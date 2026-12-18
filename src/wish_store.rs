//! Wish history storage (per-UID gzipped JSON), HoYoverse `getGachaLog` incremental fetcher,
//! UIGF v2/v3/v4 & Paimon.moe import/export, and 6-metric gacha analytics engine.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::APP_ID;

/// Standard 5★ characters on Character Event banners (used to compute 50/50 win/loss/guarantee).
const STANDARD_5STAR_IDS: [u32; 8] = [
    10000003, // Jean
    10000016, // Diluc
    10000035, // Qiqi
    10000041, // Mona
    10000042, // Keqing
    10000069, // Tighnari
    10000079, // Dehya
    10000109, // Yumemizuki Mizuki
];

const STANDARD_5STAR_NAMES: [&str; 16] = [
    "jean", "джинн",
    "diluc", "дилюк",
    "qiqi", "ци ци",
    "mona", "мона",
    "keqing", "кэ цин",
    "tighnari", "тигнари",
    "dehya", "дэхья",
    "yumemizuki mizuki", "юмэмидзуки мидзуки",
];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct WishRecord {
    pub id: String,
    pub gacha_type: String,
    #[serde(default)]
    pub uigf_gacha_type: String,
    #[serde(default)]
    pub item_id: u32,
    pub name: String,
    #[serde(default)]
    pub item_type: String,
    pub rank_type: u8,
    pub time: String,
}

impl WishRecord {
    pub fn bucket(&self) -> &'static str {
        let g = if !self.uigf_gacha_type.is_empty() {
            self.uigf_gacha_type.as_str()
        } else {
            self.gacha_type.as_str()
        };
        match g {
            "301" | "400" => "301",
            "302" => "302",
            "200" => "200",
            "500" => "500",
            "100" => "100",
            _ => "200",
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct WishArchive {
    pub uid: u32,
    pub updated_at: i64,
    pub list: Vec<WishRecord>,
}

fn archive_path(uid: u32) -> Option<PathBuf> {
    Some(crate::storage_dir(APP_ID)?.join("wishes").join(format!("{uid}.json.gz")))
}

pub fn load_archive(uid: u32) -> WishArchive {
    let Some(path) = archive_path(uid) else {
        return WishArchive { uid, ..Default::default() };
    };
    let Ok(bytes) = std::fs::read(&path) else {
        return WishArchive { uid, ..Default::default() };
    };
    let mut dec = flate2::read::GzDecoder::new(bytes.as_slice());
    let mut arch: WishArchive = serde_json::from_reader(&mut dec).unwrap_or_default();
    arch.uid = uid;
    arch
}

pub fn save_archive(arch: &WishArchive) -> Result<(), String> {
    let path = archive_path(arch.uid).ok_or_else(|| "Папка хранения недоступна".to_owned())?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let temp = path.with_extension("gz.tmp");
    let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    serde_json::to_writer(&mut enc, arch).map_err(|e| e.to_string())?;
    let gz = enc.finish().map_err(|e| e.to_string())?;
    std::fs::write(&temp, gz).map_err(|e| e.to_string())?;
    std::fs::rename(&temp, &path).map_err(|e| e.to_string())?;
    Ok(())
}

/// Normalizes an item name or Paimon.moe slug (`"raiden_shogun"`, `"Lion's Roar"`, `"lions_roar"`)
/// into a lowercase alphanumeric key for reliable cross-source matching.
pub fn normalize_item_key(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

fn is_real_hoyo_id(id: &str) -> bool {
    id.len() >= 15 && id.bytes().all(|b| b.is_ascii_digit())
}

fn normalize_record_id(r: &mut WishRecord, fallback_idx: usize) {
    let bk = r.bucket();
    if r.uigf_gacha_type.is_empty() {
        r.uigf_gacha_type = bk.to_owned();
    }
    if is_real_hoyo_id(&r.id) || r.id.starts_with("syn:") || r.id.starts_with("pm:") {
        return;
    }
    let num = r.id.parse::<u64>().unwrap_or(fallback_idx as u64);
    r.id = format!("syn:{bk}:{num:08}");
}

fn id_sort_tuple(id: &str) -> (u8, u128, &str) {
    if is_real_hoyo_id(id) {
        (1, id.parse::<u128>().unwrap_or(0), id)
    } else {
        let num = id
            .rsplit(':')
            .next()
            .and_then(|s| s.parse::<u128>().ok())
            .unwrap_or(0);
        (0, num, id)
    }
}

/// Merges `incoming` pulls into `arch`:
/// - Deduplicates real HoYoverse IDs per `(bucket, id)`.
/// - Deduplicates synthetic IDs (StarDB `0..N` or Paimon.moe pulls without ID) by multiset count
///   of `(bucket, time, normalized_item_key)` so combining StarDB + Paimon.moe never creates duplicates,
///   while preserving multiple identical drops in the same 10-pull second.
/// - Sorts chronologically by `(time, id_order)` (oldest first).
/// Returns the count of newly added pulls.
pub fn merge_records(arch: &mut WishArchive, incoming: Vec<WishRecord>) -> usize {
    let mut existing: Vec<WishRecord> = std::mem::take(&mut arch.list);
    for (idx, r) in existing.iter_mut().enumerate() {
        normalize_record_id(r, idx);
    }

    // Track real IDs and per-(bucket, time, item_key) counts of already stored pulls.
    let mut real_ids: HashSet<(String, String)> = HashSet::new();
    let mut sig_existing: HashMap<(String, String, String), usize> = HashMap::new();
    // Map synthetic indices by signature so a real HoYo ID can upgrade an older synthetic record.
    let mut syn_by_sig: HashMap<(String, String, String), Vec<usize>> = HashMap::new();

    for (i, r) in existing.iter().enumerate() {
        let bk = r.bucket().to_owned();
        let sig = (bk.clone(), r.time.clone(), normalize_item_key(&r.name));
        *sig_existing.entry(sig.clone()).or_insert(0) += 1;
        if is_real_hoyo_id(&r.id) {
            real_ids.insert((bk, r.id.clone()));
        } else {
            syn_by_sig.entry(sig).or_default().push(i);
        }
    }

    // Track how many times each signature has been seen in the *incoming* batch so a single
    // 10-pull containing 2x Slingshot in the same second is kept intact.
    let mut sig_incoming_seen: HashMap<(String, String, String), usize> = HashMap::new();
    let mut added = 0usize;

    for (idx, mut r) in incoming.into_iter().enumerate() {
        if r.time.is_empty() && r.name.is_empty() {
            continue;
        }
        normalize_record_id(&mut r, idx);
        let bk = r.bucket().to_owned();
        let sig = (bk.clone(), r.time.clone(), normalize_item_key(&r.name));
        let seen_now = {
            let e = sig_incoming_seen.entry(sig.clone()).or_insert(0);
            *e += 1;
            *e
        };

        if is_real_hoyo_id(&r.id) {
            if real_ids.contains(&(bk.clone(), r.id.clone())) {
                continue;
            }
            // If an identical synthetic pull already exists for this timestamp+item, upgrade it in place.
            if let Some(slots) = syn_by_sig.get_mut(&sig)
                && let Some(slot_idx) = slots.pop()
            {
                existing[slot_idx] = r.clone();
                real_ids.insert((bk, r.id));
                continue;
            }
            real_ids.insert((bk, r.id.clone()));
            *sig_existing.entry(sig).or_insert(0) += 1;
            existing.push(r);
            added += 1;
        } else {
            // Synthetic record: only add if incoming has more occurrences of this (bucket, time, item)
            // than what is already stored.
            let have = sig_existing.get(&sig).copied().unwrap_or(0);
            if seen_now <= have {
                continue;
            }
            *sig_existing.entry(sig).or_insert(0) += 1;
            existing.push(r);
            added += 1;
        }
    }

    existing.sort_by(|a, b| {
        a.time
            .cmp(&b.time)
            .then_with(|| a.bucket().cmp(b.bucket()))
            .then_with(|| id_sort_tuple(&a.id).cmp(&id_sort_tuple(&b.id)))
    });

    arch.list = existing;
    arch.updated_at = chrono::Utc::now().timestamp();
    added
}

// ---------------------------------------------------------------------------
// HoYoverse getGachaLog Incremental Fetcher

pub async fn fetch_from_url(
    wish_url: &str,
    existing_ids: &HashSet<String>,
    mut on_progress: impl FnMut(&str, usize),
) -> Result<(Option<u32>, Vec<WishRecord>), String> {
    let parsed = reqwest::Url::parse(wish_url).map_err(|e| format!("Некорректный URL молитв: {e}"))?;
    let mut base_params: Vec<(String, String)> = Vec::new();
    for (k, v) in parsed.query_pairs() {
        let ks = k.as_ref();
        if matches!(ks, "gacha_type" | "page" | "size" | "end_id" | "init_type") {
            continue;
        }
        base_params.push((ks.to_owned(), v.into_owned()));
    }
    let base_endpoint = format!(
        "{}://{}{}",
        parsed.scheme(),
        parsed.host_str().unwrap_or("public-operation-hk4e-sg.hoyoverse.com"),
        parsed.path()
    );

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
        .build()
        .map_err(|e| e.to_string())?;

    let banners = [
        ("301", "Ивентовый персонаж"),
        ("302", "Оружейный баннер"),
        ("200", "Стандартный баннер"),
        ("500", "Молитва хроник"),
    ];

    let mut all_fetched: Vec<WishRecord> = Vec::new();
    let mut detected_uid: Option<u32> = None;

    for (gacha_type, label) in banners {
        let mut end_id = "0".to_owned();
        let mut page = 1usize;
        loop {
            on_progress(label, all_fetched.len());
            let mut url = reqwest::Url::parse(&base_endpoint).map_err(|e| e.to_string())?;
            {
                let mut qp = url.query_pairs_mut();
                for (k, v) in &base_params {
                    qp.append_pair(k, v);
                }
                qp.append_pair("gacha_type", gacha_type);
                qp.append_pair("page", &page.to_string());
                qp.append_pair("size", "20");
                qp.append_pair("end_id", &end_id);
            }

            let resp = client
                .get(url)
                .send()
                .await
                .map_err(|e| format!("Ошибка сети: {e}"))?;
            let json: Value = resp.json().await.map_err(|e| format!("Ошибка JSON: {e}"))?;
            let rc = json.get("retcode").and_then(|v| v.as_i64()).unwrap_or(-1);
            if rc == -101 {
                return Err("Срок действия URL молитв истёк — откройте «Историю молитв» в игре заново".to_owned());
            }
            if rc == -110 {
                // Rate limit: back off briefly and retry the same page
                tokio::time::sleep(Duration::from_millis(1200)).await;
                continue;
            }
            if rc != 0 {
                let msg = json
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Ошибка API молитв");
                return Err(format!("Ошибка HoYoverse ({rc}): {msg}"));
            }

            let Some(list) = json.get("data").and_then(|d| d.get("list")).and_then(|l| l.as_array()) else {
                break;
            };
            if list.is_empty() {
                break;
            }

            let mut hit_existing = false;
            for item in list {
                let id = item.get("id").and_then(|v| v.as_str()).unwrap_or("").to_owned();
                if id.is_empty() {
                    continue;
                }
                if detected_uid.is_none()
                    && let Some(u) = item.get("uid").and_then(|v| v.as_str()).and_then(|s| s.parse::<u32>().ok())
                {
                    detected_uid = Some(u);
                }
                if existing_ids.contains(&id) {
                    hit_existing = true;
                    break;
                }
                let raw_gt = item
                    .get("gacha_type")
                    .and_then(|v| v.as_str())
                    .unwrap_or(gacha_type)
                    .to_owned();
                let uigf_gt = if raw_gt == "400" { "301".to_owned() } else { raw_gt.clone() };
                let rank = item
                    .get("rank_type")
                    .and_then(|v| v.as_str())
                    .and_then(|s| s.parse::<u8>().ok())
                    .or_else(|| item.get("rank_type").and_then(|v| v.as_u64()).map(|n| n as u8))
                    .unwrap_or(3);
                let item_id = item
                    .get("item_id")
                    .and_then(|v| v.as_str())
                    .and_then(|s| s.parse::<u32>().ok())
                    .or_else(|| item.get("item_id").and_then(|v| v.as_u64()).map(|n| n as u32))
                    .unwrap_or(0);
                all_fetched.push(WishRecord {
                    id: id.clone(),
                    gacha_type: raw_gt,
                    uigf_gacha_type: uigf_gt,
                    item_id,
                    name: item.get("name").and_then(|v| v.as_str()).unwrap_or("").to_owned(),
                    item_type: item.get("item_type").and_then(|v| v.as_str()).unwrap_or("").to_owned(),
                    rank_type: rank,
                    time: item.get("time").and_then(|v| v.as_str()).unwrap_or("").to_owned(),
                });
                end_id = id;
            }

            if hit_existing || list.len() < 20 {
                break;
            }
            page += 1;
            tokio::time::sleep(Duration::from_millis(360)).await;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }

    Ok((detected_uid, all_fetched))
}

// ---------------------------------------------------------------------------
// UIGF v2 / v3 / v4 & Paimon.moe Import / Export

fn parse_wish_value(v: &Value, default_gt: &str, idx: usize) -> Option<WishRecord> {
    let raw_id = v
        .get("id")
        .and_then(|x| x.as_str().map(str::to_owned).or_else(|| x.as_u64().map(|n| n.to_string())))
        .unwrap_or_default();
    let gacha_type = v
        .get("gacha_type")
        .and_then(|x| x.as_str().map(str::to_owned).or_else(|| x.as_u64().map(|n| n.to_string())))
        .unwrap_or_else(|| default_gt.to_owned());
    let uigf_gacha_type = v
        .get("uigf_gacha_type")
        .and_then(|x| x.as_str().map(str::to_owned))
        .unwrap_or_else(|| if gacha_type == "400" { "301".to_owned() } else { gacha_type.clone() });
    let item_id = v
        .get("item_id")
        .and_then(|x| x.as_str().and_then(|s| s.parse().ok()).or_else(|| x.as_u64().map(|n| n as u32)))
        .unwrap_or(0);
    let rank_type = v
        .get("rank_type")
        .and_then(|x| x.as_str().and_then(|s| s.parse().ok()).or_else(|| x.as_u64().map(|n| n as u8)))
        .unwrap_or(3);
    let name = v.get("name").and_then(|x| x.as_str()).unwrap_or("").to_owned();
    let item_type = v.get("item_type").and_then(|x| x.as_str()).unwrap_or("").to_owned();
    let time = v.get("time").and_then(|x| x.as_str()).unwrap_or("").to_owned();
    if raw_id.is_empty() && time.is_empty() && name.is_empty() {
        return None;
    }
    let mut rec = WishRecord {
        id: raw_id,
        gacha_type,
        uigf_gacha_type,
        item_id,
        name,
        item_type,
        rank_type,
        time,
    };
    normalize_record_id(&mut rec, idx);
    Some(rec)
}

fn prettify_paimon_slug(slug: &str) -> String {
    slug.split('_')
        .filter(|p| !p.is_empty())
        .map(|w| {
            let mut ch = w.chars();
            match ch.next() {
                Some(first) => first.to_uppercase().to_string() + ch.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Parses a Paimon.moe native backup JSON (`wish-counter-*` / `{prefix}-wish-counter-*`),
/// ignoring unrelated keys (`achievement`, `characters`, `weapons`, `todos`, etc.).
fn parse_paimon_backup(
    obj: &serde_json::Map<String, Value>,
    expected_uid: u32,
    lookup_item: &impl Fn(&str) -> Option<(u32, u8, String)>,
) -> Option<Vec<WishRecord>> {
    // Detect whether this JSON looks like a Paimon.moe backup.
    let has_paimon_keys = obj
        .keys()
        .any(|k| k.ends_with("wish-counter-character-event") || k.ends_with("wish-counter-standard"));
    if !has_paimon_keys {
        return None;
    }

    // Collect candidate account prefixes: "" (main) and any "{prefix}-" from "accounts" or "*-wish-uid".
    let mut prefixes: Vec<String> = vec![String::new()];
    if let Some(accs) = obj.get("accounts").and_then(|v| v.as_str()) {
        for p in accs.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let pref = format!("{p}-");
            if !prefixes.contains(&pref) {
                prefixes.push(pref);
            }
        }
    }
    for k in obj.keys() {
        if let Some(p) = k.strip_suffix("wish-uid")
            && !prefixes.iter().any(|x| x == p)
        {
            prefixes.push(p.to_owned());
        }
    }

    // Pick the prefix whose `{prefix}wish-uid` matches `expected_uid`, falling back to main ("").
    let chosen_prefix = prefixes
        .iter()
        .find(|pref| {
            let key = format!("{pref}wish-uid");
            obj.get(&key)
                .and_then(|v| v.as_u64().map(|n| n as u32).or_else(|| v.as_str().and_then(|s| s.parse().ok())))
                == Some(expected_uid)
        })
        .cloned()
        .unwrap_or_default();

    let counter_specs = [
        ("wish-counter-character-event", "301"),
        ("wish-counter-weapon-event", "302"),
        ("wish-counter-standard", "200"),
        ("wish-counter-chronicled", "500"),
        ("wish-counter-beginners", "100"),
    ];

    let mut out = Vec::new();
    for (suffix, default_bucket) in counter_specs {
        let key = format!("{chosen_prefix}{suffix}");
        let Some(pulls) = obj
            .get(&key)
            .and_then(|c| c.get("pulls"))
            .and_then(|p| p.as_array())
        else {
            continue;
        };
        for (idx, item) in pulls.iter().enumerate() {
            let slug = item.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let time = item.get("time").and_then(|v| v.as_str()).unwrap_or("").to_owned();
            if slug.is_empty() && time.is_empty() {
                continue;
            }
            let raw_code = item
                .get("code")
                .and_then(|v| v.as_str().map(str::to_owned).or_else(|| v.as_u64().map(|n| n.to_string())))
                .unwrap_or_else(|| default_bucket.to_owned());
            let uigf_gt = if raw_code == "400" { "301".to_owned() } else { default_bucket.to_owned() };
            let item_type = match item.get("type").and_then(|v| v.as_str()) {
                Some("character") => "Character".to_owned(),
                Some("weapon") => "Weapon".to_owned(),
                Some(other) => other.to_owned(),
                None => String::new(),
            };
            let pity = item.get("pity").and_then(|v| v.as_u64()).unwrap_or(1) as u32;
            let has_rate = item.get("rate").is_some();

            let (item_id, rank_type, name) = if let Some((id, rank, canonical)) = lookup_item(slug) {
                (id, rank, canonical)
            } else {
                // Fallback rarity inference if an unknown/future item isn't in local data yet.
                let inferred_rank = if pity > 10 {
                    5
                } else if has_rate || pity > 1 {
                    4
                } else {
                    3
                };
                (0, inferred_rank, prettify_paimon_slug(slug))
            };

            out.push(WishRecord {
                id: format!("pm:{default_bucket}:{idx:08}"),
                gacha_type: raw_code,
                uigf_gacha_type: uigf_gt,
                item_id,
                name,
                item_type,
                rank_type,
                time,
            });
        }
    }

    Some(out)
}

pub fn parse_import_json(
    raw: &str,
    expected_uid: u32,
    lookup_item: &impl Fn(&str) -> Option<(u32, u8, String)>,
) -> Result<Vec<WishRecord>, String> {
    let val: Value = serde_json::from_str(raw).map_err(|e| format!("Некорректный JSON: {e}"))?;
    let mut out = Vec::new();

    // 1. StarDB / UIGF v4.0+ (`hk4e: [{ uid, list: [...] }]`; ignores `hkrpg`, `nap`, etc.)
    if let Some(hk4e) = val.get("hk4e").and_then(|v| v.as_array()) {
        let picked = hk4e
            .iter()
            .find(|acc| {
                acc.get("uid")
                    .and_then(|u| u.as_str().and_then(|s| s.parse::<u32>().ok()).or_else(|| u.as_u64().map(|n| n as u32)))
                    == Some(expected_uid)
            })
            .or_else(|| hk4e.first());
        if let Some(acc) = picked
            && let Some(list) = acc.get("list").and_then(|l| l.as_array())
        {
            for (idx, item) in list.iter().enumerate() {
                if let Some(r) = parse_wish_value(item, "301", idx) {
                    out.push(r);
                }
            }
        }
        return Ok(out);
    }

    // 2. Paimon.moe native backup JSON (`wish-counter-*` / `{prefix}-wish-counter-*`)
    if let Some(obj) = val.as_object()
        && let Some(paimon_pulls) = parse_paimon_backup(obj, expected_uid, lookup_item)
    {
        return Ok(paimon_pulls);
    }

    // 3. UIGF v2 / v3 (`list: [...]`)
    if let Some(list) = val.get("list").and_then(|l| l.as_array()) {
        for (idx, item) in list.iter().enumerate() {
            if let Some(r) = parse_wish_value(item, "301", idx) {
                out.push(r);
            }
        }
        return Ok(out);
    }

    // 4. Raw array of wish objects
    if let Some(arr) = val.as_array() {
        for (idx, item) in arr.iter().enumerate() {
            if let Some(r) = parse_wish_value(item, "301", idx) {
                out.push(r);
            }
        }
        return Ok(out);
    }

    Err("Нераспознанный формат файла (поддерживается StarDB / UIGF v2–v4 и бэкап Paimon.moe JSON)".to_owned())
}

pub fn export_uigf_v4(arch: &WishArchive) -> Result<String, String> {
    let list: Vec<Value> = arch
        .list
        .iter()
        .map(|r| {
            serde_json::json!({
                "uigf_gacha_type": r.bucket(),
                "gacha_type": r.gacha_type,
                "item_id": if r.item_id > 0 { r.item_id.to_string() } else { String::new() },
                "count": "1",
                "time": r.time,
                "name": r.name,
                "item_type": r.item_type,
                "rank_type": r.rank_type.to_string(),
                "id": r.id,
            })
        })
        .collect();
    let doc = serde_json::json!({
        "info": {
            "export_timestamp": chrono::Utc::now().timestamp(),
            "export_app": "Aaru",
            "export_app_version": env!("CARGO_PKG_VERSION"),
            "version": "v4.0"
        },
        "hk4e": [
            {
                "uid": arch.uid.to_string(),
                "timezone": 8,
                "list": list
            }
        ]
    });
    serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// 6-Metric Analytics Engine

#[derive(Clone, Debug, Serialize)]
pub struct PityBucketDto {
    pub label: String,
    pub count: u32,
    pub tone: String, // "early" | "mid" | "soft"
}

#[derive(Clone, Debug, Serialize)]
pub struct AnnotatedWishDto {
    pub id: String,
    pub pull_num: u32,
    pub pity: u32,
    pub gacha_type: String,
    pub item_id: u32,
    pub name: String,
    pub icon: String,
    pub item_type: String,
    pub rank: u8,
    pub time: String,
    /// "win" | "loss" | "guaranteed" | "standard" | ""
    pub outcome: String,
    /// "early" | "mid" | "soft"
    pub pity_tone: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct BannerStatsDto {
    pub bucket: String,
    pub title: String,
    pub total_pulls: u32,
    pub current_pity_5: u32,
    pub current_pity_4: u32,
    pub hard_pity: u32,
    pub soft_pity: u32,
    pub guaranteed_next: bool,
    pub count_5: u32,
    pub count_4: u32,
    pub count_3: u32,
    // 6 core analytics metrics:
    /// 1. Median 5★ pity (robust typical pity) + arithmetic mean for reference
    pub median_pity: f32,
    pub mean_pity: f32,
    /// 2. Cost per Limited 5★ (total pulls / limited 5★ count, includes 50/50 losses)
    pub avg_limited_cost: f32,
    pub limited_count: u32,
    /// 3. 50/50 Win Rate (wins / (wins + losses), excluding guaranteed pulls) + current streak
    pub win_5050: u32,
    pub loss_5050: u32,
    pub win_rate_5050: Option<f32>,
    pub streak_5050: i32, // >0 win streak, <0 loss streak
    /// 4. Early 5★ Rate (pulls below soft pity: <74 char, <63 weapon)
    pub early_count: u32,
    pub early_rate: f32,
    /// 5. Luck Index / Percentile (Top X% luckier than other players)
    pub luck_pity_pct: Option<f32>,
    pub luck_5050_pct: Option<f32>,
    /// 6. Pity Distribution Histogram
    pub histogram: Vec<PityBucketDto>,
    /// All annotated pulls in chronological order (oldest first; frontend sorts newest/oldest)
    pub pulls: Vec<AnnotatedWishDto>,
}

fn is_standard_5star(item_id: u32, name: &str) -> bool {
    if STANDARD_5STAR_IDS.contains(&item_id) {
        return true;
    }
    let lower = name.trim().to_lowercase();
    STANDARD_5STAR_NAMES.contains(&lower.as_str())
}

/// Normal CDF approximation Φ(z) (Abramowitz & Stegun 7.1.26, error < 1.5e-7).
fn normal_cdf(z: f64) -> f64 {
    let x = z / std::f64::consts::SQRT_2;
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let ax = x.abs();
    let t = 1.0 / (1.0 + 0.3275911 * ax);
    let y = 1.0
        - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t
            + 0.254829592)
            * t
            * (-ax * ax).exp();
    0.5 * (1.0 + sign * y)
}

pub fn build_banner_stats(
    bucket: &str,
    title: &str,
    records: &[&WishRecord],
    resolve_item: &impl Fn(u32, &str) -> (u32, String, String),
) -> BannerStatsDto {
    let is_weapon = bucket == "302";
    let is_char_event = bucket == "301";
    let hard_pity: u32 = if is_weapon { 80 } else { 90 };
    let soft_pity: u32 = if is_weapon { 63 } else { 74 };
    let early_green: u32 = if is_weapon { 30 } else { 35 };

    let mut pity_5 = 0u32;
    let mut pity_4 = 0u32;
    let mut guaranteed = false;
    let mut pities_5: Vec<u32> = Vec::new();
    let mut count_5 = 0u32;
    let mut count_4 = 0u32;
    let mut count_3 = 0u32;
    let mut win_5050 = 0u32;
    let mut loss_5050 = 0u32;
    let mut streak_5050 = 0i32;
    let mut limited_count = 0u32;
    let mut early_count = 0u32;
    let mut pulls = Vec::with_capacity(records.len());

    for (idx, r) in records.iter().enumerate() {
        pity_5 += 1;
        pity_4 += 1;
        let (resolved_id, resolved_name, icon) = resolve_item(r.item_id, &r.name);
        let mut outcome = String::new();
        let this_pity;
        let mut pity_tone = "mid".to_owned();

        match r.rank_type {
            5 => {
                count_5 += 1;
                this_pity = pity_5;
                pities_5.push(pity_5);
                if pity_5 < soft_pity {
                    early_count += 1;
                }
                pity_tone = if pity_5 <= early_green {
                    "early".to_owned()
                } else if pity_5 < soft_pity {
                    "mid".to_owned()
                } else {
                    "soft".to_owned()
                };
                if is_char_event {
                    let is_std = is_standard_5star(resolved_id, &resolved_name);
                    if guaranteed {
                        outcome = "guaranteed".to_owned();
                        guaranteed = false;
                        limited_count += 1;
                    } else if is_std {
                        outcome = "loss".to_owned();
                        guaranteed = true;
                        loss_5050 += 1;
                        streak_5050 = if streak_5050 < 0 { streak_5050 - 1 } else { -1 };
                    } else {
                        outcome = "win".to_owned();
                        guaranteed = false;
                        win_5050 += 1;
                        limited_count += 1;
                        streak_5050 = if streak_5050 > 0 { streak_5050 + 1 } else { 1 };
                    }
                } else {
                    outcome = "standard".to_owned();
                }
                pity_5 = 0;
                pity_4 = 0;
            }
            4 => {
                count_4 += 1;
                this_pity = pity_4;
                pity_4 = 0;
            }
            _ => {
                count_3 += 1;
                this_pity = 1;
            }
        }

        pulls.push(AnnotatedWishDto {
            id: r.id.clone(),
            pull_num: (idx as u32) + 1,
            pity: this_pity,
            gacha_type: r.gacha_type.clone(),
            item_id: resolved_id,
            name: resolved_name,
            icon,
            item_type: r.item_type.clone(),
            rank: r.rank_type,
            time: r.time.clone(),
            outcome,
            pity_tone,
        });
    }

    // 1. Median & Mean 5★ pity
    let mut sorted_pities = pities_5.clone();
    sorted_pities.sort_unstable();
    let median_pity = if sorted_pities.is_empty() {
        0.0
    } else {
        let mid = sorted_pities.len() / 2;
        if sorted_pities.len() % 2 == 1 {
            sorted_pities[mid] as f32
        } else {
            (sorted_pities[mid - 1] + sorted_pities[mid]) as f32 / 2.0
        }
    };
    let sum_pities: u32 = pities_5.iter().sum();
    let mean_pity = if pities_5.is_empty() {
        0.0
    } else {
        sum_pities as f32 / pities_5.len() as f32
    };

    // 2. Average cost per Limited 5★
    let avg_limited_cost = if limited_count > 0 {
        sum_pities as f32 / limited_count as f32
    } else {
        0.0
    };

    // 3. 50/50 Win Rate
    let total_5050 = win_5050 + loss_5050;
    let win_rate_5050 = (total_5050 > 0).then(|| (win_5050 as f32 * 100.0) / total_5050 as f32);

    // 4. Early Rate
    let early_rate = if count_5 > 0 {
        (early_count as f32 * 100.0) / count_5 as f32
    } else {
        0.0
    };

    // 5. Luck Index / Percentile (higher % = luckier than X% of players)
    // Exact Genshin 5★ PMF parameters: Character (μ=62.30, σ=22.15), Weapon (μ=53.25, σ=18.95)
    let luck_pity_pct = if pities_5.len() >= 2 {
        let (mu, sigma) = if is_weapon { (53.25_f64, 18.95_f64) } else { (62.30_f64, 22.15_f64) };
        let se = sigma / (pities_5.len() as f64).sqrt();
        // Lower mean pity = luckier -> P(population_mean > user_mean) = 1 - Φ((user - mu)/se)
        let z = (mean_pity as f64 - mu) / se;
        Some(((1.0 - normal_cdf(z)) * 100.0).clamp(0.1, 99.9) as f32)
    } else {
        None
    };
    let luck_5050_pct = if total_5050 >= 2 {
        let n = total_5050 as f64;
        let mu = n * 0.5;
        let sigma = (n * 0.25).sqrt();
        let z = (win_5050 as f64 - mu) / sigma;
        Some((normal_cdf(z) * 100.0).clamp(0.1, 99.9) as f32)
    } else {
        None
    };

    // 6. Pity Distribution Histogram
    let ranges: &[(&str, u32, u32, &str)] = if is_weapon {
        &[
            ("1–15", 1, 15, "early"),
            ("16–30", 16, 30, "early"),
            ("31–45", 31, 45, "mid"),
            ("46–62", 46, 62, "mid"),
            ("63–70", 63, 70, "soft"),
            ("71–80", 71, 80, "soft"),
        ]
    } else {
        &[
            ("1–20", 1, 20, "early"),
            ("21–40", 21, 40, "early"),
            ("41–60", 41, 60, "mid"),
            ("61–73", 61, 73, "mid"),
            ("74–80", 74, 80, "soft"),
            ("81–90", 81, 90, "soft"),
        ]
    };
    let histogram: Vec<PityBucketDto> = ranges
        .iter()
        .map(|&(label, lo, hi, tone)| PityBucketDto {
            label: label.to_owned(),
            count: pities_5.iter().filter(|&&p| p >= lo && p <= hi).count() as u32,
            tone: tone.to_owned(),
        })
        .collect();

    BannerStatsDto {
        bucket: bucket.to_owned(),
        title: title.to_owned(),
        total_pulls: records.len() as u32,
        current_pity_5: pity_5,
        current_pity_4: pity_4,
        hard_pity,
        soft_pity,
        guaranteed_next: guaranteed,
        count_5,
        count_4,
        count_3,
        median_pity,
        mean_pity,
        avg_limited_cost,
        limited_count,
        win_5050,
        loss_5050,
        win_rate_5050,
        streak_5050,
        early_count,
        early_rate,
        luck_pity_pct,
        luck_5050_pct,
        histogram,
        pulls,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stardb_synthetic_ids_do_not_collide_across_buckets() {
        let stardb = r#"{
            "info": { "export_app": "stardb", "version": "v4.1" },
            "hkrpg": [{ "uid": "999", "list": [{ "gacha_type": "11", "item_id": "1", "time": "2025-01-01 00:00:00", "name": "HSR", "rank_type": "5", "id": "1735211400000102647" }] }],
            "nap": [{ "uid": "888", "list": [{ "gacha_type": "2", "item_id": "2", "time": "2025-01-01 00:00:00", "name": "ZZZ", "rank_type": "5", "id": "1721836800000738884" }] }],
            "hk4e": [{
                "uid": "700807762",
                "list": [
                    { "uigf_gacha_type": "301", "gacha_type": "301", "item_id": "15304", "time": "2020-11-13 13:24:15", "name": "Slingshot", "item_type": "Weapon", "rank_type": "3", "id": "0" },
                    { "uigf_gacha_type": "200", "gacha_type": "200", "item_id": "15304", "time": "2020-12-01 22:37:44", "name": "Slingshot", "item_type": "Weapon", "rank_type": "3", "id": "0" },
                    { "uigf_gacha_type": "302", "gacha_type": "302", "item_id": "12305", "time": "2020-12-14 17:00:20", "name": "Debate Club", "item_type": "Weapon", "rank_type": "3", "id": "0" }
                ]
            }]
        }"#;
        let parsed = parse_import_json(stardb, 700807762, &|_| None).unwrap();
        assert_eq!(parsed.len(), 3);
        let mut arch = WishArchive { uid: 700807762, ..Default::default() };
        let added = merge_records(&mut arch, parsed);
        assert_eq!(added, 3);
        assert_eq!(arch.list.len(), 3);
    }

    #[test]
    fn paimon_backup_imports_matching_uid_and_dedups_with_stardb() {
        let paimon = r#"{
            "achievement": { "0": { "80127": true } },
            "accounts": "account2",
            "account2-wish-uid": 701707607,
            "account2-wish-counter-character-event": {
                "pulls": [{ "type": "character", "code": "301", "id": "nahida", "time": "2022-11-02 06:55:34", "pity": 27, "rate": 1 }]
            },
            "wish-uid": 700807762,
            "wish-counter-character-event": {
                "pulls": [
                    { "type": "weapon", "id": "slingshot", "time": "2020-11-13 13:24:15", "pity": 1 },
                    { "type": "character", "id": "raiden_shogun", "time": "2021-09-02 08:57:39", "pity": 38, "rate": 2 }
                ]
            }
        }"#;
        let lookup = |slug: &str| match normalize_item_key(slug).as_str() {
            "raidenshogun" => Some((10000052, 5, "Raiden Shogun".to_owned())),
            "slingshot" => Some((15304, 3, "Slingshot".to_owned())),
            _ => None,
        };
        let pm_pulls = parse_import_json(paimon, 700807762, &lookup).unwrap();
        assert_eq!(pm_pulls.len(), 2);
        assert_eq!(pm_pulls[1].rank_type, 5);
        assert_eq!(pm_pulls[1].item_id, 10000052);

        // Merge with an overlapping StarDB synthetic record + a newer real HoYo ID record
        let mut arch = WishArchive { uid: 700807762, ..Default::default() };
        assert_eq!(merge_records(&mut arch, pm_pulls), 2);
        let stardb_overlap = vec![
            WishRecord {
                id: "0".to_owned(),
                gacha_type: "301".to_owned(),
                uigf_gacha_type: "301".to_owned(),
                item_id: 15304,
                name: "Slingshot".to_owned(),
                item_type: "Weapon".to_owned(),
                rank_type: 3,
                time: "2020-11-13 13:24:15".to_owned(),
            },
            WishRecord {
                id: "1797415560004858662".to_owned(),
                gacha_type: "301".to_owned(),
                uigf_gacha_type: "301".to_owned(),
                item_id: 10000131,
                name: "Anastasya".to_owned(),
                item_type: "Character".to_owned(),
                rank_type: 5,
                time: "2026-12-16 11:51:43".to_owned(),
            },
        ];
        assert_eq!(merge_records(&mut arch, stardb_overlap), 1);
        assert_eq!(arch.list.len(), 3);
    }
}
