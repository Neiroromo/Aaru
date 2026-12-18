//! HoYoLAB web API integration (Real-Time Notes, Spiral Abyss, Imaginarium Theater,
//! Stygian Onslaught, Daily Check-in) with per-UID cookie persistence.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::APP_ID;

const BBS_API: &str = "https://bbs-api-os.hoyoverse.com";
const ACCOUNT_API: &str = "https://api-account-os.hoyoverse.com";
const CHECKIN_API: &str = "https://sg-hk4e-api.hoyolab.com";
const CHECKIN_ACT_ID: &str = "e202102251931481";
const OS_SALT: &str = "6s25p5ox5y14umn1p61aqyyvbvvl3lrt";
const CACHE_TTL_SECS: i64 = 180; // 3 minutes between automatic background refreshes

/// Current UTC+8 calendar day index (HoYoLAB daily check-in resets at 00:00 UTC+8).
pub fn utc8_day() -> i64 {
    (now_secs() + 8 * 3600).div_euclid(86400)
}

/// Verifies that the logged-in HoYoLAB account owns `expected_uid` and matches `expected_nickname`.
pub async fn verify_binding(
    auth: &HoYoAuth,
    expected_uid: u32,
    expected_nickname: Option<&str>,
) -> Result<(u32, String), String> {
    let client = build_client();
    let url = format!("{ACCOUNT_API}/binding/api/getUserGameRolesByCookie?game_biz=hk4e_global");
    let resp = client
        .get(&url)
        .header("Cookie", auth.cookie_header())
        .header("Origin", "https://www.hoyolab.com")
        .header("Referer", "https://www.hoyolab.com/")
        .send()
        .await
        .map_err(|e| format!("Ошибка проверки аккаунта HoYoLAB: {e}"))?;
    let json: Value = resp
        .json()
        .await
        .map_err(|e| format!("Ошибка ответа HoYoLAB: {e}"))?;
    let rc = json.get("retcode").and_then(|v| v.as_i64()).unwrap_or(-1);
    if rc != 0 {
        return Err(json
            .get("message")
            .and_then(|v| v.as_str())
            .unwrap_or("Не удалось проверить аккаунт HoYoLAB")
            .to_owned());
    }
    let list = json
        .get("data")
        .and_then(|d| d.get("list"))
        .and_then(|v| v.as_array())
        .ok_or_else(|| "На этом аккаунте HoYoLAB не найдено персонажей Genshin Impact".to_owned())?;

    let mut found_uids = Vec::new();
    for role in list {
        let role_uid = role
            .get("game_uid")
            .and_then(|v| v.as_str())
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(0);
        let role_nick = role
            .get("nickname")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_owned();
        if role_uid > 0 {
            found_uids.push(format!("{role_nick} ({role_uid})"));
        }
        if role_uid == expected_uid {
            if let Some(exp_nick) = expected_nickname
                && !exp_nick.trim().is_empty()
                && !role_nick.is_empty()
                && exp_nick.trim().to_lowercase() != role_nick.to_lowercase()
            {
                return Err(format!(
                    "Несовпадение никнейма для UID {expected_uid}: в игре «{}», в HoYoLAB «{}».",
                    exp_nick.trim(),
                    role_nick
                ));
            }
            return Ok((role_uid, role_nick));
        }
    }

    let found_str = if found_uids.is_empty() {
        "нет профилей Genshin".to_owned()
    } else {
        found_uids.join(", ")
    };
    Err(format!(
        "Этот аккаунт HoYoLAB не привязан к игровому UID {expected_uid} (найдено: {found_str}). Войдите в нужный аккаунт HoYoLAB."
    ))
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct HoYoAuth {
    pub ltuid_v2: String,
    pub ltoken_v2: String,
    #[serde(default)]
    pub ltmid_v2: String,
    #[serde(default)]
    pub cookie_token_v2: String,
    #[serde(default)]
    pub raw_cookie: String,
}

impl HoYoAuth {
    pub fn is_valid(&self) -> bool {
        (!self.ltuid_v2.is_empty() && !self.ltoken_v2.is_empty()) || !self.raw_cookie.is_empty()
    }

    pub fn cookie_header(&self) -> String {
        if !self.raw_cookie.is_empty() {
            return self.raw_cookie.clone();
        }
        let mut parts = Vec::new();
        if !self.ltuid_v2.is_empty() {
            parts.push(format!("ltuid_v2={}", self.ltuid_v2));
            parts.push(format!("account_id_v2={}", self.ltuid_v2));
        }
        if !self.ltoken_v2.is_empty() {
            parts.push(format!("ltoken_v2={}", self.ltoken_v2));
        }
        if !self.ltmid_v2.is_empty() {
            parts.push(format!("ltmid_v2={}", self.ltmid_v2));
            parts.push(format!("account_mid_v2={}", self.ltmid_v2));
        }
        if !self.cookie_token_v2.is_empty() {
            parts.push(format!("cookie_token_v2={}", self.cookie_token_v2));
        }
        parts.join("; ")
    }

    pub fn from_raw_cookie(raw: &str) -> Self {
        let mut auth = HoYoAuth {
            raw_cookie: raw.trim().to_owned(),
            ..Default::default()
        };
        for part in raw.split(';') {
            let Some((k, v)) = part.trim().split_once('=') else {
                continue;
            };
            let k = k.trim();
            let v = v.trim();
            match k {
                "ltuid_v2" | "ltuid" | "account_id_v2" | "account_id" if auth.ltuid_v2.is_empty() => {
                    auth.ltuid_v2 = v.to_owned();
                }
                "ltoken_v2" | "ltoken" if auth.ltoken_v2.is_empty() => {
                    auth.ltoken_v2 = v.to_owned();
                }
                "ltmid_v2" | "account_mid_v2" if auth.ltmid_v2.is_empty() => {
                    auth.ltmid_v2 = v.to_owned();
                }
                "cookie_token_v2" | "cookie_token" if auth.cookie_token_v2.is_empty() => {
                    auth.cookie_token_v2 = v.to_owned();
                }
                _ => {}
            }
        }
        if !auth.ltuid_v2.is_empty() && !auth.ltoken_v2.is_empty() {
            auth.raw_cookie.clear();
        }
        auth
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct AuthStore {
    by_uid: HashMap<u32, HoYoAuth>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct ExpeditionDto {
    pub avatar_icon: String,
    pub status: String, // "Ongoing" | "Finished"
    pub remained_secs: i64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct DailyNoteDto {
    pub current_resin: u32,
    pub max_resin: u32,
    pub resin_recovery_secs: i64,
    pub finished_tasks: u32,
    pub total_tasks: u32,
    pub extra_task_claimed: bool,
    pub weekly_discount_left: u32,
    pub weekly_discount_max: u32,
    pub current_home_coin: u32,
    pub max_home_coin: u32,
    pub home_coin_recovery_secs: i64,
    pub transformer_obtained: bool,
    pub transformer_ready: bool,
    pub transformer_secs: i64,
    pub expeditions: Vec<ExpeditionDto>,
    pub max_expeditions: u32,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct AbyssDto {
    pub unlocked: bool,
    pub max_floor: String,
    pub total_star: u32,
    pub end_time: i64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct TheaterDto {
    pub has_data: bool,
    pub cleared: bool,
    pub max_act: u32,
    pub stars: u32,
    pub end_time: i64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct OnslaughtDto {
    pub active: bool,
    pub has_data: bool,
    pub cleared: bool,
    pub difficulty: u32,
    pub best_seconds: u32,
    pub start_time: i64,
    pub end_time: i64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct CheckInDayDto {
    pub day: u32,
    pub name: String,
    pub cnt: u32,
    pub icon: String,
    /// "claimed" | "missed" | "today_signed" | "today_unsigned" | "future"
    pub state: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct CheckInDto {
    pub is_signed: bool,
    pub total_days: u32,
    pub missed_days: u32,
    pub today_reward_name: String,
    pub today_reward_cnt: u32,
    pub today_reward_icon: String,
    pub strip: Vec<CheckInDayDto>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct HoYoSnapshot {
    /// "not_linked" | "active" | "notes_disabled" | "expired" | "error"
    pub status: String,
    pub error: String,
    pub fetched_at: i64,
    pub daily_note: Option<DailyNoteDto>,
    pub abyss: Option<AbyssDto>,
    pub theater: Option<TheaterDto>,
    pub onslaught: Option<OnslaughtDto>,
    pub checkin: Option<CheckInDto>,
}

fn auth_path() -> Option<PathBuf> {
    Some(crate::storage_dir(APP_ID)?.join("hoyolab_auth.json"))
}

fn auth_store() -> &'static RwLock<AuthStore> {
    static STORE: OnceLock<RwLock<AuthStore>> = OnceLock::new();
    STORE.get_or_init(|| {
        let loaded: AuthStore = auth_path()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        RwLock::new(loaded)
    })
}

fn save_auth_disk(store: &AuthStore) {
    if let Some(path) = auth_path() {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(bytes) = serde_json::to_vec_pretty(store) {
            let _ = std::fs::write(path, bytes);
        }
    }
}

fn cache_store() -> &'static RwLock<HashMap<u32, HoYoSnapshot>> {
    static CACHE: OnceLock<RwLock<HashMap<u32, HoYoSnapshot>>> = OnceLock::new();
    CACHE.get_or_init(|| RwLock::new(HashMap::new()))
}

pub fn has_auth(uid: u32) -> bool {
    auth_store()
        .read()
        .ok()
        .and_then(|s| s.by_uid.get(&uid).map(HoYoAuth::is_valid))
        .unwrap_or(false)
}

pub fn get_auth(uid: u32) -> Option<HoYoAuth> {
    auth_store()
        .read()
        .ok()
        .and_then(|s| s.by_uid.get(&uid).cloned())
        .filter(HoYoAuth::is_valid)
}

pub fn set_auth(uid: u32, auth: HoYoAuth) {
    if let Ok(mut s) = auth_store().write() {
        s.by_uid.insert(uid, auth);
        save_auth_disk(&s);
    }
}

pub fn remove_auth(uid: u32) {
    if let Ok(mut s) = auth_store().write() {
        s.by_uid.remove(&uid);
        save_auth_disk(&s);
    }
    if let Ok(mut c) = cache_store().write() {
        c.remove(&uid);
    }
}

pub fn cached_snapshot(uid: u32) -> HoYoSnapshot {
    if !has_auth(uid) {
        return HoYoSnapshot {
            status: "not_linked".to_owned(),
            ..Default::default()
        };
    }
    cache_store()
        .read()
        .ok()
        .and_then(|c| c.get(&uid).cloned())
        .unwrap_or_else(|| HoYoSnapshot {
            status: "active".to_owned(),
            ..Default::default()
        })
}

pub fn status_for_uid(uid: u32) -> String {
    if !has_auth(uid) {
        return "not_linked".to_owned();
    }
    cache_store()
        .read()
        .ok()
        .and_then(|c| c.get(&uid).map(|s| s.status.clone()))
        .unwrap_or_else(|| "linked".to_owned())
}

pub fn needs_refresh(uid: u32) -> bool {
    if !has_auth(uid) {
        return false;
    }
    let now = now_secs();
    cache_store()
        .read()
        .ok()
        .and_then(|c| c.get(&uid).map(|s| now - s.fetched_at >= CACHE_TTL_SECS))
        .unwrap_or(true)
}

pub fn server_for_uid(uid: u32) -> &'static str {
    let s = uid.to_string();
    if s.starts_with("18") || s.starts_with('8') {
        "os_asia"
    } else if s.starts_with('6') {
        "os_usa"
    } else if s.starts_with('7') {
        "os_euro"
    } else if s.starts_with('9') {
        "os_cht"
    } else {
        "os_euro"
    }
}

pub fn region_label_for_uid(uid: u32) -> &'static str {
    match server_for_uid(uid) {
        "os_euro" => "EU",
        "os_usa" => "NA",
        "os_asia" => "Asia",
        "os_cht" => "TW/HK/MO",
        _ => "EU",
    }
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

// ---------------------------------------------------------------------------
// Minimal RFC 1321 MD5 for HoYoLAB Dynamic Secret (DS) signing (zero deps)

fn md5_hex(input: &[u8]) -> String {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];
    let mut msg = input.to_vec();
    let bit_len = (msg.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());

    let (mut a0, mut b0, mut c0, mut d0) = (0x67452301u32, 0xefcdab89u32, 0x98badcfeu32, 0x10325476u32);
    for chunk in msg.chunks_exact(64) {
        let mut m = [0u32; 16];
        for (i, w) in m.iter_mut().enumerate() {
            *w = u32::from_le_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };
            let tmp = d;
            d = c;
            c = b;
            let x = a.wrapping_add(f).wrapping_add(K[i]).wrapping_add(m[g]);
            b = b.wrapping_add(x.rotate_left(S[i]));
            a = tmp;
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    let mut out = String::with_capacity(32);
    for word in [a0, b0, c0, d0] {
        for byte in word.to_le_bytes() {
            out.push_str(&format!("{byte:02x}"));
        }
    }
    out
}

fn make_ds() -> String {
    let t = now_secs();
    let mut seed = (t as u64).wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    const CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    let mut r = String::with_capacity(6);
    for _ in 0..6 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        let idx = ((seed >> 33) as usize) % CHARS.len();
        r.push(CHARS[idx] as char);
    }
    let h = md5_hex(format!("salt={OS_SALT}&t={t}&r={r}").as_bytes());
    format!("{t},{r},{h}")
}

fn build_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36")
        .build()
        .unwrap_or_default()
}

async fn bbs_get(client: &reqwest::Client, cookie: &str, url: &str, russian: bool) -> Result<Value, String> {
    let resp = client
        .get(url)
        .header("Cookie", cookie)
        .header("DS", make_ds())
        .header("x-rpc-app_version", "1.5.0")
        .header("x-rpc-client_type", "4")
        .header("x-rpc-language", if russian { "ru-ru" } else { "en-us" })
        .header("Origin", "https://act.hoyolab.com")
        .header("Referer", "https://act.hoyolab.com/")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    resp.json::<Value>().await.map_err(|e| e.to_string())
}

fn val_i64(v: &Value) -> i64 {
    v.as_i64()
        .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        .unwrap_or(0)
}

fn val_u32(v: &Value) -> u32 {
    val_i64(v).max(0) as u32
}

/// Fetches all HoYoLAB data for `uid` and updates the in-memory cache.
pub async fn refresh_uid(uid: u32, russian: bool) -> HoYoSnapshot {
    let Some(auth) = get_auth(uid) else {
        return HoYoSnapshot {
            status: "not_linked".to_owned(),
            ..Default::default()
        };
    };
    let cookie = auth.cookie_header();
    let server = server_for_uid(uid);
    let client = build_client();
    let lang = if russian { "ru-ru" } else { "en-us" };

    let note_url = format!("{BBS_API}/game_record/genshin/api/dailyNote?server={server}&role_id={uid}");
    let abyss_url = format!("{BBS_API}/game_record/genshin/api/spiralAbyss?server={server}&role_id={uid}&schedule_type=1");
    let theater_url = format!("{BBS_API}/game_record/app/genshin/api/role_combat?server={server}&role_id={uid}&need_detail=true");
    let onslaught_url = format!("{BBS_API}/game_record/app/genshin/api/hard_challenge?server={server}&role_id={uid}&need_detail=true");
    let ci_info_url = format!("{CHECKIN_API}/event/sol/info?lang={lang}&act_id={CHECKIN_ACT_ID}");
    let ci_home_url = format!("{CHECKIN_API}/event/sol/home?lang={lang}&act_id={CHECKIN_ACT_ID}");

    let (note_res, abyss_res, theater_res, onslaught_res, ci_info_res, ci_home_res) = tokio::join!(
        bbs_get(&client, &cookie, &note_url, russian),
        bbs_get(&client, &cookie, &abyss_url, russian),
        bbs_get(&client, &cookie, &theater_url, russian),
        bbs_get(&client, &cookie, &onslaught_url, russian),
        bbs_get(&client, &cookie, &ci_info_url, russian),
        bbs_get(&client, &cookie, &ci_home_url, russian),
    );

    let mut snap = HoYoSnapshot {
        status: "active".to_owned(),
        error: String::new(),
        fetched_at: now_secs(),
        ..Default::default()
    };

    // 1. Real-Time Notes
    match note_res {
        Ok(json) => {
            let rc = json.get("retcode").and_then(|v| v.as_i64()).unwrap_or(-1);
            if rc == 0
                && let Some(d) = json.get("data")
            {
                let expeditions = d
                    .get("expeditions")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .map(|e| ExpeditionDto {
                                avatar_icon: e
                                    .get("avatar_side_icon")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_owned(),
                                status: e
                                    .get("status")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("")
                                    .to_owned(),
                                remained_secs: val_i64(e.get("remained_time").unwrap_or(&Value::Null)),
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let tr = d.get("transformer");
                let tr_obtained = tr
                    .and_then(|t| t.get("obtained"))
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let tr_rec = tr.and_then(|t| t.get("recovery_time"));
                let tr_ready = tr_rec
                    .and_then(|r| r.get("reached"))
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let tr_secs = if tr_ready {
                    0
                } else {
                    let day = tr_rec.map_or(0, |r| val_i64(r.get("Day").unwrap_or(&Value::Null)));
                    let hour = tr_rec.map_or(0, |r| val_i64(r.get("Hour").unwrap_or(&Value::Null)));
                    let min = tr_rec.map_or(0, |r| val_i64(r.get("Minute").unwrap_or(&Value::Null)));
                    let sec = tr_rec.map_or(0, |r| val_i64(r.get("Second").unwrap_or(&Value::Null)));
                    day * 86400 + hour * 3600 + min * 60 + sec
                };
                snap.daily_note = Some(DailyNoteDto {
                    current_resin: val_u32(d.get("current_resin").unwrap_or(&Value::Null)),
                    max_resin: val_u32(d.get("max_resin").unwrap_or(&Value::Null)).max(200),
                    resin_recovery_secs: val_i64(d.get("resin_recovery_time").unwrap_or(&Value::Null)),
                    finished_tasks: val_u32(d.get("finished_task_num").unwrap_or(&Value::Null)),
                    total_tasks: val_u32(d.get("total_task_num").unwrap_or(&Value::Null)).max(4),
                    extra_task_claimed: d
                        .get("is_extra_task_reward_received")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false),
                    weekly_discount_left: val_u32(
                        d.get("remain_resin_discount_num").unwrap_or(&Value::Null),
                    ),
                    weekly_discount_max: val_u32(
                        d.get("resin_discount_num_limit").unwrap_or(&Value::Null),
                    )
                    .max(3),
                    current_home_coin: val_u32(d.get("current_home_coin").unwrap_or(&Value::Null)),
                    max_home_coin: val_u32(d.get("max_home_coin").unwrap_or(&Value::Null)).max(2400),
                    home_coin_recovery_secs: val_i64(
                        d.get("home_coin_recovery_time").unwrap_or(&Value::Null),
                    ),
                    transformer_obtained: tr_obtained,
                    transformer_ready: tr_ready,
                    transformer_secs: tr_secs,
                    expeditions,
                    max_expeditions: val_u32(d.get("max_expedition_num").unwrap_or(&Value::Null)).max(5),
                });
            } else if rc == 10102 {
                snap.status = "notes_disabled".to_owned();
                snap.error = "Включите «Заметки в реальном времени» в профиле HoYoLAB".to_owned();
            } else if rc == 10001 || rc == -100 {
                snap.status = "expired".to_owned();
                snap.error = "Сессия HoYoLAB истекла — выполните вход заново".to_owned();
            } else if rc != 0 {
                snap.status = "error".to_owned();
                snap.error = json
                    .get("message")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Ошибка HoYoLAB")
                    .to_owned();
            }
        }
        Err(e) => {
            snap.status = "error".to_owned();
            snap.error = e;
        }
    }

    // 2. Spiral Abyss
    if let Ok(json) = abyss_res
        && json.get("retcode").and_then(|v| v.as_i64()) == Some(0)
        && let Some(d) = json.get("data")
    {
        snap.abyss = Some(AbyssDto {
            unlocked: d.get("is_unlock").and_then(|v| v.as_bool()).unwrap_or(false),
            max_floor: d
                .get("max_floor")
                .and_then(|v| v.as_str())
                .unwrap_or("0-0")
                .to_owned(),
            total_star: val_u32(d.get("total_star").unwrap_or(&Value::Null)),
            end_time: val_i64(d.get("end_time").unwrap_or(&Value::Null)),
        });
    }

    // 3. Imaginarium Theater (role_combat)
    if let Ok(json) = theater_res
        && json.get("retcode").and_then(|v| v.as_i64()) == Some(0)
        && let Some(arr) = json.get("data").and_then(|d| d.get("data")).and_then(|v| v.as_array())
        && let Some(cur) = arr.first()
    {
        let has_data = cur.get("has_data").and_then(|v| v.as_bool()).unwrap_or(false);
        let stat = cur.get("stat");
        let max_act = stat.map_or(0, |s| val_u32(s.get("max_round_id").unwrap_or(&Value::Null)));
        let stars = stat
            .and_then(|s| s.get("get_medal_round_list"))
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter(|x| val_u32(x) > 0).count() as u32)
            .unwrap_or_else(|| stat.map_or(0, |s| val_u32(s.get("medal_num").unwrap_or(&Value::Null))));
        let end_time = cur
            .get("schedule")
            .map_or(0, |s| val_i64(s.get("end_time").unwrap_or(&Value::Null)));
        snap.theater = Some(TheaterDto {
            has_data,
            cleared: has_data && max_act > 0,
            max_act,
            stars,
            end_time,
        });
    }

    // 4. Stygian Onslaught (hard_challenge)
    if let Ok(json) = onslaught_res
        && json.get("retcode").and_then(|v| v.as_i64()) == Some(0)
        && let Some(arr) = json.get("data").and_then(|d| d.get("data")).and_then(|v| v.as_array())
        && let Some(cur) = arr.first()
    {
        let sched = cur.get("schedule");
        let start_time = sched.map_or(0, |s| val_i64(s.get("start_time").unwrap_or(&Value::Null)));
        let end_time = sched.map_or(0, |s| val_i64(s.get("end_time").unwrap_or(&Value::Null)));
        let now = now_secs();
        let active = start_time > 0 && end_time > 0 && now >= start_time && now < end_time;
        let single = cur.get("single");
        let has_data = single
            .and_then(|s| s.get("has_data"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let best = single.and_then(|s| s.get("best"));
        let difficulty = best.map_or(0, |b| val_u32(b.get("difficulty").unwrap_or(&Value::Null)));
        let best_seconds = best.map_or(0, |b| val_u32(b.get("second").unwrap_or(&Value::Null)));
        snap.onslaught = Some(OnslaughtDto {
            active,
            has_data,
            cleared: has_data && difficulty > 0,
            difficulty,
            best_seconds,
            start_time,
            end_time,
        });
    }

    // 5. Daily Check-in
    if let Ok(info_json) = ci_info_res {
        let rc = info_json.get("retcode").and_then(|v| v.as_i64()).unwrap_or(-1);
        if rc == 0
            && let Some(d) = info_json.get("data")
        {
            let is_signed = d.get("is_sign").and_then(|v| v.as_bool()).unwrap_or(false);
            let total_days = val_u32(d.get("total_sign_day").unwrap_or(&Value::Null));
            let missed_days = val_u32(d.get("sign_cnt_missed").unwrap_or(&Value::Null));
            let mut reward_name = String::new();
            let mut reward_cnt = 0u32;
            let mut reward_icon = String::new();
            let mut strip = Vec::new();
            if let Ok(home_json) = ci_home_res
                && let Some(awards) = home_json
                    .get("data")
                    .and_then(|hd| hd.get("awards"))
                    .and_then(|v| v.as_array())
                && !awards.is_empty()
            {
                let today_idx = if is_signed {
                    total_days.saturating_sub(1) as usize
                } else {
                    (total_days as usize).min(awards.len() - 1)
                };
                if let Some(aw) = awards.get(today_idx) {
                    reward_name = aw.get("name").and_then(|v| v.as_str()).unwrap_or("").to_owned();
                    reward_cnt = val_u32(aw.get("cnt").unwrap_or(&Value::Null));
                    reward_icon = aw.get("icon").and_then(|v| v.as_str()).unwrap_or("").to_owned();
                }
                for offset in -2i32..=2i32 {
                    let i = today_idx as i32 + offset;
                    if i < 0 || i >= awards.len() as i32 {
                        continue;
                    }
                    let aw = &awards[i as usize];
                    let state = if offset == 0 {
                        if is_signed { "today_signed" } else { "today_unsigned" }
                    } else if offset < 0 {
                        if (i as u32) < total_days { "claimed" } else { "missed" }
                    } else {
                        "future"
                    };
                    strip.push(CheckInDayDto {
                        day: (i as u32) + 1,
                        name: aw.get("name").and_then(|v| v.as_str()).unwrap_or("").to_owned(),
                        cnt: val_u32(aw.get("cnt").unwrap_or(&Value::Null)),
                        icon: aw.get("icon").and_then(|v| v.as_str()).unwrap_or("").to_owned(),
                        state: state.to_owned(),
                    });
                }
            }
            snap.checkin = Some(CheckInDto {
                is_signed,
                total_days,
                missed_days,
                today_reward_name: reward_name,
                today_reward_cnt: reward_cnt,
                today_reward_icon: reward_icon,
                strip,
            });
            // If dailyNote was disabled (10102) but check-in succeeded, token is valid!
            if snap.status == "error" && snap.daily_note.is_none() {
                snap.status = "active".to_owned();
                snap.error.clear();
            }
        } else if (rc == -100 || rc == 10001) && snap.status != "expired" {
            snap.status = "expired".to_owned();
            snap.error = "Сессия HoYoLAB истекла — выполните вход заново".to_owned();
        }
    }

    if let Ok(mut c) = cache_store().write() {
        c.insert(uid, snap.clone());
    }
    snap
}

/// Attempts to claim the daily check-in reward via API.
/// Returns `Ok("ok")`, `Ok("already")`, `Ok("captcha")`, or `Err(msg)`.
pub async fn perform_checkin(uid: u32, russian: bool) -> Result<String, String> {
    let auth = get_auth(uid).ok_or_else(|| "Вход в HoYoLAB не выполнен".to_owned())?;
    let client = build_client();
    let lang = if russian { "ru-ru" } else { "en-us" };
    let url = format!("{CHECKIN_API}/event/sol/sign?lang={lang}");
    let resp = client
        .post(&url)
        .header("Cookie", auth.cookie_header())
        .header("Origin", "https://act.hoyolab.com")
        .header("Referer", "https://act.hoyolab.com/")
        .json(&serde_json::json!({ "act_id": CHECKIN_ACT_ID }))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let json: Value = resp.json().await.map_err(|e| e.to_string())?;
    let rc = json.get("retcode").and_then(|v| v.as_i64()).unwrap_or(-1);
    if rc == -5003 {
        let _ = refresh_uid(uid, russian).await;
        return Ok("already".to_owned());
    }
    if rc == 0 {
        let is_risk = json
            .get("data")
            .and_then(|d| d.get("is_risk"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        if is_risk {
            return Ok("captcha".to_owned());
        }
        let _ = refresh_uid(uid, russian).await;
        return Ok("ok".to_owned());
    }
    if rc == -100 || rc == 10001 {
        return Err("Сессия HoYoLAB истекла — войдите заново".to_owned());
    }
    Err(json
        .get("message")
        .and_then(|v| v.as_str())
        .unwrap_or("Не удалось отметиться")
        .to_owned())
}

/// Periodic background refresher + automatic daily check-in (resets at 00:00 UTC+8).
pub fn start_background(
    rt: &tokio::runtime::Handle,
    get_ctx: Arc<dyn Fn() -> Option<(u32, bool, bool)> + Send + Sync>,
    on_update: Arc<dyn Fn(Option<String>) + Send + Sync>,
) {
    rt.spawn(async move {
        let mut last_auto_day: HashMap<u32, i64> = HashMap::new();
        let mut last_seen_day = utc8_day();
        tokio::time::sleep(Duration::from_secs(3)).await;
        loop {
            let today = utc8_day();
            let day_rolled = today != last_seen_day;
            if day_rolled {
                last_seen_day = today;
            }
            if let Some((uid, russian, auto_checkin)) = get_ctx()
                && has_auth(uid)
            {
                let mut refreshed = false;
                if day_rolled || needs_refresh(uid) {
                    let _ = refresh_uid(uid, russian).await;
                    refreshed = true;
                }
                if auto_checkin && last_auto_day.get(&uid).copied() != Some(today) {
                    let snap = cached_snapshot(uid);
                    if let Some(ci) = snap.checkin {
                        if ci.is_signed {
                            last_auto_day.insert(uid, today);
                        } else {
                            last_auto_day.insert(uid, today);
                            match perform_checkin(uid, russian).await {
                                Ok(res) if res == "ok" => {
                                    on_update(Some(
                                        if russian {
                                            "Ежедневная отметка HoYoLAB выполнена автоматически"
                                        } else {
                                            "HoYoLAB daily check-in completed automatically"
                                        }
                                        .to_owned(),
                                    ));
                                    refreshed = false;
                                }
                                Ok(_) | Err(_) => {
                                    // Already signed, captcha required, or transient error — do not spam.
                                }
                            }
                        }
                    }
                }
                if refreshed {
                    on_update(None);
                }
            }
            tokio::time::sleep(Duration::from_secs(30)).await;
        }
    });
}
