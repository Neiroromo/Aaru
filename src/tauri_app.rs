//! Tauri v2 desktop shell and IPC bridge for Aaru.
//!
//! Runs the same Rust packet-capture monitor, wish monitor, live_data fetcher,
//! and profile/planner/achievement/event/map stores as before, and exposes them
//! to the embedded Obsidian web UI via Tauri commands and events.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use anyhow::Result;
use chrono::Local;
use serde::{Deserialize, Serialize};
use tauri::{Emitter, Manager};
use tokio::sync::{mpsc, oneshot, watch};

use crate::achievement_data::{AchievementDb, Language};
use crate::monitor::Monitor;
use crate::planner_tab::{
    CHARACTER_BOOKS, Goal, Planner, WEAPON_ORES, character_needs, character_now, character_subject,
    families, weapon_needs, weapon_now, weapon_subject,
};
use crate::player_data::{AvatarInfo, ExportSettings, Item};
use crate::profiles::{self, ProfileSummary};
use crate::roster_tab::{
    add_step, ascension_of, depot_of, element, guessed_talent_ids, is_weapon, level_of, merge,
    talent_level, weapon_refinement, weapon_type_name, MORA,
};
use crate::upgrade_data::UpgradeData;
use crate::{
    APP_ID, AppState, Message, ReloadHandle, TracingLevel, autostart, backup, capture, events,
    game_launch, icons, live_data, markers, open_log_dir, probe, upgrade_store, wish,
};

const MAX_LEVELS: [u32; 7] = [20, 40, 50, 60, 70, 80, 90];

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct TauriSettings {
    pub language: Language,
    pub auto_start_capture: bool,
    pub close_to_tray: bool,
    pub minimize_on_launch: bool,
    pub hide_launcher: bool,
    pub show_capture_popup: bool,
    pub show_changes_popup: bool,
    pub show_nearby_tracker: bool,
    pub on_game_map: bool,
    pub show_range: bool,
    pub radar_metres: u32,
    pub nearby_metres: f32,
    pub auto_checkin: bool,
    pub auto_check_updates: bool,
    pub auto_install_updates: bool,
    pub notifications: crate::notifications::NotificationSettings,
    pub overlay_hotkey: String,
    pub hoyoplay_dir: String,
    pub tracing_level: TracingLevel,
    pub export_settings: ExportSettings,
    pub active_profile: Option<u32>,
    pub sidebar_collapsed: bool,
}

impl Default for TauriSettings {
    fn default() -> Self {
        Self {
            language: Language::Ru,
            auto_start_capture: true,
            close_to_tray: true,
            minimize_on_launch: false,
            hide_launcher: true,
            show_capture_popup: true,
            show_changes_popup: true,
            show_nearby_tracker: true,
            on_game_map: true,
            show_range: true,
            radar_metres: crate::chest_watch::NEAR_METRES as u32,
            nearby_metres: 80.0,
            auto_checkin: true,
            auto_check_updates: true,
            auto_install_updates: false,
            notifications: crate::notifications::NotificationSettings::default(),
            overlay_hotkey: "CapsLock".to_owned(),
            hoyoplay_dir: String::new(),
            tracing_level: TracingLevel::Default,
            export_settings: ExportSettings {
                include_characters: true,
                include_artifacts: true,
                include_weapons: true,
                include_materials: true,
                fake_initialize_4th_line: false,
                min_character_level: 1,
                min_character_ascension: 0,
                min_character_constellation: 0,
                min_artifact_level: 0,
                min_artifact_rarity: 5,
                min_weapon_level: 1,
                min_weapon_refinement: 0,
                min_weapon_ascension: 0,
                min_weapon_rarity: 3,
            },
            active_profile: None,
            sidebar_collapsed: false,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct SavedAchievements {
    by_profile: HashMap<u32, HashSet<u32>>,
}

struct Backend {
    ui_tx: mpsc::UnboundedSender<Message>,
    state_rx: watch::Receiver<AppState>,
    wish_rx: watch::Receiver<Option<String>>,
    log_packets_tx: watch::Sender<bool>,
    reload_handle: Mutex<ReloadHandle>,
    settings: Mutex<TauriSettings>,
    planner: Mutex<Planner>,
    achievements: Mutex<SavedAchievements>,
    /// Only the active language's achievement DB is kept in RAM (reloaded on language switch).
    ach_db: Mutex<(Language, Option<AchievementDb>)>,
    launch_status: game_launch::SharedStatus,
    icon_client: reqwest::Client,
    /// Lazily loaded from `weapon_passives.json.gz` on first weapon passive request.
    weapon_passives: Mutex<Option<HashMap<String, CachedWeaponPassive>>>,
    /// Per-account collected map markers store (`profiles/markers/<uid>.json`).
    marker_store: Mutex<markers::Store>,
    /// Background map tile pre-download state.
    tile_dl: Arc<TileDownloadState>,
    /// True only when user explicitly clicks "Закрыть Aaru" in tray.
    quitting: Arc<std::sync::atomic::AtomicBool>,
    /// Selected map labels mirrored to the in-game Nearby Tracker & Map Overlay.
    overlay_labels: Mutex<Vec<u32>>,
    overlay_show_teleports: Arc<std::sync::atomic::AtomicBool>,
    /// Active farming route mirrored to the in-game HUD & Map Overlay.
    active_route: Mutex<Option<ActiveRouteSyncDto>>,
    /// Tracks whether Genshin Impact's big map (M) is open and aligns markers onto it.
    game_map: Mutex<crate::game_map::GameMap>,
    /// Overlay visibility & Tap/Hold state (only shown over Genshin Impact).
    game_in_front: Arc<std::sync::atomic::AtomicBool>,
    map_overlay_enabled: Arc<std::sync::atomic::AtomicBool>,
    overlay_edit_mode: Arc<std::sync::atomic::AtomicBool>,
    hud_wants_visible: Arc<std::sync::atomic::AtomicBool>,
    wish_url_captured_at: Arc<std::sync::atomic::AtomicI64>,
    wish_key_seq: Arc<std::sync::atomic::AtomicU64>,
    updater: Arc<crate::update::UpdateManager>,
    rt: tokio::runtime::Handle,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct ActiveRouteSyncDto {
    map_id: u32,
    stage_idx: usize,
    total_stages: usize,
    label_name: String,
    stage: MapRouteStageDto,
    total_stops: usize,
    total_seconds: f32,
}

#[derive(Serialize)]
struct OverlaySnapshotDto {
    show_capture_popup: bool,
    show_changes_popup: bool,
    show_nearby_tracker: bool,
    show_range: bool,
    nearby_metres: f32,
    overlay_hotkey: String,
    capturing: bool,
    capture_error: Option<String>,
    capture_progress: CaptureProgressDto,
    uid: Option<u32>,
    wish_key_seq: u64,
    avatar_count: usize,
    item_count: usize,
    ach_done: usize,
    changes: Vec<OverlayChangeDto>,
    nearby: Vec<OverlayNearbyDto>,
    active_route: Option<ActiveRouteSyncDto>,
    player: Option<PlayerDto>,
    map_overlay_enabled: bool,
    overlay_labels: Vec<u32>,
    minimap_visible: bool,
    game_map_open: bool,
    game_map_marks: Vec<GameMapMarkDto>,
}

#[derive(Serialize)]
struct GameMapMarkDto {
    x: f32,
    y: f32,
    label: u32,
    collected: bool,
    /// 0 = unknown (dimmed), 1 = confirmed/crisp, 2 = collected (omitted).
    status: u8,
}

#[derive(Serialize)]
struct OverlayChangeDto {
    batch_id: u64,
    label: String,
    icon: String,
    is_avatar: bool,
    delta_text: String,
    tone: String,
}

#[derive(Serialize)]
struct OverlayNearbyDto {
    id: u32,
    label: u32,
    name: String,
    dist_m: f32,
    angle_deg: f32,
    elev: i8,
}

#[derive(Default)]
struct TileDownloadState {
    running: std::sync::atomic::AtomicBool,
    cancel: std::sync::atomic::AtomicBool,
    paused: std::sync::atomic::AtomicBool,
    during_game: std::sync::atomic::AtomicBool,
    total: std::sync::atomic::AtomicU32,
    done: std::sync::atomic::AtomicU32,
    had: std::sync::atomic::AtomicU32,
    failed: std::sync::atomic::AtomicU32,
    bytes: std::sync::atomic::AtomicU64,
    label: Mutex<String>,
}

#[derive(Clone, Serialize)]
struct TileDownloadProgressDto {
    running: bool,
    paused: bool,
    total: u32,
    done: u32,
    had: u32,
    failed: u32,
    bytes: u64,
    label: String,
}

#[derive(Serialize)]
struct MapRegionCacheDto {
    id: u32,
    name: String,
    tiles_std: u32,
    tiles_full: u32,
    cached_tiles: u32,
}

#[derive(Serialize)]
struct MapCacheInfoDto {
    regions: Vec<MapRegionCacheDto>,
    cache_bytes: u64,
    progress: TileDownloadProgressDto,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct CachedWeaponPassive {
    name: String,
    /// Descriptions for R1..R5 (index 0 = R1, ..., index 4 = R5).
    upgrades: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
struct WeaponPassiveDto {
    name: String,
    description: String,
    upgrades: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
struct WeaponStatsPreviewDto {
    attack: u32,
    sub_stat: Option<(String, String)>,
}

fn weapon_passives_path() -> Option<PathBuf> {
    Some(crate::storage_dir(APP_ID)?.join("weapon_passives.json.gz"))
}

fn load_weapon_passives_disk() -> HashMap<String, CachedWeaponPassive> {
    let Some(path) = weapon_passives_path() else {
        return HashMap::new();
    };
    let Ok(bytes) = std::fs::read(&path) else {
        return HashMap::new();
    };
    let mut dec = flate2::read::GzDecoder::new(bytes.as_slice());
    serde_json::from_reader(&mut dec).unwrap_or_default()
}

fn save_weapon_passives_disk(map: &HashMap<String, CachedWeaponPassive>) {
    let Some(path) = weapon_passives_path() else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let temp = path.with_extension("gz.tmp");
    let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    if serde_json::to_writer(&mut enc, map).is_ok()
        && let Ok(gz) = enc.finish()
        && std::fs::write(&temp, gz).is_ok()
    {
        let _ = std::fs::rename(&temp, &path);
    }
}

fn with_active_ach_db<R>(backend: &Backend, russian: bool, f: impl FnOnce(Option<&AchievementDb>) -> R) -> R {
    let want = if russian { Language::Ru } else { Language::En };
    let mut guard = backend.ach_db.lock().unwrap();
    if guard.0 != want || guard.1.is_none() {
        guard.0 = want;
        guard.1 = AchievementDb::load(want).ok();
    }
    f(guard.1.as_ref())
}

fn settings_path() -> Option<PathBuf> {
    Some(crate::storage_dir(APP_ID)?.join("tauri_settings.json"))
}

fn ach_path() -> Option<PathBuf> {
    Some(crate::storage_dir(APP_ID)?.join("achievements_progress.json"))
}

fn load_settings() -> TauriSettings {
    let mut s: TauriSettings = settings_path()
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    if s.active_profile.is_none() {
        s.active_profile = profiles::list().first().map(|p| p.uid);
    }
    s.radar_metres = s
        .radar_metres
        .clamp(crate::chest_watch::RADAR_LEAST, crate::chest_watch::RADAR_MOST);
    crate::chest_watch::set_radar(s.radar_metres);
    s
}

fn save_settings_disk(s: &TauriSettings) {
    if let Some(path) = settings_path() {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(bytes) = serde_json::to_vec_pretty(s) {
            let _ = std::fs::write(path, bytes);
        }
    }
}

fn load_achievements() -> SavedAchievements {
    ach_path()
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save_achievements_disk(a: &SavedAchievements) {
    if let Some(path) = ach_path() {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(bytes) = serde_json::to_vec(a) {
            let _ = std::fs::write(path, bytes);
        }
    }
}

// ---------------------------------------------------------------------------
// Serializable DTOs for the Obsidian frontend

#[derive(Serialize)]
struct HubSnapshot {
    app_version: String,
    live_version: String,
    beta_version: String,
    capturing: bool,
    capture_error: Option<String>,
    capture_progress: CaptureProgressDto,
    saved_key: bool,
    saved_key_uid: Option<u32>,
    active_profile: Option<ActiveProfileDto>,
    profiles: Vec<ProfileDto>,
    language: String,
    sidebar_collapsed: bool,
    character_count: usize,
    weapon_count: usize,
    item_count: usize,
    mora: u64,
    upcoming_count: usize,
    ach_done: usize,
    ach_total: usize,
    ach_primos_left: u32,
    wish_url_ready: bool,
    wish_url_fresh: bool,
    wish_url_age_secs: Option<u64>,
    can_export_good: bool,
    can_sync_ach: bool,
    planner_goal_count: usize,
    recent_changes: Vec<ChangeLineDto>,
    active_events: Vec<HubEventDto>,
    game_running: bool,
    launch_status: String,
    resin_condensed: u32,
    resin_fragile: u32,
    resin_transient: u32,
    hoyolab: crate::hoyolab::HoYoSnapshot,
    auto_checkin: bool,
    onslaught_next_start: Option<i64>,
    abyss_end_fallback: Option<i64>,
    theater_end_fallback: Option<i64>,
    update: crate::update::UpdateSnapshot,
}

#[derive(Serialize)]
struct CaptureProgressDto {
    session: u64,
    key_found: bool,
    items: bool,
    characters: bool,
    achievements: bool,
    failed: bool,
}

#[derive(Serialize)]
struct ActiveProfileDto {
    uid: u32,
    nickname: Option<String>,
    region: String,
}

#[derive(Serialize)]
struct ProfileDto {
    uid: u32,
    nickname: Option<String>,
    region: String,
    items: usize,
    characters: usize,
    achievements: usize,
    updated_at: Option<String>,
    hoyolab_linked: bool,
    hoyolab_status: String,
}

#[derive(Serialize)]
struct ChangeLineDto {
    label: String,
    delta: i64,
    kind: String,
}

#[derive(Serialize)]
struct HubEventDto {
    id: u64,
    title: String,
    kind: String,
    start: i64,
    end: i64,
    days_left: i64,
    banner: String,
    description: String,
}

#[derive(Serialize)]
struct CharactersPayload {
    owned: Vec<OwnedCharDto>,
    weapons: Vec<OwnedWeaponDto>,
    upcoming_characters: Vec<UpcomingCharDto>,
    upcoming_weapons: Vec<UpcomingWeaponDto>,
}

#[derive(Serialize)]
struct OwnedCharDto {
    guid: String,
    id: u32,
    name: String,
    name_en: String,
    icon: String,
    rarity: u32,
    element: String,
    element_key: String,
    weapon_type: String,
    level: u32,
    max_level: u32,
    ascension: u32,
    max_ascension: u32,
    constellation: usize,
    friendship: u32,
    stats: Vec<(String, String)>,
    talents: Vec<TalentLevelDto>,
    weapon: Option<EquippedWeaponDto>,
    artifacts: Vec<ArtifactSlotDto>,
    materials: Vec<MatNeedDto>,
}

#[derive(Serialize)]
struct TalentLevelDto {
    kind: String,
    level: u32,
    extra: u32,
}

#[derive(Serialize)]
struct EquippedWeaponDto {
    id: u32,
    name: String,
    icon: String,
    rarity: u32,
    level: u32,
    refinement: u32,
    attack: u32,
    sub_stat: Option<(String, String)>,
}

#[derive(Serialize)]
struct ArtifactSlotDto {
    slot_name: String,
    equipped: bool,
    set_name: String,
    icon: String,
    rarity: u32,
    level: u32,
    main_label: String,
    main_value: String,
    substats: Vec<(String, String)>,
}

#[derive(Serialize)]
struct MatNeedDto {
    id: u32,
    name: String,
    icon: String,
    rarity: u32,
    owned: u32,
    needed: u32,
    craftable: u32,
}

#[derive(Serialize)]
struct OwnedWeaponDto {
    guid: String,
    id: u32,
    name: String,
    icon: String,
    rarity: u32,
    weapon_type: String,
    level: u32,
    max_level: u32,
    ascension: u32,
    refinement: u32,
    attack: u32,
    sub_stat: Option<(String, String)>,
    equipped_on: Option<String>,
}

#[derive(Serialize)]
struct UpcomingCharDto {
    id: u32,
    name: String,
    name_en: String,
    icon: String,
    rarity: u32,
    element: String,
    element_key: String,
    weapon_type: String,
    stats: Vec<(String, String)>,
    materials: Vec<MatNeedDto>,
}

#[derive(Serialize)]
struct UpcomingWeaponDto {
    id: u32,
    name: String,
    icon: String,
    rarity: u32,
    weapon_type: String,
    stats: Vec<(String, String)>,
    passive_name: String,
    passive_desc: String,
    materials: Vec<MatNeedDto>,
}

#[derive(Serialize)]
struct MaterialsPayload {
    items: Vec<MaterialItemDto>,
    mora: u64,
}

#[derive(Clone, Serialize)]
struct MatUserDto {
    kind: String,
    id: u32,
    name: String,
    icon: String,
    rarity: u32,
    owned: bool,
    upcoming: bool,
}

#[derive(Serialize)]
struct MaterialItemDto {
    id: u32,
    name: String,
    icon: String,
    rarity: u32,
    category: String,
    owned: u32,
    needed: u32,
    craftable: u32,
    on_map: bool,
    used_by: Vec<MatUserDto>,
}

#[derive(Serialize)]
struct PlannerPayload {
    only_missing: bool,
    percent_mode: bool,
    goals: Vec<PlannerGoalDto>,
    totals: Vec<PlannerTotalDto>,
    char_exp_need: u64,
    char_exp_have: u64,
    weapon_exp_need: u64,
    weapon_exp_have: u64,
    character_picker: Vec<PickerEntryDto>,
    weapon_picker: Vec<PickerEntryDto>,
}

#[derive(Serialize)]
struct PlannerGoalDto {
    index: usize,
    kind: String,
    id: u32,
    name: String,
    icon: String,
    rarity: u32,
    upcoming: bool,
    owned: bool,
    now_text: String,
    level: u32,
    ascension: u32,
    talents: [u32; 3],
    exp: u64,
    needs: Vec<PlannerNeedDto>,
}

#[derive(Serialize)]
struct PlannerNeedDto {
    id: u32,
    name: String,
    icon: String,
    rarity: u32,
    owned: u32,
    needed: u32,
    percent: Option<u32>,
    ok: bool,
}

#[derive(Serialize)]
struct PlannerTotalDto {
    id: u32,
    name: String,
    icon: String,
    rarity: u32,
    owned: u32,
    needed: u32,
    percent: Option<u32>,
    missing: bool,
    on_map: bool,
}

#[derive(Serialize)]
struct PickerEntryDto {
    kind: String,
    id: u32,
    guid: Option<String>,
    name: String,
    icon: String,
    rarity: u32,
    subtitle: String,
    owned: bool,
    upcoming: bool,
}

#[derive(Serialize)]
struct AchievementsPayload {
    done_count: usize,
    total_count: usize,
    done_primos: u32,
    total_primos: u32,
    versions: Vec<String>,
    categories: Vec<AchCategoryDto>,
}

#[derive(Serialize)]
struct AchCategoryDto {
    index: usize,
    name: String,
    done: usize,
    total: usize,
    primos_left: u32,
    items: Vec<AchItemDto>,
    groups: Vec<Vec<AchItemDto>>,
}

#[derive(Clone, Serialize)]
struct AchItemDto {
    id: u32,
    name: String,
    desc: String,
    reward: u32,
    ver: String,
    done: bool,
}

#[derive(Serialize)]
struct EventsPayload {
    events: Vec<EventDto>,
    versions: Vec<VersionDto>,
}

#[derive(Serialize)]
struct EventDto {
    id: u64,
    title: String,
    kind: String,
    start: i64,
    end: i64,
    days_left: i64,
    banner: String,
    description: String,
}

#[derive(Serialize)]
struct VersionDto {
    name: String,
    start: i64,
    end: i64,
}

#[derive(Serialize)]
struct MapPayload {
    active_map: u32,
    maps: Vec<MapDefDto>,
    groups: Vec<MapGroupDto>,
    shortcuts: Vec<MapShortcutDto>,
    player: Option<PlayerDto>,
    collected_total: usize,
    chests_opened: usize,
    points_total: usize,
}

#[derive(Serialize)]
struct MapDefDto {
    id: u32,
    name: String,
    version: String,
    origin: [f32; 2],
    size: [f32; 2],
    max_level: u32,
    has_underground: bool,
    anchors: Vec<MapAnchorDto>,
    sites: Vec<MapSiteDto>,
}

#[derive(Serialize)]
struct MapSiteDto {
    id: u32,
    name: String,
    default_floor: usize,
    entrance: [f32; 2],
    extent: Option<[f32; 4]>,
    floors: Vec<MapFloorDto>,
}

#[derive(Serialize)]
struct MapFloorDto {
    id: u32,
    name: String,
    tag: String,
    rect: [f32; 4],
    has_image: bool,
}

#[derive(Serialize)]
struct MapAnchorDto {
    id: u32,
    parent: u32,
    name: String,
    x: f32,
    y: f32,
}

#[derive(Serialize)]
struct MapGroupDto {
    id: u32,
    name: String,
    items: Vec<MapLabelDto>,
}

#[derive(Serialize)]
struct MapLabelDto {
    id: u32,
    parent: u32,
    name: String,
    total: usize,
    collected: usize,
    can_mark: bool,
    refresh: u32,
    is_teleport: bool,
}

#[derive(Serialize)]
struct MapShortcutDto {
    kind: String,
    id: u32,
    name: String,
    icon: String,
    rarity: u32,
    label_ids: Vec<u32>,
}

#[derive(Serialize)]
struct MapPointDto {
    id: u32,
    label: u32,
    x: f32,
    y: f32,
    floor: u16,
    collected: bool,
    /// 0 = unknown (unvisited chest, dimmed), 1 = confirmed/normal (crisp), 2 = collected/verified gone (hidden).
    status: u8,
    can_mark: bool,
    refresh: u32,
}

#[derive(Serialize)]
struct MapRouteDto {
    stages: Vec<MapRouteStageDto>,
    total_seconds: f32,
    total_metres: f32,
    total_stops: usize,
    truncated: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct MapRouteStageDto {
    teleport: Option<MapRouteSpotDto>,
    stops: Vec<MapRouteSpotDto>,
    seconds: f32,
    metres: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct MapRouteSpotDto {
    id: u32,
    label: u32,
    x: f32,
    y: f32,
    floor: u16,
}

#[derive(Serialize)]
struct PlayerDto {
    scene: u32,
    map: u32,
    at: [f32; 2],
    x: f32,
    y: f32,
    z: f32,
    floor: u32,
    yaw: Option<f32>,
    facing: f32,
    range_px: f32,
}

#[derive(Serialize)]
struct LaunchCheckDto {
    running: Vec<ProcessDto>,
    launched: bool,
    error: Option<String>,
}

#[derive(Serialize)]
struct ProcessDto {
    pid: u32,
    name: String,
}

// ---------------------------------------------------------------------------
// Helpers

fn is_russian(b: &Backend) -> bool {
    b.settings
        .lock()
        .map(|s| s.language == Language::Ru)
        .unwrap_or(true)
}

fn owned_map(roster: &crate::player_data::Roster) -> HashMap<u32, u32> {
    let mut map = HashMap::new();
    if let Some(mora) = roster.mora {
        map.insert(MORA, mora.min(u32::MAX as u64) as u32);
    }
    for item in &roster.items {
        if item.has_material() {
            *map.entry(item.item_id).or_default() += item.material().count;
        }
    }
    map
}

fn format_fight_prop(prop_id: u32, name: &str, value: f32, russian: bool) -> (String, String) {
    let (en, ru, pct) = match prop_id {
        2000 => ("HP", "ОЗ", false),
        2001 => ("ATK", "Сила атаки", false),
        2002 => ("DEF", "Защита", false),
        28 => ("Elemental Mastery", "Мастерство стихий", false),
        20 => ("Crit Rate", "Шанс крит. попадания", true),
        22 => ("Crit DMG", "Крит. урон", true),
        23 => ("Energy Recharge", "Восстановление энергии", true),
        26 => ("Healing Bonus", "Бонус лечения", true),
        30 => ("Physical DMG", "Физ. урон", true),
        40 => ("Pyro DMG", "Пиро урон", true),
        41 => ("Electro DMG", "Электро урон", true),
        42 => ("Hydro DMG", "Гидро урон", true),
        43 => ("Dendro DMG", "Дендро урон", true),
        44 => ("Anemo DMG", "Анемо урон", true),
        45 => ("Geo DMG", "Гео урон", true),
        46 => ("Cryo DMG", "Крио урон", true),
        _ => (name, name, false),
    };
    let val = if pct {
        format!("{:.1}%", value * 100.0)
    } else {
        format!("{:.0}", value)
    };
    (if russian { ru } else { en }.to_owned(), val)
}

fn format_art_prop(prop: &str, value: f32, russian: bool) -> (String, String) {
    let short = prop.trim_start_matches("FIGHT_PROP_");
    let (en, ru, pct) = match short {
        "HP" | "BASE_HP" => ("HP", "ОЗ", false),
        "HP_PERCENT" => ("HP%", "ОЗ%", true),
        "ATTACK" | "BASE_ATTACK" => ("ATK", "АТК", false),
        "ATTACK_PERCENT" => ("ATK%", "АТК%", true),
        "DEFENSE" | "BASE_DEFENSE" => ("DEF", "ЗЩТ", false),
        "DEFENSE_PERCENT" => ("DEF%", "ЗЩТ%", true),
        "ELEMENT_MASTERY" => ("EM", "МС", false),
        "CRITICAL" => ("CR", "КШ", true),
        "CRITICAL_HURT" => ("CD", "КУ", true),
        "CHARGE_EFFICIENCY" => ("ER", "ВЭ", true),
        "HEAL_ADD" => ("Heal", "Леч.", true),
        "PHYSICAL_ADD_HURT" => ("Phys", "Физ.", true),
        "FIRE_ADD_HURT" => ("Pyro", "Пиро", true),
        "WATER_ADD_HURT" => ("Hydro", "Гидро", true),
        "WIND_ADD_HURT" => ("Anemo", "Анемо", true),
        "ELEC_ADD_HURT" => ("Electro", "Электро", true),
        "GRASS_ADD_HURT" => ("Dendro", "Дендро", true),
        "ICE_ADD_HURT" => ("Cryo", "Крио", true),
        "ROCK_ADD_HURT" => ("Geo", "Гео", true),
        _ => (short, short, false),
    };
    let val = if pct {
        format!("{:.1}%", value * 100.0)
    } else {
        format!("{:.0}", value)
    };
    (if russian { ru } else { en }.to_owned(), val)
}

fn build_mat_needs(
    costs: &BTreeMap<u32, u32>,
    data: &UpgradeData,
    live: &live_data::Upcoming,
    owned: &HashMap<u32, u32>,
    russian: bool,
) -> Vec<MatNeedDto> {
    let mut ids: Vec<u32> = costs.keys().copied().collect();
    ids.sort_by_key(|id| (*id != MORA, *id));
    ids.into_iter()
        .map(|id| {
            let mat = data.materials.get(&id).or_else(|| live.materials.get(&id));
            let name = mat
                .map(|m| m.name.get(russian).to_owned())
                .unwrap_or_else(|| format!("#{id}"));
            let icon = mat.map(|m| m.icon.clone()).unwrap_or_default();
            let rarity = mat.map_or(1, |m| m.rarity.max(1));
            MatNeedDto {
                id,
                name,
                icon,
                rarity,
                owned: owned.get(&id).copied().unwrap_or(0),
                needed: costs[&id],
                craftable: 0,
            }
        })
        .collect()
}

fn format_character(
    info: &AvatarInfo,
    roster: &crate::player_data::Roster,
    by_guid: &HashMap<u64, usize>,
    owned: &HashMap<u32, u32>,
    data: &UpgradeData,
    live: &live_data::Upcoming,
    russian: bool,
) -> Option<OwnedCharDto> {
    let ascension = ascension_of(info);
    let (name, name_en, icon, rarity, elem_game, weapon_type, max_level, max_ascension) =
        if let Some(avatar) = data.avatars.get(&info.avatar_id) {
            let depot = depot_of(data, info);
            let max_asc = avatar.promotions.len().saturating_sub(1) as u32;
            let max_lv = avatar
                .promotions
                .get(ascension as usize)
                .map_or(90, |p| p.max_level);
            (
                avatar.name.get(russian).to_owned(),
                avatar.name.en.clone(),
                avatar.icon.clone(),
                avatar.rarity,
                depot.map_or("", |d| d.element.as_str()).to_owned(),
                avatar.weapon_type.clone(),
                max_lv,
                max_asc,
            )
        } else if let Some(new) = live.character(info.avatar_id) {
            (
                new.name.get(russian).to_owned(),
                new.name.en.clone(),
                new.icon.clone(),
                new.rarity,
                new.element.clone(),
                new.weapon_type.clone(),
                MAX_LEVELS.get(ascension as usize).copied().unwrap_or(90),
                6,
            )
        } else {
            return None;
        };

    let (elem_name, _) = element(&elem_game, russian);
    let mut stats = Vec::new();
    for (id, hide_zero) in [
        (2000, false),
        (2001, false),
        (2002, false),
        (28, false),
        (20, false),
        (22, false),
        (23, false),
        (26, true),
        (30, true),
        (40, true),
        (41, true),
        (42, true),
        (43, true),
        (44, true),
        (45, true),
        (46, true),
    ] {
        let val = info.fight_prop_map.get(&id).copied().unwrap_or(0.0);
        if hide_zero && val <= 0.0001 {
            continue;
        }
        stats.push(format_fight_prop(id, "", val, russian));
    }

    let kinds = if russian {
        ["Обычная", "Навык", "Взрыв"]
    } else {
        ["Normal", "Skill", "Burst"]
    };
    let mut talents = Vec::new();
    if let Some(depot) = depot_of(data, info) {
        for (i, t) in [&depot.normal, &depot.skill, &depot.burst]
            .into_iter()
            .enumerate()
        {
            let (lv, extra) = talent_level(info, t);
            talents.push(TalentLevelDto {
                kind: kinds[i].to_owned(),
                level: lv,
                extra,
            });
        }
    } else if let Some(ids) = guessed_talent_ids(info) {
        for (i, skill_id) in ids.into_iter().enumerate() {
            let lv = info.skill_level_map.get(&skill_id).copied().unwrap_or(1);
            let extra = info
                .proud_skill_extra_level_map
                .get(&skill_id)
                .copied()
                .unwrap_or(0);
            talents.push(TalentLevelDto {
                kind: kinds[i].to_owned(),
                level: lv,
                extra,
            });
        }
    }

    let equipped: Vec<&Item> = info
        .equip_guid_list
        .iter()
        .filter_map(|g| by_guid.get(g))
        .map(|i| &roster.items[*i])
        .collect();

    let weapon = equipped.iter().find(|it| is_weapon(it)).and_then(|it| {
        let w = data.weapons.get(&it.item_id)?;
        let st = it.equip().weapon();
        let (atk, sub) = data.weapon_stats(w, st.level, st.promote_level);
        let sub_stat = (!w.sub_prop.is_empty() && sub > 0.0)
            .then(|| format_art_prop(&w.sub_prop, sub, russian));
        Some(EquippedWeaponDto {
            id: it.item_id,
            name: w.name.get(russian).to_owned(),
            icon: w.icon.clone(),
            rarity: w.rarity,
            level: st.level,
            refinement: weapon_refinement(it),
            attack: atk.round() as u32,
            sub_stat,
        })
    });

    const SLOTS: [(&str, &str, &str); 5] = [
        ("EQUIP_BRACER", "Flower", "Цветок"),
        ("EQUIP_NECKLACE", "Plume", "Перо"),
        ("EQUIP_SHOES", "Sands", "Пески"),
        ("EQUIP_RING", "Goblet", "Кубок"),
        ("EQUIP_DRESS", "Circlet", "Корона"),
    ];
    let mut artifacts = Vec::new();
    for (slot_key, en, ru) in SLOTS {
        let found = equipped.iter().find(|item| {
            item.has_equip()
                && item.equip().has_reliquary()
                && data
                    .artifacts
                    .get(&item.item_id)
                    .is_some_and(|a| a.slot == slot_key)
        });
        if let Some(item) = found
            && let Some(art) = data.artifacts.get(&item.item_id)
        {
            let rel = item.equip().reliquary();
            let lv = rel.level.saturating_sub(1);
            let set_name = data
                .sets
                .get(&art.set)
                .map_or("", |s| s.get(russian))
                .to_owned();
            let (main_label, main_value) = data
                .main_props
                .get(&rel.main_prop_id)
                .map(|p| {
                    let v = data.main_value(art.rarity, p, lv).unwrap_or(0.0);
                    format_art_prop(p, v, russian)
                })
                .unwrap_or_default();
            let mut substats: Vec<(String, f32, String)> = Vec::new();
            for aid in &rel.append_prop_id_list {
                if let Some(af) = data.affixes.get(aid) {
                    let (lbl, _) = format_art_prop(&af.prop, af.value, russian);
                    if let Some(ex) = substats.iter_mut().find(|(l, _, _)| *l == lbl) {
                        ex.1 += af.value;
                    } else {
                        substats.push((lbl, af.value, af.prop.clone()));
                    }
                }
            }
            let substats = substats
                .into_iter()
                .map(|(_, v, p)| format_art_prop(&p, v, russian))
                .collect();
            artifacts.push(ArtifactSlotDto {
                slot_name: if russian { ru } else { en }.to_owned(),
                equipped: true,
                set_name,
                icon: art.icon.clone(),
                rarity: art.rarity,
                level: lv,
                main_label,
                main_value,
                substats,
            });
        } else {
            artifacts.push(ArtifactSlotDto {
                slot_name: if russian { ru } else { en }.to_owned(),
                equipped: false,
                set_name: String::new(),
                icon: String::new(),
                rarity: 0,
                level: 0,
                main_label: String::new(),
                main_value: String::new(),
                substats: Vec::new(),
            });
        }
    }

    let mut costs = BTreeMap::new();
    if let Some(avatar) = data.avatars.get(&info.avatar_id) {
        for p in &avatar.promotions {
            add_step(&mut costs, &p.cost);
        }
        if let Some(depot) = depot_of(data, info) {
            for t in [&depot.normal, &depot.skill, &depot.burst] {
                for step in &t.upgrades {
                    add_step(&mut costs, step);
                }
            }
        }
    } else if let Some(new) = live.character(info.avatar_id) {
        merge(&mut costs, &new.ascension);
        merge(&mut costs, &new.talent_costs);
    }
    let materials = build_mat_needs(&costs, data, live, owned, russian);

    Some(OwnedCharDto {
        guid: info.guid.to_string(),
        id: info.avatar_id,
        name,
        name_en,
        icon,
        rarity,
        element: elem_name.to_owned(),
        element_key: elem_game,
        weapon_type: weapon_type_name(&weapon_type, russian).to_owned(),
        level: level_of(info),
        max_level,
        ascension,
        max_ascension,
        constellation: info.talent_id_list.len(),
        friendship: info.fetter_info.exp_level,
        stats,
        talents,
        weapon,
        artifacts,
        materials,
    })
}

// ---------------------------------------------------------------------------
// Tauri Commands

#[tauri::command]
fn get_hub_snapshot(backend: tauri::State<'_, Arc<Backend>>) -> HubSnapshot {
    let russian = is_russian(&backend);
    let state = backend.state_rx.borrow().clone();
    let live = live_data::current();
    let data = upgrade_store::data();
    let settings = backend.settings.lock().unwrap().clone();

    let owned_char_ids: HashSet<u32> = state
        .roster
        .characters
        .iter()
        .filter(|c| c.avatar_type == 1)
        .map(|c| c.avatar_id)
        .collect();
    let character_count = state
        .roster
        .characters
        .iter()
        .filter(|c| {
            c.avatar_type == 1
                && (data.avatars.contains_key(&c.avatar_id)
                    || live.character(c.avatar_id).is_some())
        })
        .count();
    let weapon_count = state.roster.items.iter().filter(|i| is_weapon(i)).count();
    let upcoming_count = live
        .upcoming_characters()
        .filter(|c| !owned_char_ids.contains(&c.id))
        .count()
        + live.upcoming_weapons().count();

    let uid = state.profile.as_ref().map(|p| p.uid).unwrap_or(0);
    let done_set = backend
        .achievements
        .lock()
        .ok()
        .and_then(|a| a.by_profile.get(&uid).cloned())
        .unwrap_or_default();
    let (mut ach_done, mut ach_total, mut ach_primos_left) = (0, 0, 0);
    with_active_ach_db(&backend, russian, |db| {
        if let Some(db) = db {
            for a in db.categories.iter().flat_map(|c| c.entries.iter()).flatten() {
                ach_total += 1;
                if done_set.contains(&a.id) {
                    ach_done += 1;
                } else {
                    ach_primos_left += a.reward;
                }
            }
        }
    });

    let now_ts = chrono::Utc::now().timestamp();
    let all_ev = events::all(now_ts);
    let mut active_events: Vec<HubEventDto> = all_ev
        .iter()
        .filter(|e| {
            if e.start > now_ts || e.end <= now_ts || e.kind == events::Kind::Astral {
                return false;
            }
            if (e.end - e.start) > 65 * 86400 {
                return false;
            }
            let t = e.title(russian).to_lowercase();
            let noisy = [
                "наборы помощи приключенцам",
                "booster bundle",
                "описание задания мира",
                "world quest overview",
                "священный призыв семерых",
                "genius invokation tcg",
                "репертуар мириад мелодий",
                "repertoire of myriad melodies",
            ];
            !noisy.iter().any(|kw| t.contains(kw))
        })
        .map(|e| HubEventDto {
            id: e.id,
            title: e.title(russian).to_owned(),
            kind: format!("{:?}", e.kind),
            start: e.start,
            end: e.end,
            days_left: ((e.end - now_ts) / 86400).max(0),
            banner: e.banner.clone(),
            description: e.text(russian).to_owned(),
        })
        .collect();
    // Sort active events from shortest remaining / shortest duration to longest.
    active_events.sort_by_key(|e| (e.end - e.start, e.end - now_ts));
    active_events.truncate(5);
    let abyss_end_fallback = all_ev
        .iter()
        .find(|e| e.kind == events::Kind::Abyss && e.start <= now_ts && e.end > now_ts)
        .map(|e| e.end);
    let theater_end_fallback = all_ev
        .iter()
        .find(|e| e.kind == events::Kind::Theater && e.start <= now_ts && e.end > now_ts)
        .map(|e| e.end);
    let onslaught_next_start = all_ev
        .iter()
        .filter(|e| {
            let t = e.title(false).to_lowercase();
            let tru = e.title(true).to_lowercase();
            (t.contains("stygian onslaught") || tru.contains("мрачное нашествие")) && e.start > now_ts
        })
        .map(|e| e.start)
        .min();

    let mut recent_changes = Vec::new();
    for batch in state.changes.iter().rev().take(6) {
        for ch in &batch.changes {
            let (label, kind) = match &ch.kind {
                crate::changes::ChangeKind::Mora => (
                    if russian { "Мора" } else { "Mora" }.to_owned(),
                    "mora".to_owned(),
                ),
                crate::changes::ChangeKind::Primogems => (
                    if russian { "Примогемы" } else { "Primogems" }.to_owned(),
                    "primo".to_owned(),
                ),
                crate::changes::ChangeKind::Item(id) => {
                    let (n, _) = resolve_item_name_and_icon(*id, data, &live, russian);
                    (n, "item".to_owned())
                }
                crate::changes::ChangeKind::Level(id) => (
                    data.avatars
                        .get(id)
                        .map(|a| a.name.get(russian).to_owned())
                        .or_else(|| live.character(*id).map(|c| c.name.get(russian).to_owned()))
                        .unwrap_or_else(|| format!("#{id}")),
                    "level".to_owned(),
                ),
                crate::changes::ChangeKind::Talent(id, _) => (
                    data.avatars
                        .get(id)
                        .map(|a| a.name.get(russian).to_owned())
                        .or_else(|| live.character(*id).map(|c| c.name.get(russian).to_owned()))
                        .unwrap_or_else(|| format!("#{id}")),
                    "talent".to_owned(),
                ),
                crate::changes::ChangeKind::ChestOpened(_) => (
                    if russian { "Сундук открыт" } else { "Chest opened" }.to_owned(),
                    "chest".to_owned(),
                ),
                crate::changes::ChangeKind::Note(t) => (t.clone(), "note".to_owned()),
                _ => continue,
            };
            recent_changes.push(ChangeLineDto {
                label,
                delta: ch.delta,
                kind,
            });
            if recent_changes.len() >= 8 {
                break;
            }
        }
    }

    let profiles: Vec<ProfileDto> = profiles::list()
        .into_iter()
        .map(|p: ProfileSummary| ProfileDto {
            uid: p.uid,
            nickname: p.nickname,
            region: crate::hoyolab::region_label_for_uid(p.uid).to_owned(),
            items: p.items,
            characters: p.characters,
            achievements: p.achievements,
            updated_at: p.updated_at,
            hoyolab_linked: crate::hoyolab::has_auth(p.uid),
            hoyolab_status: crate::hoyolab::status_for_uid(p.uid),
        })
        .collect();

    let owned_mats = owned_map(&state.roster);
    // Exact Genshin Impact material IDs:
    // 220007 = Condensed Resin, 107009 = Fragile Resin, 107012 = Transient Resin
    let resin_condensed = owned_mats.get(&220007).copied().unwrap_or(0);
    let resin_fragile = owned_mats.get(&107009).copied().unwrap_or(0);
    let resin_transient = owned_mats.get(&107012).copied().unwrap_or(0);
    let hoyolab = state
        .profile
        .as_ref()
        .map(|p| crate::hoyolab::cached_snapshot(p.uid))
        .unwrap_or_else(|| crate::hoyolab::HoYoSnapshot {
            status: "not_linked".to_owned(),
            ..Default::default()
        });

    let launch_status = match backend.launch_status.lock().map(|s| s.clone()).unwrap_or_default() {
        game_launch::Status::Idle => String::new(),
        game_launch::Status::Working(s) => s,
        game_launch::Status::Done(s) => s,
        game_launch::Status::Failed(s) => s,
    };

        let saved_key_exists = crate::storage_dir(APP_ID)
            .map(|d| d.join("session_key.bin").is_file())
            .unwrap_or(false);
        let saved_key_uid = state.capture_progress.key_uid.or_else(|| {
            if saved_key_exists {
                crate::monitor::load_session_key_uid()
            } else {
                None
            }
        });

    HubSnapshot {
        app_version: env!("CARGO_PKG_VERSION").to_owned(),
        live_version: if live.live_version.is_empty() {
            live.version.clone()
        } else {
            live.live_version.clone()
        },
        beta_version: live.version.clone(),
        capturing: state.capturing,
        capture_error: state.capture_error,
        capture_progress: CaptureProgressDto {
            session: state.capture_progress.session,
            key_found: state.capture_progress.key_found,
            items: state.capture_progress.items,
            characters: state.capture_progress.characters,
            achievements: state.capture_progress.achievements,
            failed: state.capture_progress.failed,
        },
        saved_key: saved_key_exists,
        saved_key_uid,
        active_profile: state.profile.map(|p| ActiveProfileDto {
            uid: p.uid,
            nickname: p.nickname,
            region: crate::hoyolab::region_label_for_uid(p.uid).to_owned(),
        }),
        profiles,
        language: if russian { "ru" } else { "en" }.to_owned(),
        sidebar_collapsed: settings.sidebar_collapsed,
        character_count,
        weapon_count,
        item_count: state.roster.items.len(),
        mora: state.roster.mora.unwrap_or(0),
        upcoming_count,
        ach_done,
        ach_total,
        ach_primos_left,
        wish_url_ready: backend.wish_rx.borrow().is_some(),
        wish_url_fresh: {
            let ready = backend.wish_rx.borrow().is_some();
            let cap = backend
                .wish_url_captured_at
                .load(std::sync::atomic::Ordering::Relaxed);
            ready && cap > 0 && (now_ts - cap) < 23 * 3600
        },
        wish_url_age_secs: {
            let ready = backend.wish_rx.borrow().is_some();
            let cap = backend
                .wish_url_captured_at
                .load(std::sync::atomic::Ordering::Relaxed);
            if ready && cap > 0 && now_ts >= cap {
                Some((now_ts - cap) as u64)
            } else {
                None
            }
        },
        can_export_good: state.updated.characters_updated.is_some()
            && state.updated.items_updated.is_some(),
        can_sync_ach: state.updated.achievements_updated.is_some(),
        planner_goal_count: backend.planner.lock().map(|p| p.goals.len()).unwrap_or(0),
        recent_changes,
        active_events,
        game_running: game_launch::game_running(),
        launch_status,
        resin_condensed,
        resin_fragile,
        resin_transient,
        hoyolab,
        auto_checkin: settings.auto_checkin,
        onslaught_next_start,
        abyss_end_fallback,
        theater_end_fallback,
        update: backend.updater.snapshot(),
    }
}

#[tauri::command]
fn get_characters_data(backend: tauri::State<'_, Arc<Backend>>) -> CharactersPayload {
    let russian = is_russian(&backend);
    let state = backend.state_rx.borrow().clone();
    let roster = &state.roster;
    let data = upgrade_store::data();
    let live = live_data::current();
    let owned_mats = owned_map(roster);

    let by_guid: HashMap<u64, usize> = roster
        .items
        .iter()
        .enumerate()
        .map(|(i, it)| (it.guid, i))
        .collect();

    let mut owned_chars: Vec<OwnedCharDto> = roster
        .characters
        .iter()
        .filter(|c| c.avatar_type == 1)
        .filter_map(|info| {
            format_character(info, roster, &by_guid, &owned_mats, data, &live, russian)
        })
        .collect();
    owned_chars.sort_by_key(|c| {
        (
            std::cmp::Reverse(c.level),
            std::cmp::Reverse(c.rarity),
            c.id,
        )
    });

    let mut equipped_on: HashMap<u64, String> = HashMap::new();
    for c in &roster.characters {
        if c.avatar_type != 1 {
            continue;
        }
        let cname = data
            .avatars
            .get(&c.avatar_id)
            .map(|a| a.name.get(russian).to_owned())
            .or_else(|| live.character(c.avatar_id).map(|n| n.name.get(russian).to_owned()))
            .unwrap_or_else(|| format!("#{}", c.avatar_id));
        for g in &c.equip_guid_list {
            equipped_on.insert(*g, cname.clone());
        }
    }

    let mut weapons: Vec<OwnedWeaponDto> = roster
        .items
        .iter()
        .filter(|it| is_weapon(it))
        .filter_map(|it| {
            let w = data.weapons.get(&it.item_id)?;
            let st = it.equip().weapon();
            let (atk, sub) = data.weapon_stats(w, st.level, st.promote_level);
            let sub_stat = (!w.sub_prop.is_empty() && sub > 0.0)
                .then(|| format_art_prop(&w.sub_prop, sub, russian));
            let max_level = MAX_LEVELS.get(st.promote_level as usize).copied().unwrap_or(90);
            Some(OwnedWeaponDto {
                guid: it.guid.to_string(),
                id: it.item_id,
                name: w.name.get(russian).to_owned(),
                icon: w.icon.clone(),
                rarity: w.rarity,
                weapon_type: weapon_type_name(&w.weapon_type, russian).to_owned(),
                level: st.level,
                max_level,
                ascension: st.promote_level,
                refinement: weapon_refinement(it),
                attack: atk.round() as u32,
                sub_stat,
                equipped_on: equipped_on.get(&it.guid).cloned(),
            })
        })
        .collect();
    weapons.sort_by_key(|w| (std::cmp::Reverse(w.rarity), std::cmp::Reverse(w.level), w.name.clone()));

    let owned_ids: HashSet<u32> = owned_chars.iter().map(|c| c.id).collect();
    let upcoming_characters = live
        .upcoming_characters()
        .filter(|c| !owned_ids.contains(&c.id))
        .map(|c| {
            let (ename, _) = element(&c.element, russian);
            let mut costs = c.ascension.clone();
            merge(&mut costs, &c.talent_costs);
            UpcomingCharDto {
                id: c.id,
                name: c.name.get(russian).to_owned(),
                name_en: c.name.en.clone(),
                icon: c.icon.clone(),
                rarity: c.rarity,
                element: ename.to_owned(),
                element_key: c.element.clone(),
                weapon_type: weapon_type_name(&c.weapon_type, russian).to_owned(),
                stats: c
                    .stats
                    .iter()
                    .map(|(k, v)| {
                        let val = if k.ends_with('%') {
                            format!("{v:.1}%")
                        } else {
                            format!("{v:.0}")
                        };
                        (k.clone(), val)
                    })
                    .collect(),
                materials: build_mat_needs(&costs, data, &live, &owned_mats, russian),
            }
        })
        .collect();

    let upcoming_weapons = live
        .upcoming_weapons()
        .map(|w| UpcomingWeaponDto {
            id: w.id,
            name: w.name.get(russian).to_owned(),
            icon: w.icon.clone(),
            rarity: w.rarity,
            weapon_type: weapon_type_name(&w.weapon_type, russian).to_owned(),
            stats: w
                .stats
                .iter()
                .map(|(k, v)| {
                    let val = if k.ends_with('%') {
                        format!("{v:.1}%")
                    } else if *v < 10.0 && (*v - v.round()).abs() > 0.01 {
                        format!("{v:.1}%")
                    } else {
                        format!("{v:.0}")
                    };
                    (k.clone(), val)
                })
                .collect(),
            passive_name: w.passive.name.get(russian).to_owned(),
            passive_desc: strip_game_tags(w.passive.description.get(russian)),
            materials: build_mat_needs(&w.ascension, data, &live, &owned_mats, russian),
        })
        .collect();

    CharactersPayload {
        owned: owned_chars,
        weapons,
        upcoming_characters,
        upcoming_weapons,
    }
}

#[tauri::command]
fn get_materials_data(backend: tauri::State<'_, Arc<Backend>>) -> MaterialsPayload {
    let russian = is_russian(&backend);
    let state = backend.state_rx.borrow().clone();
    let roster = &state.roster;
    let data = upgrade_store::data();
    let live = live_data::current();
    let owned = owned_map(roster);
    let plan = backend
        .planner
        .lock()
        .ok()
        .and_then(|p| p.needs_total(roster))
        .unwrap_or_default();

    let fams = families(data, &live);
    let mut craftable_map: HashMap<u32, u32> = HashMap::new();
    for fam in &fams {
        let mut carry = 0u32;
        for &id in &fam.ids {
            if carry > 0 {
                craftable_map.insert(id, carry);
            }
            let have = owned.get(&id).copied().unwrap_or(0) + carry;
            carry = have / 3;
        }
    }

    let owned_char_ids: HashSet<u32> = roster
        .characters
        .iter()
        .filter(|c| c.avatar_type == 1)
        .map(|c| c.avatar_id)
        .collect();
    let owned_weapon_ids: HashSet<u32> = roster
        .items
        .iter()
        .filter(|it| is_weapon(it))
        .map(|it| it.item_id)
        .collect();

    let mut used_by_map: HashMap<u32, Vec<MatUserDto>> = HashMap::new();
    let mut add_user = |mat_id: u32, user: &MatUserDto| {
        if mat_id == MORA {
            return;
        }
        let list = used_by_map.entry(mat_id).or_default();
        if !list.iter().any(|u| u.kind == user.kind && u.id == user.id) {
            list.push(user.clone());
        }
    };

    for (id, a) in &data.avatars {
        if live.characters.iter().any(|c| c.id == *id) {
            continue;
        }
        let user = MatUserDto {
            kind: "character".to_owned(),
            id: *id,
            name: a.name.get(russian).to_owned(),
            icon: a.icon.clone(),
            rarity: a.rarity,
            owned: owned_char_ids.contains(id),
            upcoming: false,
        };
        for p in &a.promotions {
            for cost in &p.cost.items {
                add_user(cost.id, &user);
            }
        }
        if let Some(depot) = data.depots.get(&a.default_depot) {
            for t in [&depot.normal, &depot.skill, &depot.burst] {
                for step in &t.upgrades {
                    for cost in &step.items {
                        add_user(cost.id, &user);
                    }
                }
            }
        }
    }
    for c in &live.characters {
        let user = MatUserDto {
            kind: "character".to_owned(),
            id: c.id,
            name: c.name.get(russian).to_owned(),
            icon: c.icon.clone(),
            rarity: c.rarity,
            owned: owned_char_ids.contains(&c.id),
            upcoming: !live.is_released_character(c.id),
        };
        for &mat_id in c.ascension.keys().chain(c.talent_costs.keys()) {
            add_user(mat_id, &user);
        }
    }
    for (id, w) in &data.weapons {
        if w.rarity < 3 || live.weapons.iter().any(|lw| lw.id == *id) {
            continue;
        }
        let user = MatUserDto {
            kind: "weapon".to_owned(),
            id: *id,
            name: w.name.get(russian).to_owned(),
            icon: w.icon.clone(),
            rarity: w.rarity,
            owned: owned_weapon_ids.contains(id),
            upcoming: false,
        };
        for p in &w.promotions {
            for cost in &p.cost.items {
                add_user(cost.id, &user);
            }
        }
    }
    for w in &live.weapons {
        let user = MatUserDto {
            kind: "weapon".to_owned(),
            id: w.id,
            name: w.name.get(russian).to_owned(),
            icon: w.icon.clone(),
            rarity: w.rarity,
            owned: owned_weapon_ids.contains(&w.id),
            upcoming: !live.is_released_weapon(w.id),
        };
        for &mat_id in w.ascension.keys() {
            add_user(mat_id, &user);
        }
    }
    for users in used_by_map.values_mut() {
        users.sort_by_key(|u| {
            (
                std::cmp::Reverse(u.upcoming),
                std::cmp::Reverse(u.owned),
                u.kind != "character",
                std::cmp::Reverse(u.rarity),
                u.name.clone(),
            )
        });
    }

    let mut ids: BTreeSet<u32> = owned.keys().copied().collect();
    ids.extend(plan.keys().copied());
    let mdata = markers::data();
    let mut items: Vec<MaterialItemDto> = ids
        .into_iter()
        .filter_map(|id| {
            let mat = data.materials.get(&id).or_else(|| live.materials.get(&id))?;
            Some(MaterialItemDto {
                id,
                name: mat.name.get(russian).to_owned(),
                icon: mat.icon.clone(),
                rarity: mat.rarity.max(1),
                category: mat.category.get(russian).to_owned(),
                owned: owned.get(&id).copied().unwrap_or(0),
                needed: plan.get(&id).copied().unwrap_or(0),
                craftable: craftable_map.get(&id).copied().unwrap_or(0),
                on_map: mdata.routable(id),
                used_by: used_by_map.remove(&id).unwrap_or_default(),
            })
        })
        .collect();
    items.sort_by_key(|m| (m.needed == 0, std::cmp::Reverse(m.rarity), m.id));

    MaterialsPayload {
        items,
        mora: roster.mora.unwrap_or(0),
    }
}

#[tauri::command]
fn get_planner_data(backend: tauri::State<'_, Arc<Backend>>) -> PlannerPayload {
    let russian = is_russian(&backend);
    let state = backend.state_rx.borrow().clone();
    let roster = &state.roster;
    let data = upgrade_store::data();
    let live = live_data::current();
    let owned = owned_map(roster);
    let fams = families(data, &live);

    let planner = backend.planner.lock().unwrap();
    let mut total_map: BTreeMap<u32, u32> = BTreeMap::new();
    let (mut char_exp_need, mut weapon_exp_need) = (0u64, 0u64);

    let mut goals = Vec::new();
    for (index, goal) in planner.goals.iter().enumerate() {
        match goal {
            Goal::Character {
                id,
                level,
                ascension,
                talents,
            } => {
                let Some(subj) = character_subject(data, &live, *id) else {
                    continue;
                };
                let now = character_now(data, roster, *id);
                let needs = character_needs(data, &live, *id, &now, *level, *ascension, *talents);
                char_exp_need += needs.exp;
                merge(&mut total_map, &needs.items);
                let now_text = if now.owned {
                    if russian {
                        format!(
                            "Сейчас: Ур. {}, возв. {}, таланты {}/{}/{}",
                            now.level, now.ascension, now.talents[0], now.talents[1], now.talents[2]
                        )
                    } else {
                        format!(
                            "Now: Lv. {}, asc. {}, talents {}/{}/{}",
                            now.level, now.ascension, now.talents[0], now.talents[1], now.talents[2]
                        )
                    }
                } else if russian {
                    "Нет в аккаунте: считаю с нуля".to_owned()
                } else {
                    "Not owned: counted from the start".to_owned()
                };
                goals.push(PlannerGoalDto {
                    index,
                    kind: "character".to_owned(),
                    id: *id,
                    name: subj.name.get(russian).to_owned(),
                    icon: subj.icon,
                    rarity: subj.rarity,
                    upcoming: subj.upcoming,
                    owned: now.owned,
                    now_text,
                    level: *level,
                    ascension: *ascension,
                    talents: *talents,
                    exp: needs.exp,
                    needs: format_planner_needs(&needs.items, &owned, data, &live, &fams, planner.percent_mode, russian),
                });
            }
            Goal::Weapon {
                id,
                guid,
                level,
                ascension,
            } => {
                let Some(subj) = weapon_subject(data, &live, *id) else {
                    continue;
                };
                let now = weapon_now(roster, *guid);
                let needs = weapon_needs(data, &live, *id, &now, *level, *ascension);
                weapon_exp_need += needs.exp;
                merge(&mut total_map, &needs.items);
                let now_text = if now.owned {
                    if russian {
                        format!("Сейчас: Ур. {}, возв. {}", now.level, now.ascension)
                    } else {
                        format!("Now: Lv. {}, asc. {}", now.level, now.ascension)
                    }
                } else if russian {
                    "Нет в аккаунте: считаю с нуля".to_owned()
                } else {
                    "Not owned: counted from the start".to_owned()
                };
                goals.push(PlannerGoalDto {
                    index,
                    kind: "weapon".to_owned(),
                    id: *id,
                    name: subj.name.get(russian).to_owned(),
                    icon: subj.icon,
                    rarity: subj.rarity,
                    upcoming: subj.upcoming,
                    owned: now.owned,
                    now_text,
                    level: *level,
                    ascension: *ascension,
                    talents: [1, 1, 1],
                    exp: needs.exp,
                    needs: format_planner_needs(&needs.items, &owned, data, &live, &fams, planner.percent_mode, russian),
                });
            }
        }
    }

    let mdata = markers::data();
    let totals: Vec<PlannerTotalDto> = format_planner_needs(
        &total_map,
        &owned,
        data,
        &live,
        &fams,
        planner.percent_mode,
        russian,
    )
    .into_iter()
    .filter(|n| !planner.only_missing || !n.ok)
    .map(|n| PlannerTotalDto {
        id: n.id,
        name: n.name,
        icon: n.icon,
        rarity: n.rarity,
        owned: n.owned,
        needed: n.needed,
        percent: n.percent,
        missing: !n.ok,
        on_map: mdata.routable(n.id),
    })
    .collect();

    let char_exp_have: u64 = CHARACTER_BOOKS
        .iter()
        .map(|(id, xp)| owned.get(id).copied().unwrap_or(0) as u64 * xp)
        .sum();
    let weapon_exp_have: u64 = WEAPON_ORES
        .iter()
        .map(|(id, xp)| owned.get(id).copied().unwrap_or(0) as u64 * xp)
        .sum();

    // Pickers
    let mut character_picker = Vec::new();
    for c in &live.characters {
        let is_owned = roster
            .characters
            .iter()
            .any(|i| i.avatar_id == c.id && i.avatar_type == 1);
        let up = !live.is_released_character(c.id);
        character_picker.push(PickerEntryDto {
            kind: "character".to_owned(),
            id: c.id,
            guid: None,
            name: c.name.get(russian).to_owned(),
            icon: c.icon.clone(),
            rarity: c.rarity,
            subtitle: element(&c.element, russian).0.to_owned(),
            owned: is_owned,
            upcoming: up,
        });
    }
    for (id, a) in &data.avatars {
        if !live.is_official_character(*id) || a.promotions.len() != 7 {
            continue;
        }
        let is_owned = roster
            .characters
            .iter()
            .any(|i| i.avatar_id == *id && i.avatar_type == 1);
        let el = data
            .depots
            .get(&a.default_depot)
            .map_or("", |d| element(&d.element, russian).0);
        character_picker.push(PickerEntryDto {
            kind: "character".to_owned(),
            id: *id,
            guid: None,
            name: a.name.get(russian).to_owned(),
            icon: a.icon.clone(),
            rarity: a.rarity,
            subtitle: el.to_owned(),
            owned: is_owned,
            upcoming: false,
        });
    }
    character_picker.sort_by_key(|e| {
        (
            std::cmp::Reverse(e.upcoming),
            std::cmp::Reverse(e.owned),
            std::cmp::Reverse(e.rarity),
            e.name.clone(),
        )
    });

    let mut weapon_picker = Vec::new();
    for it in roster.items.iter().filter(|i| is_weapon(i)) {
        if let Some(w) = data.weapons.get(&it.item_id)
            && w.rarity >= 3
        {
            weapon_picker.push(PickerEntryDto {
                kind: "weapon".to_owned(),
                id: it.item_id,
                guid: Some(it.guid.to_string()),
                name: w.name.get(russian).to_owned(),
                icon: w.icon.clone(),
                rarity: w.rarity,
                subtitle: format!("Lv. {}", it.equip().weapon().level),
                owned: true,
                upcoming: false,
            });
        }
    }
    let mut live_weapon_ids: HashSet<u32> = HashSet::new();
    for w in &live.weapons {
        live_weapon_ids.insert(w.id);
        weapon_picker.push(PickerEntryDto {
            kind: "weapon".to_owned(),
            id: w.id,
            guid: None,
            name: w.name.get(russian).to_owned(),
            icon: w.icon.clone(),
            rarity: w.rarity,
            subtitle: weapon_type_name(&w.weapon_type, russian).to_owned(),
            owned: false,
            upcoming: !live.is_released_weapon(w.id),
        });
    }
    // Include all unowned / catalog weapons (3★-5★) so users can plan any weapon not on their account.
    for (id, w) in &data.weapons {
        if w.rarity < 3 || live_weapon_ids.contains(id) {
            continue;
        }
        weapon_picker.push(PickerEntryDto {
            kind: "weapon".to_owned(),
            id: *id,
            guid: None,
            name: w.name.get(russian).to_owned(),
            icon: w.icon.clone(),
            rarity: w.rarity,
            subtitle: weapon_type_name(&w.weapon_type, russian).to_owned(),
            owned: false,
            upcoming: false,
        });
    }
    weapon_picker.sort_by_key(|e| {
        (
            std::cmp::Reverse(e.upcoming),
            std::cmp::Reverse(e.owned),
            std::cmp::Reverse(e.rarity),
            e.name.clone(),
        )
    });

    PlannerPayload {
        only_missing: planner.only_missing,
        percent_mode: planner.percent_mode,
        goals,
        totals,
        char_exp_need,
        char_exp_have,
        weapon_exp_need,
        weapon_exp_have,
        character_picker,
        weapon_picker,
    }
}

fn format_planner_needs(
    items: &BTreeMap<u32, u32>,
    owned: &HashMap<u32, u32>,
    data: &UpgradeData,
    live: &live_data::Upcoming,
    fams: &[crate::planner_tab::Family],
    percent_mode: bool,
    russian: bool,
) -> Vec<PlannerNeedDto> {
    let mut handled: HashSet<u32> = HashSet::new();
    let mut out = Vec::new();
    if percent_mode {
        for fam in fams {
            let mut need_units = 0u64;
            let mut have_units = 0u64;
            let mut mult = 1u64;
            let mut top_id = 0u32;
            for &id in &fam.ids {
                if let Some(&n) = items.get(&id) {
                    need_units += n as u64 * mult;
                    top_id = id;
                    handled.insert(id);
                }
                have_units += owned.get(&id).copied().unwrap_or(0) as u64 * mult;
                mult *= 3;
            }
            if need_units > 0 && top_id != 0 {
                let pct = ((have_units * 100) / need_units).min(100) as u32;
                let mat = data.materials.get(&top_id).or_else(|| live.materials.get(&top_id));
                out.push(PlannerNeedDto {
                    id: top_id,
                    name: mat
                        .map(|m| m.name.get(russian).to_owned())
                        .unwrap_or_else(|| format!("#{top_id}")),
                    icon: mat.map(|m| m.icon.clone()).unwrap_or_default(),
                    rarity: mat.map_or(1, |m| m.rarity.max(1)),
                    owned: owned.get(&top_id).copied().unwrap_or(0),
                    needed: items.get(&top_id).copied().unwrap_or(0),
                    percent: Some(pct),
                    ok: have_units >= need_units,
                });
            }
        }
    }
    let mut ids: Vec<u32> = items.keys().copied().filter(|id| !handled.contains(id)).collect();
    ids.sort_by_key(|id| (*id != MORA, *id));
    for id in ids {
        let mat = data.materials.get(&id).or_else(|| live.materials.get(&id));
        let have = owned.get(&id).copied().unwrap_or(0);
        let need = items[&id];
        out.push(PlannerNeedDto {
            id,
            name: mat
                .map(|m| m.name.get(russian).to_owned())
                .unwrap_or_else(|| format!("#{id}")),
            icon: mat.map(|m| m.icon.clone()).unwrap_or_default(),
            rarity: mat.map_or(1, |m| m.rarity.max(1)),
            owned: have,
            needed: need,
            percent: None,
            ok: have >= need,
        });
    }
    out
}

#[tauri::command]
fn planner_add_goal(
    backend: tauri::State<'_, Arc<Backend>>,
    kind: String,
    id: u32,
    guid: Option<String>,
) {
    let mut p = backend.planner.lock().unwrap();
    if kind == "weapon" {
        p.goals.push(Goal::Weapon {
            id,
            guid: guid.and_then(|s| s.parse().ok()),
            level: 90,
            ascension: 6,
        });
    } else {
        p.goals.push(Goal::Character {
            id,
            level: 90,
            ascension: 6,
            talents: [10, 10, 10],
        });
    }
    p.save();
}

#[tauri::command]
fn planner_update_goal(
    backend: tauri::State<'_, Arc<Backend>>,
    index: usize,
    level: u32,
    ascension: u32,
    talents: Option<[u32; 3]>,
) {
    let mut p = backend.planner.lock().unwrap();
    if let Some(goal) = p.goals.get_mut(index) {
        match goal {
            Goal::Character {
                level: l,
                ascension: a,
                talents: t,
                ..
            } => {
                *l = level.clamp(1, 90);
                *a = ascension.min(6);
                if let Some(nt) = talents {
                    *t = [nt[0].clamp(1, 10), nt[1].clamp(1, 10), nt[2].clamp(1, 10)];
                }
            }
            Goal::Weapon {
                level: l,
                ascension: a,
                ..
            } => {
                *l = level.clamp(1, 90);
                *a = ascension.min(6);
            }
        }
        p.save();
    }
}

#[tauri::command]
fn planner_remove_goal(backend: tauri::State<'_, Arc<Backend>>, index: usize) {
    let mut p = backend.planner.lock().unwrap();
    if index < p.goals.len() {
        p.goals.remove(index);
        p.save();
    }
}

#[tauri::command]
fn planner_set_flags(
    backend: tauri::State<'_, Arc<Backend>>,
    only_missing: bool,
    percent_mode: bool,
) {
    let mut p = backend.planner.lock().unwrap();
    p.only_missing = only_missing;
    p.percent_mode = percent_mode;
    p.save();
}

#[tauri::command]
fn get_achievements_data(backend: tauri::State<'_, Arc<Backend>>) -> AchievementsPayload {
    let russian = is_russian(&backend);
    let uid = backend
        .state_rx
        .borrow()
        .profile
        .as_ref()
        .map(|p| p.uid)
        .unwrap_or(0);
    let done_set = backend
        .achievements
        .lock()
        .ok()
        .and_then(|a| a.by_profile.get(&uid).cloned())
        .unwrap_or_default();
    with_active_ach_db(&backend, russian, |db| {
        let Some(db) = db else {
            return AchievementsPayload {
                done_count: 0,
                total_count: 0,
                done_primos: 0,
                total_primos: 0,
                versions: Vec::new(),
                categories: Vec::new(),
            };
        };
        let (mut done_count, mut total_count, mut done_primos, mut total_primos) = (0, 0, 0, 0);
        let mut categories = Vec::new();
        for (index, cat) in db.categories.iter().enumerate() {
            let (mut cd, mut ct, mut cp_left) = (0, 0, 0);
            let mut items = Vec::new();
            let mut groups = Vec::new();
            for group in &cat.entries {
                let mut g_items = Vec::new();
                for a in group {
                    let done = done_set.contains(&a.id);
                    ct += 1;
                    total_count += 1;
                    total_primos += a.reward;
                    if done {
                        cd += 1;
                        done_count += 1;
                        done_primos += a.reward;
                    } else {
                        cp_left += a.reward;
                    }
                    let dto = AchItemDto {
                        id: a.id,
                        name: a.name.clone(),
                        desc: a.desc.clone(),
                        reward: a.reward,
                        ver: a.ver.clone(),
                        done,
                    };
                    items.push(dto.clone());
                    g_items.push(dto);
                }
                if !g_items.is_empty() {
                    groups.push(g_items);
                }
            }
            categories.push(AchCategoryDto {
                index,
                name: cat.name.clone(),
                done: cd,
                total: ct,
                primos_left: cp_left,
                items,
                groups,
            });
        }
        AchievementsPayload {
            done_count,
            total_count,
            done_primos,
            total_primos,
            versions: db.versions.clone(),
            categories,
        }
    })
}

#[tauri::command]
fn toggle_achievement(backend: tauri::State<'_, Arc<Backend>>, id: u32) -> bool {
    let uid = backend
        .state_rx
        .borrow()
        .profile
        .as_ref()
        .map(|p| p.uid)
        .unwrap_or(0);
    let mut a = backend.achievements.lock().unwrap();
    let set = a.by_profile.entry(uid).or_default();
    let now_done = if set.contains(&id) {
        set.remove(&id);
        false
    } else {
        set.insert(id);
        true
    };
    save_achievements_disk(&a);
    now_done
}

#[tauri::command]
async fn sync_achievements(backend: tauri::State<'_, Arc<Backend>>) -> Result<usize, String> {
    let (tx, rx) = oneshot::channel();
    backend
        .ui_tx
        .send(Message::FinishedAchievements(tx))
        .map_err(|e| e.to_string())?;
    let ids = rx.await.map_err(|e| e.to_string())?;
    let uid = backend
        .state_rx
        .borrow()
        .profile
        .as_ref()
        .map(|p| p.uid)
        .unwrap_or(0);
    let count = ids.len();
    let mut a = backend.achievements.lock().unwrap();
    let set = a.by_profile.entry(uid).or_default();
    set.extend(ids);
    save_achievements_disk(&a);
    Ok(count)
}

#[tauri::command]
fn get_events_data(backend: tauri::State<'_, Arc<Backend>>) -> EventsPayload {
    let russian = is_russian(&backend);
    let now = chrono::Utc::now().timestamp();
    let evs = events::all(now)
        .into_iter()
        .map(|e| EventDto {
            id: e.id,
            title: e.title(russian).to_owned(),
            kind: format!("{:?}", e.kind),
            start: e.start,
            end: e.end,
            days_left: ((e.end - now) / 86400).max(0),
            banner: e.banner.clone(),
            description: e.text(russian).to_owned(),
        })
        .collect();
    let vers = events::versions(now)
        .into_iter()
        .map(|v| VersionDto {
            name: v.name,
            start: v.start,
            end: v.start + 42 * 86400,
        })
        .collect();
    EventsPayload {
        events: evs,
        versions: vers,
    }
}

fn now_unix_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[tauri::command]
fn get_map_data(backend: tauri::State<'_, Arc<Backend>>, map_id: Option<u32>) -> MapPayload {
    let russian = is_russian(&backend);
    let state = backend.state_rx.borrow().clone();
    let uid = state.profile.as_ref().map(|p| p.uid);
    let mdata = markers::data();
    let active_map = map_id.unwrap_or(crate::atlas::WORLD);
    let now = now_unix_secs();

    let (done_counts, collected_total) = {
        let mut store = backend.marker_store.lock().unwrap();
        store.use_account(uid);
        let counts = store.done_counts(&mdata, now);
        let total = counts.values().sum::<usize>();
        (counts, total)
    };

    // Count points per label on the active map.
    let mut map_counts: HashMap<u32, usize> = HashMap::new();
    let mut map_has_underground: HashSet<u16> = HashSet::new();
    let mut active_points_total = 0usize;
    for pt in &mdata.points {
        if pt.floor != 0 {
            map_has_underground.insert(pt.map);
        }
        if u32::from(pt.map) == active_map {
            *map_counts.entry(pt.label).or_default() += 1;
            active_points_total += 1;
        }
    }

    let maps: Vec<MapDefDto> = mdata
        .atlas
        .maps
        .iter()
        .map(|m| {
            let anchors = m
                .anchors
                .iter()
                .filter(|a| a.rect[2] > a.rect[0] && a.rect[3] > a.rect[1])
                .map(|a| MapAnchorDto {
                    id: a.id,
                    parent: a.parent,
                    name: a.name(russian).to_owned(),
                    x: (a.rect[0] + a.rect[2]) * 0.5,
                    y: (a.rect[1] + a.rect[3]) * 0.5,
                })
                .collect();
            let sites = m
                .sites
                .iter()
                .filter_map(|s| {
                    if s.floors.is_empty() {
                        return None;
                    }
                    let extent = s.extent();
                    // Sites without an explicit HoYoLAB entrance default to [0, 0] (Mondstadt origin);
                    // place their entrance badge at the center of their actual floor extent instead.
                    let entrance = if s.entrance[0].abs() < 0.01 && s.entrance[1].abs() < 0.01 {
                        let e = extent?;
                        [(e[0] + e[2]) * 0.5, (e[1] + e[3]) * 0.5]
                    } else {
                        s.entrance
                    };
                    Some(MapSiteDto {
                        id: s.id,
                        name: s.name(russian),
                        default_floor: s.default.min(s.floors.len() - 1),
                        entrance,
                        extent,
                        floors: s
                            .floors
                            .iter()
                            .enumerate()
                            .map(|(idx, f)| MapFloorDto {
                                id: f.id,
                                name: f.name(russian).to_owned(),
                                tag: f.tag(idx),
                                rect: f.rect,
                                has_image: !f.url.is_empty()
                                    && f.rect[2] > f.rect[0]
                                    && f.rect[3] > f.rect[1],
                            })
                            .collect(),
                    })
                })
                .collect();
            MapDefDto {
                id: m.id,
                name: m.name(russian).to_owned(),
                version: m.version.clone(),
                origin: m.origin,
                size: m.size,
                max_level: m.max_level,
                has_underground: !m.sites.is_empty()
                    || map_has_underground.contains(&(m.id as u16)),
                anchors,
                sites,
            }
        })
        .collect();

    let mut groups: Vec<MapGroupDto> = Vec::new();
    for g in mdata.groups() {
        let mut items: Vec<MapLabelDto> = mdata
            .children(g.id)
            .filter_map(|l| {
                let total = map_counts.get(&l.id).copied().unwrap_or(0);
                let is_tp = g.id == 1;
                (total > 0).then(|| MapLabelDto {
                    id: l.id,
                    parent: l.parent,
                    name: l.name(russian).to_owned(),
                    total,
                    collected: if is_tp { 0 } else { done_counts.get(&l.id).copied().unwrap_or(0).min(total) },
                    can_mark: !is_tp && l.can_be_marked(),
                    refresh: l.refresh,
                    is_teleport: is_tp,
                })
            })
            .collect();
        if !items.is_empty() {
            items.sort_by_key(|l| std::cmp::Reverse(l.total));
            groups.push(MapGroupDto {
                id: g.id,
                name: g.name(russian).to_owned(),
                items,
            });
        }
    }

    // Build quick character & weapon material shortcuts (planner goals first, then owned roster).
    let mut shortcuts: Vec<MapShortcutDto> = Vec::new();
    if active_map == crate::atlas::WORLD {
        let udata = upgrade_store::data();
        let planner_goals = backend.planner.lock().unwrap().goals.clone();
        let mut seen_chars: HashSet<u32> = HashSet::new();
        let mut seen_weaps: HashSet<u32> = HashSet::new();

        let mut push_char = |id: u32, shortcuts: &mut Vec<MapShortcutDto>| {
            if !seen_chars.insert(id) {
                return;
            }
            let Some(c) = udata.avatars.get(&id) else {
                return;
            };
            let mut item_ids: Vec<u32> = Vec::new();
            for p in &c.promotions {
                for cost in &p.cost.items {
                    if cost.id != 202 && !item_ids.contains(&cost.id) {
                        item_ids.push(cost.id);
                    }
                }
            }
            let found = mdata.where_is(&item_ids);
            let label_ids: Vec<u32> = found
                .labels
                .into_iter()
                .filter(|lid| map_counts.get(lid).copied().unwrap_or(0) > 0)
                .collect();
            if !label_ids.is_empty() {
                shortcuts.push(MapShortcutDto {
                    kind: "character".to_owned(),
                    id,
                    name: c.name.get(russian).to_owned(),
                    icon: c.icon.clone(),
                    rarity: c.rarity,
                    label_ids,
                });
            }
        };

        let mut push_weap = |id: u32, shortcuts: &mut Vec<MapShortcutDto>| {
            if !seen_weaps.insert(id) {
                return;
            }
            let Some(w) = udata.weapons.get(&id) else {
                return;
            };
            let mut item_ids: Vec<u32> = Vec::new();
            for p in &w.promotions {
                for cost in &p.cost.items {
                    if cost.id != 202 && !item_ids.contains(&cost.id) {
                        item_ids.push(cost.id);
                    }
                }
            }
            let found = mdata.where_is(&item_ids);
            let label_ids: Vec<u32> = found
                .labels
                .into_iter()
                .filter(|lid| map_counts.get(lid).copied().unwrap_or(0) > 0)
                .collect();
            if !label_ids.is_empty() {
                shortcuts.push(MapShortcutDto {
                    kind: "weapon".to_owned(),
                    id,
                    name: w.name.get(russian).to_owned(),
                    icon: w.icon.clone(),
                    rarity: w.rarity,
                    label_ids,
                });
            }
        };

        for g in &planner_goals {
            match g {
                Goal::Character { id, .. } => push_char(*id, &mut shortcuts),
                Goal::Weapon { id, .. } => push_weap(*id, &mut shortcuts),
            }
        }
        let roster = &state.roster;
        let mut avs: Vec<_> = roster.characters.iter().collect();
        avs.sort_by_key(|a| {
            std::cmp::Reverse(a.prop_map.get(&4001).map_or(1, |p| p.ival()))
        });
        for a in avs {
            if shortcuts.iter().filter(|s| s.kind == "character").count() >= 8 {
                break;
            }
            push_char(a.avatar_id, &mut shortcuts);
        }
        let mut weaps: Vec<u32> = roster
            .items
            .iter()
            .filter(|i| is_weapon(i))
            .map(|i| i.item_id)
            .collect();
        weaps.sort_by_key(|id| {
            std::cmp::Reverse(udata.weapons.get(id).map_or(0, |w| w.rarity))
        });
        for wid in weaps {
            if shortcuts.iter().filter(|s| s.kind == "weapon").count() >= 8 {
                break;
            }
            push_weap(wid, &mut shortcuts);
        }
    }

    MapPayload {
        active_map,
        maps,
        groups,
        shortcuts,
        player: state.player.map(|p| PlayerDto {
            scene: p.scene,
            map: p.map,
            at: p.at,
            x: p.position[0],
            y: p.position[1],
            z: p.position[2],
            floor: p.floor,
            yaw: p.yaw,
            facing: p
                .facing()
                .map_or(0.0, |[dx, dy]| dy.atan2(dx) + std::f32::consts::FRAC_PI_2),
            range_px: if p.map == crate::atlas::WORLD {
                crate::chest_watch::radar() * p.scale
            } else {
                p.range * p.scale
            },
        }),
        collected_total,
        chests_opened: state
            .chests
            .chests
            .iter()
            .filter(|c| c.opened_at.is_some())
            .count(),
        points_total: active_points_total,
    }
}

/// Fast spatial index of server-seen chests on WORLD so chest markers get exact 3-state status:
/// - 0: Unknown (area not walked yet & not sent by server -> dimmed)
/// - 1: Confirmed present in world (sent by server & not opened -> crisp & bright)
/// - 2: Collected / Verified gone (opened, marked collected, or walked past without server sending it -> hidden)
struct ChestIndex {
    /// Grid cell (floor(x/32), floor(y/32)) -> Vec<(x, y, opened, seen)>
    cells: HashMap<(i32, i32), Vec<(f32, f32, bool, bool)>>,
}

impl ChestIndex {
    fn from_snapshot(snap: &crate::chests::Snapshot) -> Self {
        let mut cells: HashMap<(i32, i32), Vec<(f32, f32, bool, bool)>> = HashMap::new();
        for ch in &snap.chests {
            let Some(pos) = ch.position else {
                continue;
            };
            let (mx, my) = crate::official_chests::game_to_map(pos);
            let gx = (mx / 32.0).floor() as i32;
            let gy = (my / 32.0).floor() as i32;
            cells
                .entry((gx, gy))
                .or_default()
                .push((mx, my, ch.opened_at.is_some(), ch.seen));
        }
        Self { cells }
    }

    fn classify(
        &self,
        pt: &markers::Point,
        snap: &crate::chests::Snapshot,
        store: &markers::Store,
        refresh: u32,
        now: u64,
    ) -> u8 {
        if pt.label == markers::DOMAIN_LABEL
            && (markers::domain_info(pt.id).is_some()
                || markers::artifact_domain(pt.id).is_some()
                || markers::story_domain(pt.id).is_some_and(|s| s.kind == "trounce"))
        {
            return 1;
        }
        if matches!(
            store.state(pt.id, refresh, now),
            markers::State::Done { .. }
        ) {
            return 2;
        }
        if u32::from(pt.map) != crate::atlas::WORLD || !markers::CHEST_LABELS.contains(&pt.label) {
            return 1;
        }
        let gx = (pt.x / 32.0).floor() as i32;
        let gy = (pt.y / 32.0).floor() as i32;
        let mut best: Option<(f32, bool, bool)> = None;
        for dx in -1..=1 {
            for dy in -1..=1 {
                if let Some(list) = self.cells.get(&(gx + dx, gy + dy)) {
                    for &(cx, cy, opened, seen) in list {
                        let d2 = (cx - pt.x).powi(2) + (cy - pt.y).powi(2);
                        if d2 <= 484.0 && best.is_none_or(|(bd, _, _)| d2 < bd) {
                            best = Some((d2, opened, seen));
                        }
                    }
                }
            }
        }
        let covered = snap.coverage.is_covered(pt.x, pt.y);
        match best {
            Some((_, true, _)) => 2,
            Some((_, false, true)) => 1,
            Some((_, false, false)) => {
                if covered {
                    2
                } else {
                    1
                }
            }
            None => {
                if covered {
                    2
                } else {
                    0
                }
            }
        }
    }
}

#[derive(Serialize)]
struct FocusPointDto {
    id: u32,
    label: u32,
    x: f32,
    y: f32,
    name: String,
    subtitle: String,
}

#[derive(Serialize)]
struct MaterialMapTargetDto {
    map_id: u32,
    label_ids: Vec<u32>,
    focus_point: Option<FocusPointDto>,
}

#[tauri::command]
fn locate_material_on_map(
    backend: tauri::State<'_, Arc<Backend>>,
    item_id: u32,
) -> Option<MaterialMapTargetDto> {
    let russian = is_russian(&backend);
    let mdata = markers::data();
    let found = mdata.where_is(&[item_id]);
    if found.is_empty() {
        return None;
    }

    // 1. Domain materials (talent books, weapon materials, weekly trounce bosses):
    //    enable Domain markers (154) and focus directly on the exact domain point.
    if !found.points.is_empty() {
        for &pt_id in &found.points {
            if let Some(pt) = mdata
                .points_of(markers::DOMAIN_LABEL)
                .iter()
                .find(|p| p.id == pt_id)
            {
                let (name, subtitle) = if let Some(story) = markers::story_domain(pt_id) {
                    let n = if russian && !story.ru.is_empty() {
                        story.ru.clone()
                    } else {
                        story.en.clone()
                    };
                    (n, story.boss.clone())
                } else if let Some(row) = found.domains.first() {
                    let n = if russian && !row.ru.is_empty() {
                        row.ru.clone()
                    } else {
                        row.en.clone()
                    };
                    let day_names_ru = ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"];
                    let day_names_en = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
                    let days: Vec<&str> = row
                        .days
                        .iter()
                        .filter_map(|&d| {
                            if russian {
                                day_names_ru.get(d as usize).copied()
                            } else {
                                day_names_en.get(d as usize).copied()
                            }
                        })
                        .collect();
                    (n, days.join(" / "))
                } else {
                    (
                        if russian { "Подземелье" } else { "Domain" }.to_owned(),
                        String::new(),
                    )
                };
                return Some(MaterialMapTargetDto {
                    map_id: u32::from(pt.map),
                    label_ids: vec![markers::DOMAIN_LABEL],
                    focus_point: Some(FocusPointDto {
                        id: pt.id,
                        label: markers::DOMAIN_LABEL,
                        x: pt.x,
                        y: pt.y,
                        name,
                        subtitle,
                    }),
                });
            }
        }
    }

    // 2. Open-world materials (local specialties, ores, world bosses, mob drops, ley lines):
    //    pick the map that contains the most matching markers (preferring WORLD if tied).
    let mut by_map: HashMap<u32, usize> = HashMap::new();
    for &lid in &found.labels {
        for pt in mdata.points_of(lid) {
            *by_map.entry(u32::from(pt.map)).or_default() += 1;
        }
    }
    let map_id = by_map
        .into_iter()
        .max_by_key(|&(m, cnt)| (cnt, usize::from(m == crate::atlas::WORLD)))
        .map(|(m, _)| m)?;
    let label_ids: Vec<u32> = found
        .labels
        .into_iter()
        .filter(|&lid| mdata.points_of(lid).iter().any(|p| u32::from(p.map) == map_id))
        .collect();
    if label_ids.is_empty() {
        return None;
    }
    Some(MaterialMapTargetDto {
        map_id,
        label_ids,
        focus_point: None,
    })
}

#[derive(Serialize)]
struct DomainDropItemDto {
    id: u32,
    name: String,
    icon: String,
    rarity: u32,
    qty: u32,
}

#[derive(Serialize)]
struct DomainScheduleRowDto {
    name: String,
    days_label: String,
    is_today: bool,
    items: Vec<DomainDropItemDto>,
}

#[derive(Serialize)]
struct DomainArtifactSetDto {
    id: u32,
    name: String,
    icon: String,
}

#[derive(Serialize)]
struct DomainDetailsDto {
    /// "talents" | "weapons" | "artifacts" | "trounce" | "once"
    kind: String,
    kind_label: String,
    title: String,
    boss: String,
    today: u8,
    schedule: Vec<DomainScheduleRowDto>,
    sets: Vec<DomainArtifactSetDto>,
    drops: Vec<DomainDropItemDto>,
}

#[tauri::command]
fn get_domain_details(
    backend: tauri::State<'_, Arc<Backend>>,
    point_id: u32,
) -> Option<DomainDetailsDto> {
    let russian = is_russian(&backend);
    let udata = upgrade_store::data();
    let live = live_data::current();
    let today = markers::game_weekday();

    let fmt_days = |days: &[u8]| -> String {
        let ru = ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"];
        let en = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
        days.iter()
            .filter_map(|&d| {
                if russian {
                    ru.get(d as usize).copied()
                } else {
                    en.get(d as usize).copied()
                }
            })
            .collect::<Vec<_>>()
            .join(" / ")
    };

    if let Some((talents, _city, days)) = markers::domain_info(point_id) {
        let mut schedule = Vec::new();
        for day in days {
            let mut items: Vec<DomainDropItemDto> = day
                .items
                .iter()
                .map(|&id| {
                    let (name, icon, rarity) = udata
                        .materials
                        .get(&id)
                        .or_else(|| live.materials.get(&id))
                        .map(|m| (m.name.get(russian).to_owned(), m.icon.clone(), m.rarity.max(1)))
                        .unwrap_or_else(|| {
                            let (n, i) = resolve_item_name_and_icon(id, udata, &live, russian);
                            (n, i, 3)
                        });
                    DomainDropItemDto {
                        id,
                        name,
                        icon,
                        rarity,
                        qty: 0,
                    }
                })
                .collect();
            items.sort_by_key(|it| (std::cmp::Reverse(it.rarity), it.id));
            let is_today = day.days.contains(&today);
            schedule.push(DomainScheduleRowDto {
                name: if russian && !day.ru.is_empty() {
                    day.ru
                } else {
                    day.en
                },
                days_label: fmt_days(&day.days),
                is_today,
                items,
            });
        }
        return Some(DomainDetailsDto {
            kind: if talents { "talents" } else { "weapons" }.to_owned(),
            kind_label: if talents {
                if russian { "Возвышение талантов" } else { "Talent Mastery" }
            } else if russian {
                "Возвышение оружия"
            } else {
                "Weapon Forgery"
            }
            .to_owned(),
            title: if talents {
                if russian { "Подземелье талантов" } else { "Domain of Mastery" }
            } else if russian {
                "Подземелье оружия"
            } else {
                "Domain of Forgery"
            }
            .to_owned(),
            boss: String::new(),
            today,
            schedule,
            sets: Vec::new(),
            drops: Vec::new(),
        });
    }

    if let Some(sets) = markers::artifact_domain(point_id) {
        let out_sets = sets
            .iter()
            .map(|s| DomainArtifactSetDto {
                id: s.id,
                name: if russian && !s.ru.is_empty() {
                    s.ru.clone()
                } else {
                    s.en.clone()
                },
                icon: s.icon.clone(),
            })
            .collect();
        return Some(DomainDetailsDto {
            kind: "artifacts".to_owned(),
            kind_label: if russian { "Подземелье артефактов" } else { "Domain of Blessing" }.to_owned(),
            title: if russian { "Подземелье артефактов" } else { "Domain of Blessing" }.to_owned(),
            boss: String::new(),
            today,
            schedule: Vec::new(),
            sets: out_sets,
            drops: Vec::new(),
        });
    }

    if let Some(story) = markers::story_domain(point_id) {
        let is_trounce = story.kind == "trounce";
        let title = if russian && !story.ru.is_empty() {
            story.ru.clone()
        } else {
            story.en.clone()
        };
        let src = if is_trounce { &story.drops } else { &story.rewards };
        let drops = src
            .iter()
            .map(|r| DomainDropItemDto {
                id: r.id,
                name: if russian && !r.ru.is_empty() {
                    r.ru.clone()
                } else {
                    r.en.clone()
                },
                icon: r.icon.clone(),
                rarity: r.rank.max(1),
                qty: r.qty,
            })
            .collect();
        return Some(DomainDetailsDto {
            kind: if is_trounce { "trounce" } else { "once" }.to_owned(),
            kind_label: if is_trounce {
                if russian { "Подземелье наказания" } else { "Trounce Domain" }
            } else if russian {
                "Испытание / исследование"
            } else {
                "Exploration / Trial"
            }
            .to_owned(),
            title,
            boss: story.boss.clone(),
            today,
            schedule: Vec::new(),
            sets: Vec::new(),
            drops,
        });
    }

    None
}

#[tauri::command]
fn get_map_points(
    backend: tauri::State<'_, Arc<Backend>>,
    map_id: u32,
    label_ids: Vec<u32>,
    floor_mode: String,
) -> Vec<MapPointDto> {
    let state = backend.state_rx.borrow().clone();
    let uid = state.profile.as_ref().map(|p| p.uid);
    let mdata = markers::data();
    let now = now_unix_secs();
    let mut store = backend.marker_store.lock().unwrap();
    store.use_account(uid);
    let chest_idx = ChestIndex::from_snapshot(&state.chests);

    let mut out = Vec::new();
    for lid in label_ids {
        let is_tp = mdata.group_of(lid) == 1;
        let (can_mark, refresh) = mdata
            .label(lid)
            .map_or((false, 0), |l| (!is_tp && l.can_be_marked(), l.refresh));
        for pt in mdata.points_of(lid) {
            if u32::from(pt.map) != map_id {
                continue;
            }
            match floor_mode.as_str() {
                "surface" if pt.floor != 0 => continue,
                "underground" if pt.floor == 0 => continue,
                other => {
                    if let Some(fid_s) = other.strip_prefix("floor:")
                        && let Ok(fid) = fid_s.parse::<u16>()
                        && pt.floor != fid
                    {
                        continue;
                    }
                }
            }
            let status = if is_tp {
                1
            } else {
                chest_idx.classify(pt, &state.chests, &store, refresh, now)
            };
            out.push(MapPointDto {
                id: pt.id,
                label: pt.label,
                x: pt.x,
                y: pt.y,
                floor: pt.floor,
                collected: !is_tp && status == 2,
                status,
                can_mark,
                refresh,
            });
        }
    }
    out
}

#[tauri::command]
fn toggle_map_mark(backend: tauri::State<'_, Arc<Backend>>, point_id: u32) -> bool {
    let uid = backend
        .state_rx
        .borrow()
        .profile
        .as_ref()
        .map(|p| p.uid);
    let now = now_unix_secs();
    let mut store = backend.marker_store.lock().unwrap();
    store.use_account(uid);
    store.toggle(point_id, now);
    let is_now = store.is_collected(point_id);
    store.save();
    is_now
}

#[tauri::command]
fn build_map_route(
    backend: tauri::State<'_, Arc<Backend>>,
    map_id: u32,
    label_ids: Vec<u32>,
    hide_collected: bool,
    use_teleports: bool,
    include_underground: bool,
) -> MapRouteDto {
    let state = backend.state_rx.borrow().clone();
    let uid = state.profile.as_ref().map(|p| p.uid);
    let mdata = markers::data();
    let now = now_unix_secs();

    let mut stops: Vec<crate::route::Spot> = Vec::new();
    let mut seen_ids: HashSet<u32> = HashSet::new();
    {
        let mut store = backend.marker_store.lock().unwrap();
        store.use_account(uid);
        for lid in &label_ids {
            let refresh = mdata.label(*lid).map_or(0, |l| l.refresh);
            for pt in mdata.points_of(*lid) {
                if u32::from(pt.map) != map_id {
                    continue;
                }
                if !include_underground && pt.floor != 0 {
                    continue;
                }
                if hide_collected
                    && matches!(store.state(pt.id, refresh, now), markers::State::Done { .. })
                {
                    continue;
                }
                if seen_ids.insert(pt.id) {
                    stops.push(crate::route::Spot {
                        id: pt.id,
                        label: pt.label,
                        at: [pt.x, pt.y],
                        floor: pt.floor,
                    });
                }
            }
        }
    }

    let truncated = stops.len() > crate::route::MAX_STOPS;
    if truncated {
        stops.truncate(crate::route::MAX_STOPS);
    }

    let mut waypoints: Vec<crate::route::Spot> = Vec::new();
    if use_teleports {
        for tp_label in [2u32, 3u32, 154u32] {
            for pt in mdata.points_of(tp_label) {
                if u32::from(pt.map) != map_id {
                    continue;
                }
                if !include_underground && pt.floor != 0 {
                    continue;
                }
                waypoints.push(crate::route::Spot {
                    id: pt.id,
                    label: pt.label,
                    at: [pt.x, pt.y],
                    floor: pt.floor,
                });
            }
        }
    }

    let start = state.player.and_then(|p| {
        (p.map == map_id).then_some(crate::route::Spot {
            id: 0,
            label: 0,
            at: p.at,
            floor: p.floor as u16,
        })
    });

    let built = crate::route::plan(
        &stops,
        &crate::route::Params {
            waypoints: &waypoints,
            start,
        },
        std::time::Duration::from_millis(240),
    );

    let to_dto = |s: crate::route::Spot| MapRouteSpotDto {
        id: s.id,
        label: s.label,
        x: s.at[0],
        y: s.at[1],
        floor: s.floor,
    };

    let total_stops = built.stops();
    MapRouteDto {
        stages: built
            .stages
            .into_iter()
            .map(|st| MapRouteStageDto {
                teleport: st.teleport.map(to_dto),
                stops: st.stops.into_iter().map(to_dto).collect(),
                seconds: st.seconds,
                metres: st.metres,
            })
            .collect(),
        total_seconds: built.seconds,
        total_metres: built.metres,
        total_stops,
        truncated,
    }
}

#[tauri::command]
fn toggle_capture(backend: tauri::State<'_, Arc<Backend>>) {
    let capturing = backend.state_rx.borrow().capturing;
    let msg = if capturing {
        Message::StopCapture
    } else {
        Message::StartCapture
    };
    let _ = backend.ui_tx.send(msg);
}

#[tauri::command]
fn select_profile(backend: tauri::State<'_, Arc<Backend>>, uid: u32) {
    {
        let mut s = backend.settings.lock().unwrap();
        s.active_profile = Some(uid);
        save_settings_disk(&s);
    }
    let _ = backend.ui_tx.send(Message::SelectProfile(Some(uid)));
}

#[tauri::command]
fn delete_profile(backend: tauri::State<'_, Arc<Backend>>, uid: u32) {
    let _ = backend.ui_tx.send(Message::DeleteProfile(uid));
}

#[tauri::command]
fn launch_game(backend: tauri::State<'_, Arc<Backend>>, force_close: bool) -> LaunchCheckDto {
    let (hoyo_dir, hide_launcher) = {
        let s = backend.settings.lock().unwrap();
        (s.hoyoplay_dir.clone(), s.hide_launcher)
    };
    let Some(dir) = game_launch::hoyoplay_dir(&hoyo_dir) else {
        return LaunchCheckDto {
            running: Vec::new(),
            launched: false,
            error: Some("HoYoPlay folder not found. Set it in Settings → Capture.".to_owned()),
        };
    };
    let running = game_launch::find_running(&dir);
    if !running.is_empty() && !force_close {
        return LaunchCheckDto {
            running: running
                .into_iter()
                .map(|p| ProcessDto {
                    pid: p.pid,
                    name: p.name,
                })
                .collect(),
            launched: false,
            error: None,
        };
    }
    game_launch::run(dir, backend.launch_status.clone(), hide_launcher);
    LaunchCheckDto {
        running: Vec::new(),
        launched: true,
        error: None,
    }
}

#[tauri::command]
async fn export_good_json(
    backend: tauri::State<'_, Arc<Backend>>,
    save_file: bool,
) -> Result<String, String> {
    let export_settings = backend.settings.lock().unwrap().export_settings.clone();
    let (tx, rx) = oneshot::channel();
    backend
        .ui_tx
        .send(Message::ExportGenshinOptimizer(export_settings, tx))
        .map_err(|e| e.to_string())?;
    let json = rx
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    if save_file {
        let uid_tag = backend
            .state_rx
            .borrow()
            .profile
            .as_ref()
            .map(|p| format!("{}_", p.uid))
            .unwrap_or_default();
        let default_name = format!(
            "genshin_export_{}{}.json",
            uid_tag,
            Local::now().format("%Y-%m-%d_%H-%M")
        );
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .set_file_name(&default_name)
            .save_file()
        {
            std::fs::write(&path, &json).map_err(|e| e.to_string())?;
            return Ok(path.display().to_string());
        }
        return Ok(String::new());
    }
    Ok(json)
}

#[derive(Serialize)]
struct ActiveBannerDto {
    id: u64,
    title: String,
    banner: String,
    start: i64,
    end: i64,
}

#[derive(Serialize)]
struct WishesPayload {
    uid: Option<u32>,
    wish_url_ready: bool,
    total_pulls: u32,
    active_banners: Vec<ActiveBannerDto>,
    banners: Vec<crate::wish_store::BannerStatsDto>,
}

#[tauri::command]
fn get_wishes_data(backend: tauri::State<'_, Arc<Backend>>) -> WishesPayload {
    let russian = is_russian(&backend);
    let uid = backend
        .state_rx
        .borrow()
        .profile
        .as_ref()
        .map(|p| p.uid)
        .or_else(|| backend.settings.lock().ok().and_then(|s| s.active_profile));
    let wish_url_ready = backend.wish_rx.borrow().is_some();

    let now_ts = chrono::Utc::now().timestamp();
    let active_banners: Vec<ActiveBannerDto> = events::all(now_ts)
        .into_iter()
        .filter(|e| e.kind == events::Kind::Banner && e.start <= now_ts && e.end > now_ts)
        .map(|e| ActiveBannerDto {
            id: e.id,
            title: e.title(russian).to_owned(),
            banner: e.banner.clone(),
            start: e.start,
            end: e.end,
        })
        .collect();

    let arch = uid.map(crate::wish_store::load_archive).unwrap_or_default();
    let udata = upgrade_store::data();
    let live = live_data::current();

    // Build fast normalized-name -> (id, localized_name, icon) lookup for StarDB/UIGF & Paimon.moe records.
    let mut name_map: HashMap<String, (u32, String, String)> = HashMap::new();
    let norm = crate::wish_store::normalize_item_key;
    for (&id, a) in &udata.avatars {
        let loc = a.name.get(russian).to_owned();
        if !a.name.en.is_empty() {
            name_map.entry(norm(&a.name.en)).or_insert((id, loc.clone(), a.icon.clone()));
        }
        if !a.name.ru.is_empty() {
            name_map.entry(norm(&a.name.ru)).or_insert((id, loc, a.icon.clone()));
        }
    }
    for (&id, w) in &udata.weapons {
        let loc = w.name.get(russian).to_owned();
        if !w.name.en.is_empty() {
            name_map.entry(norm(&w.name.en)).or_insert((id, loc.clone(), w.icon.clone()));
        }
        if !w.name.ru.is_empty() {
            name_map.entry(norm(&w.name.ru)).or_insert((id, loc, w.icon.clone()));
        }
    }
    for c in &live.characters {
        let loc = c.name.get(russian).to_owned();
        if !c.name.en.is_empty() {
            name_map.entry(norm(&c.name.en)).or_insert((c.id, loc.clone(), c.icon.clone()));
        }
        if !c.name.ru.is_empty() {
            name_map.entry(norm(&c.name.ru)).or_insert((c.id, loc, c.icon.clone()));
        }
    }
    for w in &live.weapons {
        let loc = w.name.get(russian).to_owned();
        if !w.name.en.is_empty() {
            name_map.entry(norm(&w.name.en)).or_insert((w.id, loc.clone(), w.icon.clone()));
        }
        if !w.name.ru.is_empty() {
            name_map.entry(norm(&w.name.ru)).or_insert((w.id, loc, w.icon.clone()));
        }
    }

    let resolve_item = |item_id: u32, raw_name: &str| -> (u32, String, String) {
        if item_id > 0 {
            if let Some(a) = udata.avatars.get(&item_id) {
                return (item_id, a.name.get(russian).to_owned(), a.icon.clone());
            }
            if let Some(w) = udata.weapons.get(&item_id) {
                return (item_id, w.name.get(russian).to_owned(), w.icon.clone());
            }
            if let Some(c) = live.character(item_id) {
                return (item_id, c.name.get(russian).to_owned(), c.icon.clone());
            }
            if let Some(w) = live.weapons.iter().find(|w| w.id == item_id) {
                return (item_id, w.name.get(russian).to_owned(), w.icon.clone());
            }
        }
        if let Some(hit) = name_map.get(&norm(raw_name)) {
            return hit.clone();
        }
        (item_id, raw_name.to_owned(), String::new())
    };

    let bucket_specs = [
        ("301", if russian { "Ивентовый персонаж" } else { "Character Event" }),
        ("302", if russian { "Оружейный баннер" } else { "Weapon Event" }),
        ("200", if russian { "Стандартный баннер" } else { "Standard" }),
        ("500", if russian { "Молитва хроник" } else { "Chronicled Wish" }),
    ];

    let mut banners = Vec::new();
    for (bk, title) in bucket_specs {
        let recs: Vec<&crate::wish_store::WishRecord> = arch
            .list
            .iter()
            .filter(|r| r.bucket() == bk)
            .collect();
        banners.push(crate::wish_store::build_banner_stats(
            bk,
            title,
            &recs,
            &resolve_item,
        ));
    }

    WishesPayload {
        uid,
        wish_url_ready,
        total_pulls: arch.list.len() as u32,
        active_banners,
        banners,
    }
}

#[tauri::command]
async fn fetch_wishes_from_game(
    app: tauri::AppHandle,
    backend: tauri::State<'_, Arc<Backend>>,
) -> Result<usize, String> {
    let url = backend
        .wish_rx
        .borrow()
        .clone()
        .ok_or_else(|| "URL молитв не найден — откройте «Историю молитв» в игре".to_owned())?;
    let active_uid = backend
        .state_rx
        .borrow()
        .profile
        .as_ref()
        .map(|p| p.uid)
        .or_else(|| backend.settings.lock().ok().and_then(|s| s.active_profile));

    let existing_ids: HashSet<String> = active_uid
        .map(|u| {
            crate::wish_store::load_archive(u)
                .list
                .into_iter()
                .map(|r| r.id)
                .collect()
        })
        .unwrap_or_default();

    let app_p = app.clone();
    let (detected_uid, incoming) = crate::wish_store::fetch_from_url(&url, &existing_ids, move |banner, cnt| {
        let _ = app_p.emit("aaru://wish-progress", (banner.to_owned(), cnt));
    })
    .await?;

    let target_uid = detected_uid
        .or(active_uid)
        .ok_or_else(|| "Не удалось определить UID аккаунта".to_owned())?;
    let mut arch = crate::wish_store::load_archive(target_uid);
    let added = crate::wish_store::merge_records(&mut arch, incoming);
    crate::wish_store::save_archive(&arch)?;
    let _ = app.emit("aaru://updated", ());
    Ok(added)
}

#[tauri::command]
fn import_wishes_file(
    app: tauri::AppHandle,
    backend: tauri::State<'_, Arc<Backend>>,
) -> Result<usize, String> {
    let uid = backend
        .state_rx
        .borrow()
        .profile
        .as_ref()
        .map(|p| p.uid)
        .or_else(|| backend.settings.lock().ok().and_then(|s| s.active_profile))
        .ok_or_else(|| "Сначала выберите игровой аккаунт (UID)".to_owned())?;
    let Some(path) = rfd::FileDialog::new()
        .add_filter("UIGF / Wish JSON", &["json"])
        .pick_file()
    else {
        return Ok(0);
    };
    let raw = std::fs::read_to_string(&path).map_err(|e| format!("Ошибка чтения файла: {e}"))?;
    let udata = upgrade_store::data();
    let live = live_data::current();
    let norm = crate::wish_store::normalize_item_key;
    let mut item_lookup: HashMap<String, (u32, u8, String)> = HashMap::new();
    for (&id, a) in &udata.avatars {
        let canon = if !a.name.en.is_empty() { a.name.en.clone() } else { a.name.ru.clone() };
        if !a.name.en.is_empty() {
            item_lookup.entry(norm(&a.name.en)).or_insert((id, a.rarity as u8, canon.clone()));
        }
        if !a.name.ru.is_empty() {
            item_lookup.entry(norm(&a.name.ru)).or_insert((id, a.rarity as u8, canon));
        }
    }
    for (&id, w) in &udata.weapons {
        let canon = if !w.name.en.is_empty() { w.name.en.clone() } else { w.name.ru.clone() };
        if !w.name.en.is_empty() {
            item_lookup.entry(norm(&w.name.en)).or_insert((id, w.rarity as u8, canon.clone()));
        }
        if !w.name.ru.is_empty() {
            item_lookup.entry(norm(&w.name.ru)).or_insert((id, w.rarity as u8, canon));
        }
    }
    for c in &live.characters {
        let canon = if !c.name.en.is_empty() { c.name.en.clone() } else { c.name.ru.clone() };
        if !c.name.en.is_empty() {
            item_lookup.entry(norm(&c.name.en)).or_insert((c.id, c.rarity as u8, canon.clone()));
        }
        if !c.name.ru.is_empty() {
            item_lookup.entry(norm(&c.name.ru)).or_insert((c.id, c.rarity as u8, canon));
        }
    }
    for w in &live.weapons {
        let canon = if !w.name.en.is_empty() { w.name.en.clone() } else { w.name.ru.clone() };
        if !w.name.en.is_empty() {
            item_lookup.entry(norm(&w.name.en)).or_insert((w.id, w.rarity as u8, canon.clone()));
        }
        if !w.name.ru.is_empty() {
            item_lookup.entry(norm(&w.name.ru)).or_insert((w.id, w.rarity as u8, canon));
        }
    }
    let incoming = crate::wish_store::parse_import_json(&raw, uid, &|slug| {
        item_lookup.get(&norm(slug)).cloned()
    })?;
    let mut arch = crate::wish_store::load_archive(uid);
    let added = crate::wish_store::merge_records(&mut arch, incoming);
    crate::wish_store::save_archive(&arch)?;
    let _ = app.emit("aaru://updated", ());
    Ok(added)
}

#[tauri::command]
fn export_wishes_file(backend: tauri::State<'_, Arc<Backend>>) -> Result<String, String> {
    let uid = backend
        .state_rx
        .borrow()
        .profile
        .as_ref()
        .map(|p| p.uid)
        .or_else(|| backend.settings.lock().ok().and_then(|s| s.active_profile))
        .ok_or_else(|| "Сначала выберите игровой аккаунт (UID)".to_owned())?;
    let arch = crate::wish_store::load_archive(uid);
    if arch.list.is_empty() {
        return Err("История молитв пуста".to_owned());
    }
    let default_name = format!("aaru_wishes_{uid}_{}.json", Local::now().format("%Y-%m-%d"));
    let Some(path) = rfd::FileDialog::new()
        .add_filter("UIGF JSON", &["json"])
        .set_file_name(&default_name)
        .save_file()
    else {
        return Ok(String::new());
    };
    let json = crate::wish_store::export_uigf_v4(&arch)?;
    std::fs::write(&path, json).map_err(|e| format!("Ошибка записи файла: {e}"))?;
    Ok(path.display().to_string())
}

#[tauri::command]
fn get_wish_url(backend: tauri::State<'_, Arc<Backend>>) -> Option<String> {
    backend.wish_rx.borrow().clone()
}

#[tauri::command]
fn get_settings(backend: tauri::State<'_, Arc<Backend>>) -> TauriSettings {
    backend.settings.lock().unwrap().clone()
}

#[tauri::command]
fn save_settings(
    app: tauri::AppHandle,
    backend: tauri::State<'_, Arc<Backend>>,
    mut settings: TauriSettings,
) {
    settings.radar_metres = settings
        .radar_metres
        .clamp(crate::chest_watch::RADAR_LEAST, crate::chest_watch::RADAR_MOST);
    crate::chest_watch::set_radar(settings.radar_metres);
    if let Ok(mut rh) = backend.reload_handle.lock() {
        rh.set_filter(settings.tracing_level.get_filter());
    }
    let _ = backend.log_packets_tx.send(false);
    save_settings_disk(&settings);
    *backend.settings.lock().unwrap() = settings;
    let _ = app.emit("aaru://overlay-sync", ());
}

#[tauri::command]
fn set_language(backend: tauri::State<'_, Arc<Backend>>, lang: String) {
    let mut s = backend.settings.lock().unwrap();
    s.language = if lang == "en" {
        Language::En
    } else {
        Language::Ru
    };
    save_settings_disk(&s);
}

#[tauri::command]
fn set_sidebar_collapsed(backend: tauri::State<'_, Arc<Backend>>, collapsed: bool) {
    let mut s = backend.settings.lock().unwrap();
    s.sidebar_collapsed = collapsed;
    save_settings_disk(&s);
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("Invalid URL".to_owned());
    }
    open::that(url).map_err(|e| e.to_string())
}

#[tauri::command]
fn open_folder(kind: String) -> Result<(), String> {
    match kind.as_str() {
        "logs" => open_log_dir().map_err(|e| e.to_string()),
        "profiles" => {
            let dir = profiles::profiles_dir().map_err(|e| e.to_string())?;
            let _ = std::fs::create_dir_all(&dir);
            open::that(dir).map_err(|e| e.to_string())
        }
        "map_tiles" => {
            let dir = crate::storage_dir(APP_ID)
                .map(|d| d.join("map_tiles"))
                .ok_or_else(|| "map_tiles dir unavailable".to_owned())?;
            let _ = std::fs::create_dir_all(&dir);
            open::that(dir).map_err(|e| e.to_string())
        }
        _ => Ok(()),
    }
}

fn tile_grid_size(size: [f32; 2], level: u32) -> (u32, u32) {
    let span = 256.0_f32 * 2.0_f32.powi(level as i32);
    (
        (size[0] / span).ceil().max(1.0) as u32,
        (size[1] / span).ceil().max(1.0) as u32,
    )
}

fn tile_dl_snapshot(dl: &TileDownloadState) -> TileDownloadProgressDto {
    use std::sync::atomic::Ordering;
    TileDownloadProgressDto {
        running: dl.running.load(Ordering::Relaxed),
        paused: dl.paused.load(Ordering::Relaxed),
        total: dl.total.load(Ordering::Relaxed),
        done: dl.done.load(Ordering::Relaxed),
        had: dl.had.load(Ordering::Relaxed),
        failed: dl.failed.load(Ordering::Relaxed),
        bytes: dl.bytes.load(Ordering::Relaxed),
        label: dl.label.lock().map(|s| s.clone()).unwrap_or_default(),
    }
}

#[tauri::command]
fn get_tile_download_progress(
    backend: tauri::State<'_, Arc<Backend>>,
) -> TileDownloadProgressDto {
    tile_dl_snapshot(&backend.tile_dl)
}

#[tauri::command]
fn get_map_cache_info(backend: tauri::State<'_, Arc<Backend>>) -> MapCacheInfoDto {
    let russian = is_russian(&backend);
    let mdata = markers::data();
    let tiles_root = crate::storage_dir(APP_ID).map(|d| d.join("map_tiles"));
    let mut cache_bytes = 0u64;
    let mut regions = Vec::new();

    for m in &mdata.atlas.maps {
        let mut tiles_std = 0u32;
        let mut tiles_full = 0u32;
        for lvl in 0..=m.max_level {
            let (cols, rows) = tile_grid_size(m.size, lvl);
            let cnt = cols.saturating_mul(rows);
            tiles_full = tiles_full.saturating_add(cnt);
            if lvl >= 1 {
                tiles_std = tiles_std.saturating_add(cnt);
            }
        }
        let mut cached_tiles = 0u32;
        if let Some(ref root) = tiles_root {
            let dir = root.join(&m.version);
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    if let Ok(meta) = entry.metadata()
                        && meta.is_file()
                    {
                        cache_bytes = cache_bytes.saturating_add(meta.len());
                        if entry
                            .file_name()
                            .to_str()
                            .is_some_and(|n| n.ends_with(".webp"))
                        {
                            cached_tiles = cached_tiles.saturating_add(1);
                        }
                    }
                }
            }
        }
        regions.push(MapRegionCacheDto {
            id: m.id,
            name: m.name(russian).to_owned(),
            tiles_std,
            tiles_full,
            cached_tiles,
        });
    }

    MapCacheInfoDto {
        regions,
        cache_bytes,
        progress: tile_dl_snapshot(&backend.tile_dl),
    }
}

#[tauri::command]
fn cancel_map_tile_download(backend: tauri::State<'_, Arc<Backend>>) {
    backend
        .tile_dl
        .cancel
        .store(true, std::sync::atomic::Ordering::Relaxed);
}

#[tauri::command]
fn clear_map_tile_cache(backend: tauri::State<'_, Arc<Backend>>) -> Result<u64, String> {
    use std::sync::atomic::Ordering;
    if backend.tile_dl.running.load(Ordering::Relaxed) {
        return Err("Сначала отмените текущую загрузку карты".to_owned());
    }
    let dir = crate::storage_dir(APP_ID)
        .map(|d| d.join("map_tiles"))
        .ok_or_else(|| "Папка кэша недоступна".to_owned())?;
    if !dir.exists() {
        return Ok(0);
    }
    fn dir_bytes(p: &std::path::Path) -> u64 {
        let mut total = 0u64;
        if let Ok(entries) = std::fs::read_dir(p) {
            for e in entries.flatten() {
                let path = e.path();
                if path.is_dir() {
                    total = total.saturating_add(dir_bytes(&path));
                } else if let Ok(m) = e.metadata() {
                    total = total.saturating_add(m.len());
                }
            }
        }
        total
    }
    let freed = dir_bytes(&dir);
    std::fs::remove_dir_all(&dir).map_err(|e| format!("Не удалось очистить кэш: {e}"))?;
    let _ = std::fs::create_dir_all(&dir);
    Ok(freed)
}

#[tauri::command]
fn start_map_tile_download(
    app: tauri::AppHandle,
    backend: tauri::State<'_, Arc<Backend>>,
    map_ids: Vec<u32>,
    include_level0: bool,
    during_game: bool,
) -> Result<(), String> {
    use std::sync::atomic::Ordering;
    let dl = backend.tile_dl.clone();
    if dl.running.swap(true, Ordering::SeqCst) {
        return Err("Загрузка карты уже выполняется".to_owned());
    }

    let russian = is_russian(&backend);
    let mdata = markers::data();
    let mut jobs: Vec<(u32, String, u32, u32, u32)> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    let min_level = if include_level0 { 0 } else { 1 };

    for mid in &map_ids {
        let Some(m) = mdata.atlas.map(*mid) else {
            continue;
        };
        names.push(m.name(russian).to_owned());
        for lvl in min_level..=m.max_level {
            let (cols, rows) = tile_grid_size(m.size, lvl);
            for y in 0..rows {
                for x in 0..cols {
                    jobs.push((m.id, m.version.clone(), lvl, x, y));
                }
            }
        }
    }

    if jobs.is_empty() {
        dl.running.store(false, Ordering::SeqCst);
        return Err("Не выбрано ни одного региона для скачивания".to_owned());
    }

    let label = if names.len() <= 2 {
        names.join(", ")
    } else {
        format!("{} и ещё {}", names[0], names.len() - 1)
    };
    if let Ok(mut s) = dl.label.lock() {
        *s = label;
    }
    dl.cancel.store(false, Ordering::Relaxed);
    dl.paused.store(false, Ordering::Relaxed);
    dl.during_game.store(during_game, Ordering::Relaxed);
    dl.total.store(jobs.len() as u32, Ordering::Relaxed);
    dl.done.store(0, Ordering::Relaxed);
    dl.had.store(0, Ordering::Relaxed);
    dl.failed.store(0, Ordering::Relaxed);
    dl.bytes.store(0, Ordering::Relaxed);

    let _ = app.emit("aaru://tile-progress", tile_dl_snapshot(&dl));

    let client = backend.icon_client.clone();
    let tiles_root = crate::storage_dir(APP_ID).map(|d| d.join("map_tiles"));

    backend.rt.spawn(async move {
        let sem = Arc::new(tokio::sync::Semaphore::new(6));
        let mut last_emit = std::time::Instant::now();
        let mut handles = Vec::new();

        for (map_id, version, level, x, y) in jobs {
            if dl.cancel.load(Ordering::Relaxed) {
                break;
            }
            // Pause only while the game itself (GenshinImpact.exe / YuanShen.exe) is running,
            // never because of HoYoPlay launcher.
            if !dl.during_game.load(Ordering::Relaxed) && game_launch::game_running() {
                dl.paused.store(true, Ordering::Relaxed);
                let _ = app.emit("aaru://tile-progress", tile_dl_snapshot(&dl));
                while !dl.cancel.load(Ordering::Relaxed)
                    && !dl.during_game.load(Ordering::Relaxed)
                    && game_launch::game_running()
                {
                    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                }
                dl.paused.store(false, Ordering::Relaxed);
                let _ = app.emit("aaru://tile-progress", tile_dl_snapshot(&dl));
                if dl.cancel.load(Ordering::Relaxed) {
                    break;
                }
            }

            let Ok(permit) = sem.clone().acquire_owned().await else {
                break;
            };
            let client = client.clone();
            let dl_c = dl.clone();
            let root = tiles_root.clone();
            handles.push(tokio::spawn(async move {
                let _permit = permit;
                if dl_c.cancel.load(Ordering::Relaxed) {
                    return;
                }
                let suffix = if level == 0 {
                    "P0".to_owned()
                } else {
                    format!("N{level}")
                };
                let filename = format!("{x}_{y}_{suffix}.webp");
                let path = root.map(|r| r.join(&version).join(&filename));
                if let Some(ref p) = path
                    && tokio::fs::metadata(p)
                        .await
                        .is_ok_and(|m| m.len() > 0)
                {
                    dl_c.had.fetch_add(1, Ordering::Relaxed);
                    dl_c.done.fetch_add(1, Ordering::Relaxed);
                    return;
                }
                let url = format!(
                    "https://act-webstatic.mihoyo.com/ys-map-op/map/{map_id}/{version}/{filename}"
                );
                match client.get(&url).send().await {
                    Ok(resp) if resp.status().is_success() => {
                        if let Ok(bytes) = resp.bytes().await {
                            let len = bytes.len() as u64;
                            if let Some(ref p) = path {
                                if let Some(parent) = p.parent() {
                                    let _ = tokio::fs::create_dir_all(parent).await;
                                }
                                let tmp = p.with_extension("webp.tmp");
                                if tokio::fs::write(&tmp, &bytes).await.is_ok() {
                                    let _ = tokio::fs::rename(&tmp, p).await;
                                }
                            }
                            dl_c.bytes.fetch_add(len, Ordering::Relaxed);
                        } else {
                            dl_c.failed.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                    _ => {
                        // 404 (empty ocean tile outside landmass) or transient network error
                        dl_c.failed.fetch_add(1, Ordering::Relaxed);
                    }
                }
                dl_c.done.fetch_add(1, Ordering::Relaxed);
            }));

            if last_emit.elapsed() >= std::time::Duration::from_millis(220) {
                last_emit = std::time::Instant::now();
                let _ = app.emit("aaru://tile-progress", tile_dl_snapshot(&dl));
            }
        }

        for h in handles {
            let _ = h.await;
        }
        dl.paused.store(false, Ordering::Relaxed);
        dl.running.store(false, Ordering::SeqCst);
        let _ = app.emit("aaru://tile-progress", tile_dl_snapshot(&dl));
    });

    Ok(())
}

#[tauri::command]
fn set_probe_enabled(enabled: bool) {
    probe::set_enabled(enabled);
}

#[tauri::command]
fn export_backup_zip() -> Result<String, String> {
    let default_name = format!("aaru_backup_{}.zip", Local::now().format("%Y-%m-%d"));
    let Some(path) = rfd::FileDialog::new()
        .add_filter("ZIP", &["zip"])
        .set_file_name(&default_name)
        .save_file()
    else {
        return Ok(String::new());
    };
    let roots = backup::Roots::current().map_err(|e| e.to_string())?;
    let pick = backup::Choice {
        sections: backup::Section::ALL.into_iter().collect(),
        accounts: roots.accounts().into_iter().collect(),
    };
    backup::export(&roots, &pick, None, &path).map_err(|e| e.to_string())?;
    Ok(path.display().to_string())
}

fn strip_game_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("\\n", "\n")
}

#[tauri::command]
fn preview_weapon_stats(
    backend: tauri::State<'_, Arc<Backend>>,
    id: u32,
    level: u32,
    ascension: u32,
) -> Option<WeaponStatsPreviewDto> {
    let russian = is_russian(&backend);
    let data = upgrade_store::data();
    let w = data.weapons.get(&id)?;
    let (atk, sub) = data.weapon_stats(w, level.clamp(1, 90), ascension.min(6));
    let sub_stat = (!w.sub_prop.is_empty() && sub > 0.0)
        .then(|| format_art_prop(&w.sub_prop, sub, russian));
    Some(WeaponStatsPreviewDto {
        attack: atk.round() as u32,
        sub_stat,
    })
}

#[tauri::command]
async fn get_weapon_passive(
    backend: tauri::State<'_, Arc<Backend>>,
    id: u32,
    refinement: u32,
) -> Result<WeaponPassiveDto, String> {
    let russian = is_russian(&backend);
    let lang = if russian { "ru" } else { "en" };
    let cache_key = format!("{id}_{lang}");
    let ref_idx = refinement.clamp(1, 5).saturating_sub(1) as usize;

    // 1. Lazy-load disk gzip cache into RAM on first access.
    {
        let mut guard = backend.weapon_passives.lock().unwrap();
        let map = guard.get_or_insert_with(load_weapon_passives_disk);
        if let Some(entry) = map.get(&cache_key) {
            let desc = entry
                .upgrades
                .get(ref_idx)
                .or_else(|| entry.upgrades.first())
                .cloned()
                .unwrap_or_default();
            return Ok(WeaponPassiveDto {
                name: entry.name.clone(),
                description: desc,
                upgrades: entry.upgrades.clone(),
            });
        }
    }

    let mut fetched: Option<CachedWeaponPassive> = None;

    // 2. Check live_data / lunaris.moe (upcoming weapons).
    let live = live_data::current();
    if let Some(w) = live.weapons.iter().find(|w| w.id == id) {
        let ver = if !live.version.is_empty() {
            live.version.as_str()
        } else {
            live.live_version.as_str()
        };
        if !ver.is_empty() {
            let url = format!("https://api.lunaris.moe/data/{ver}/{lang}/weapon/{id}.json");
            if let Ok(resp) = backend.icon_client.get(&url).send().await
                && let Ok(val) = resp.json::<serde_json::Value>().await
                && let Some(refs) = val.pointer("/passive/refinements").and_then(|v| v.as_object())
            {
                let pname = val
                    .pointer("/passive/name")
                    .and_then(|v| v.as_str())
                    .unwrap_or_else(|| w.passive.name.get(russian))
                    .to_owned();
                let mut upgrades = Vec::with_capacity(5);
                for r in 1u32..=5 {
                    if let Some(raw) = refs
                        .get(&r.to_string())
                        .and_then(|o| o.get("description"))
                        .and_then(|v| v.as_str())
                    {
                        upgrades.push(strip_game_tags(raw));
                    }
                }
                if !upgrades.is_empty() {
                    fetched = Some(CachedWeaponPassive {
                        name: pname,
                        upgrades,
                    });
                }
            }
        }
        if fetched.is_none() {
            let name = w.passive.name.get(russian).to_owned();
            let desc = strip_game_tags(w.passive.description.get(russian));
            if !name.is_empty() || !desc.is_empty() {
                fetched = Some(CachedWeaponPassive {
                    name,
                    upgrades: vec![desc],
                });
            }
        }
    }

    // 3. Fetch all R1..R5 in ONE request from gi.yatta.moe for released weapons.
    if fetched.is_none() {
        let url = format!("https://gi.yatta.moe/api/v2/{lang}/weapon/{id}");
        if let Ok(resp) = backend.icon_client.get(&url).send().await
            && let Ok(val) = resp.json::<serde_json::Value>().await
            && let Some(affix_map) = val.pointer("/data/affix").and_then(|v| v.as_object())
            && let Some(affix) = affix_map.values().next()
        {
            let name = affix
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_owned();
            let mut upgrades = Vec::with_capacity(5);
            for i in 0..5 {
                if let Some(raw) = affix
                    .pointer(&format!("/upgrade/{i}"))
                    .and_then(|v| v.as_str())
                {
                    upgrades.push(strip_game_tags(raw));
                }
            }
            if !name.is_empty() || !upgrades.is_empty() {
                fetched = Some(CachedWeaponPassive { name, upgrades });
            }
        }
    }

    let entry = fetched.unwrap_or_default();
    if !entry.name.is_empty() || !entry.upgrades.is_empty() {
        let mut guard = backend.weapon_passives.lock().unwrap();
        let map = guard.get_or_insert_with(load_weapon_passives_disk);
        map.insert(cache_key, entry.clone());
        save_weapon_passives_disk(map);
    }

    let desc = entry
        .upgrades
        .get(ref_idx)
        .or_else(|| entry.upgrades.first())
        .cloned()
        .unwrap_or_default();
    Ok(WeaponPassiveDto {
        name: entry.name,
        description: desc,
        upgrades: entry.upgrades,
    })
}

#[tauri::command]
fn autostart_status() -> bool {
    autostart::is_enabled()
}

// ---------------------------------------------------------------------------
// HoYoLAB Auth & Real-Time Notes Commands

#[tauri::command]
async fn open_hoyolab_login(
    app: tauri::AppHandle,
    backend: tauri::State<'_, Arc<Backend>>,
    uid: Option<u32>,
    open_checkin: Option<bool>,
) -> Result<(), String> {
    let target_uid = uid
        .or_else(|| backend.state_rx.borrow().profile.as_ref().map(|p| p.uid))
        .or_else(|| backend.settings.lock().ok().and_then(|s| s.active_profile))
        .ok_or_else(|| "Сначала выберите игровой аккаунт (UID)".to_owned())?;
    let keep_open = open_checkin.unwrap_or(false);
    let russian = is_russian(&backend);
    let lang = if russian { "ru-ru" } else { "en-us" };
    let login_url_str = if keep_open {
        format!(
            "https://act.hoyolab.com/ys/event/signin-sea-v3/index.html?act_id=e202102251931481&lang={lang}"
        )
    } else {
        "https://www.hoyolab.com/home".to_owned()
    };
    let url: tauri::Url = login_url_str.parse().map_err(|e| format!("{e}"))?;

    if let Some(existing) = app.get_webview_window("hoyolab-login") {
        let _ = existing.navigate(url);
        let _ = existing.show();
        let _ = existing.unminimize();
        let _ = existing.set_focus();
        return Ok(());
    }

    let mut builder = tauri::WebviewWindowBuilder::new(
        &app,
        "hoyolab-login",
        tauri::WebviewUrl::External(url),
    )
    .title(if keep_open {
        "HoYoLAB · Ежедневные отметки"
    } else {
        "Вход в HoYoLAB"
    })
    .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/128.0.0.0 Safari/537.36")
    .background_color(tauri::window::Color(15, 16, 22, 255))
    .inner_size(1020.0, 760.0)
    .center()
    .resizable(true);
    if let Some(dir) = crate::storage_dir(APP_ID).map(|d| d.join("hoyolab_webview")) {
        builder = builder.data_directory(dir);
    }
    let win = builder
        .build()
        .map_err(|e| format!("Не удалось открыть окно входа: {e}"))?;

    let expected_nick = profiles::list()
        .into_iter()
        .find(|p| p.uid == target_uid)
        .and_then(|p| p.nickname)
        .or_else(|| {
            backend
                .state_rx
                .borrow()
                .profile
                .as_ref()
                .filter(|p| p.uid == target_uid)
                .and_then(|p| p.nickname.clone())
        });
    let app_h = app.clone();
    let rt = backend.rt.clone();
    rt.spawn(async move {
        let primary_url: tauri::Url = "https://www.hoyolab.com/".parse().unwrap();
        let mut last_rejected_token = String::new();
        // Give WebView2 time to render the page before polling cookies so the UI thread stays responsive.
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;

        loop {
            tokio::time::sleep(std::time::Duration::from_millis(2500)).await;
            let Some(w) = app_h.get_webview_window("hoyolab-login") else {
                if crate::hoyolab::has_auth(target_uid) {
                    let _ = crate::hoyolab::refresh_uid(target_uid, russian).await;
                    let _ = app_h.emit("aaru://updated", ());
                }
                break;
            };
            let mut auth = crate::hoyolab::HoYoAuth::default();
            if let Ok(cookies) = w.cookies_for_url(primary_url.clone()) {
                for c in cookies {
                    match c.name() {
                        "ltuid_v2" | "ltuid" | "account_id_v2" if auth.ltuid_v2.is_empty() => {
                            auth.ltuid_v2 = c.value().to_owned();
                        }
                        "ltoken_v2" | "ltoken" if auth.ltoken_v2.is_empty() => {
                            auth.ltoken_v2 = c.value().to_owned();
                        }
                        "ltmid_v2" | "account_mid_v2" if auth.ltmid_v2.is_empty() => {
                            auth.ltmid_v2 = c.value().to_owned();
                        }
                        "cookie_token_v2" | "cookie_token" if auth.cookie_token_v2.is_empty() => {
                            auth.cookie_token_v2 = c.value().to_owned();
                        }
                        _ => {}
                    }
                }
            }
            if !auth.ltuid_v2.is_empty() && !auth.ltoken_v2.is_empty() {
                if auth.ltoken_v2 == last_rejected_token {
                    continue;
                }
                match crate::hoyolab::verify_binding(&auth, target_uid, expected_nick.as_deref()).await {
                    Ok(_) => {
                        crate::hoyolab::set_auth(target_uid, auth);
                        let _ = crate::hoyolab::refresh_uid(target_uid, russian).await;
                        let _ = app_h.emit("aaru://updated", ());
                        let _ = app_h.emit("aaru://toast", ("Вход в HoYoLAB подтверждён!", "ok"));
                        if !keep_open {
                            let _ = w.close();
                            break;
                        }
                    }
                    Err(msg) => {
                        last_rejected_token = auth.ltoken_v2.clone();
                        let _ = app_h.emit("aaru://toast", (msg, "bad"));
                    }
                }
            }
        }
    });
    let _ = win.set_focus();
    Ok(())
}

#[tauri::command]
async fn save_hoyolab_cookies(
    app: tauri::AppHandle,
    backend: tauri::State<'_, Arc<Backend>>,
    uid: u32,
    raw_cookie: String,
) -> Result<crate::hoyolab::HoYoSnapshot, String> {
    let auth = crate::hoyolab::HoYoAuth::from_raw_cookie(&raw_cookie);
    if !auth.is_valid() {
        return Err("Не найдены ltuid_v2 и ltoken_v2 в строке cookie".to_owned());
    }
    let expected_nick = profiles::list()
        .into_iter()
        .find(|p| p.uid == uid)
        .and_then(|p| p.nickname);
    crate::hoyolab::verify_binding(&auth, uid, expected_nick.as_deref()).await?;
    let russian = is_russian(&backend);
    crate::hoyolab::set_auth(uid, auth);
    let snap = crate::hoyolab::refresh_uid(uid, russian).await;
    let _ = app.emit("aaru://updated", ());
    Ok(snap)
}

#[tauri::command]
fn set_auto_checkin(
    app: tauri::AppHandle,
    backend: tauri::State<'_, Arc<Backend>>,
    enabled: bool,
) {
    if let Ok(mut s) = backend.settings.lock() {
        s.auto_checkin = enabled;
        save_settings_disk(&s);
    }
    let _ = app.emit("aaru://updated", ());
}

#[tauri::command]
fn logout_hoyolab(app: tauri::AppHandle, uid: u32) {
    crate::hoyolab::remove_auth(uid);
    let _ = app.emit("aaru://updated", ());
}

#[tauri::command]
async fn refresh_hoyolab(
    app: tauri::AppHandle,
    backend: tauri::State<'_, Arc<Backend>>,
    uid: Option<u32>,
) -> Result<crate::hoyolab::HoYoSnapshot, String> {
    let target_uid = uid
        .or_else(|| backend.state_rx.borrow().profile.as_ref().map(|p| p.uid))
        .or_else(|| backend.settings.lock().ok().and_then(|s| s.active_profile));
    let Some(u) = target_uid else {
        return Ok(crate::hoyolab::HoYoSnapshot {
            status: "not_linked".to_owned(),
            ..Default::default()
        });
    };
    let russian = is_russian(&backend);
    let snap = crate::hoyolab::refresh_uid(u, russian).await;
    let _ = app.emit("aaru://updated", ());
    Ok(snap)
}

#[tauri::command]
async fn hoyolab_checkin(
    app: tauri::AppHandle,
    backend: tauri::State<'_, Arc<Backend>>,
    uid: Option<u32>,
) -> Result<String, String> {
    let target_uid = uid
        .or_else(|| backend.state_rx.borrow().profile.as_ref().map(|p| p.uid))
        .or_else(|| backend.settings.lock().ok().and_then(|s| s.active_profile))
        .ok_or_else(|| "Не выбран игровой аккаунт".to_owned())?;
    let russian = is_russian(&backend);
    let res = crate::hoyolab::perform_checkin(target_uid, russian).await?;
    let _ = app.emit("aaru://updated", ());
    Ok(res)
}

#[tauri::command]
fn set_autostart(enabled: bool) -> Result<(), String> {
    autostart::set_enabled(enabled).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_update_status(backend: tauri::State<'_, Arc<Backend>>) -> crate::update::UpdateSnapshot {
    backend.updater.snapshot()
}

#[tauri::command]
async fn check_for_updates(
    app: tauri::AppHandle,
    backend: tauri::State<'_, Arc<Backend>>,
) -> Result<crate::update::UpdateSnapshot, String> {
    let mgr = backend.updater.clone();
    let emit_app = app.clone();
    let rt = backend.rt.clone();
    rt.spawn(async move {
        mgr.check_now(&|| {
            let _ = emit_app.emit("aaru://updated", ());
        })
        .await
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn install_update(
    app: tauri::AppHandle,
    backend: tauri::State<'_, Arc<Backend>>,
) -> crate::update::UpdateSnapshot {
    let mgr = backend.updater.clone();
    let emit_app = app.clone();
    backend.rt.spawn(async move {
        let done = mgr
            .download_and_install(&|| {
                let _ = emit_app.emit("aaru://updated", ());
            })
            .await;
        if done.status == "ready" {
            let ver = done.latest_version.unwrap_or_default();
            let _ = emit_app.emit(
                "aaru://toast",
                (
                    format!("Обновление Aaru v{ver} установлено — перезапустите приложение"),
                    "ok",
                ),
            );
        } else if let Some(err) = done.error {
            let _ = emit_app.emit("aaru://toast", (err, "bad"));
        }
    });
    backend.updater.snapshot()
}

#[tauri::command]
fn restart_for_update(
    app: tauri::AppHandle,
    backend: tauri::State<'_, Arc<Backend>>,
) -> Result<(), String> {
    crate::update::spawn_restarted_exe().map_err(|e| format!("{e:#}"))?;
    backend
        .quitting
        .store(true, std::sync::atomic::Ordering::SeqCst);
    app.exit(0);
    Ok(())
}

#[tauri::command]
fn quit_app(app: tauri::AppHandle, backend: tauri::State<'_, Arc<Backend>>) {
    backend
        .quitting
        .store(true, std::sync::atomic::Ordering::SeqCst);
    app.exit(0);
}

#[tauri::command]
fn test_notification(backend: tauri::State<'_, Arc<Backend>>) {
    let sound = backend
        .settings
        .lock()
        .map(|s| s.notifications.sound)
        .unwrap_or(true);
    crate::notifications::send_test_notification(sound);
}

/// Finds a live `ui/` directory on disk so UI edits take effect on reload (F5 / Ctrl+R)
/// without rebuilding Rust. Returns `None` when distributed standalone, falling back to
/// the embedded assets compiled into the binary.
fn find_disk_ui_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("AARU_UI_DIR") {
        let p = PathBuf::from(dir);
        if p.join("index.html").is_file() {
            return Some(p);
        }
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(exe_dir) = exe.parent()
    {
        for rel in ["ui", "../../ui", "../../../ui"] {
            let cand = exe_dir.join(rel);
            if cand.join("index.html").is_file() {
                return Some(cand);
            }
        }
    }
    let cwd_ui = PathBuf::from("ui");
    if cwd_ui.join("index.html").is_file() {
        return Some(cwd_ui);
    }
    None
}

// ---------------------------------------------------------------------------
// Overlay IPCs (HUD Sync Popup, Loot Feed, Nearby Tracker, Map Overlay)

fn resolve_item_name_and_icon(
    id: u32,
    udata: &UpgradeData,
    live: &live_data::Upcoming,
    russian: bool,
) -> (String, String) {
    if let Some(m) = udata.materials.get(&id).or_else(|| live.materials.get(&id)) {
        return (m.name.get(russian).to_owned(), m.icon.clone());
    }
    if let Some(lbl) = markers::data().labels.iter().find(|l| l.item == id) {
        return (lbl.name(russian).to_owned(), format!("UI_ItemIcon_{id}"));
    }
    if let Some(w) = udata.weapons.get(&id) {
        return (w.name.get(russian).to_owned(), w.icon.clone());
    }
    let known = match id {
        106 => Some(("Original Resin", "Первородная смола")),
        107 => Some(("Story Key", "Ключ легенд")),
        201 => Some(("Primogems", "Камни истока")),
        202 => Some(("Mora", "Мора")),
        204 => Some(("Dust of Azoth", "Пыль Азота")),
        223 => Some(("Intertwined Fate", "Переплетающиеся судьбы")),
        224 => Some(("Acquaint Fate", "Судьбоносные встречи")),
        100001 => Some(("Apple", "Яблоко")),
        100002 => Some(("Sunsettia", "Закатник")),
        100011 => Some(("Mushroom", "Гриб")),
        100012 => Some(("Sweet Flower", "Цветок-сахарок")),
        100016 => Some(("Mint", "Мята")),
        100051 => Some(("Berry", "Ягода")),
        100061 => Some(("Raw Meat", "Сырое мясо")),
        100062 => Some(("Bird Egg", "Птичье яйцо")),
        100063 => Some(("Matsutake", "Мацутакэ")),
        100064 => Some(("Fowl", "Мясо птицы")),
        100072 => Some(("Butterfly Wings", "Крылья бабочки")),
        100073 => Some(("Lizard Tail", "Хвост ящерицы")),
        100074 => Some(("Crab", "Краб")),
        100081 => Some(("Frog", "Лягушка")),
        100082 => Some(("Luminescent Spine", "Светящееся брюшко")),
        100084 => Some(("Fish", "Рыба")),
        100085 => Some(("Crystal Core", "Кристальное ядро")),
        107009 => Some(("Fragile Resin", "Слабая смола")),
        107012 => Some(("Transient Resin", "Переходная смола")),
        220007 => Some(("Condensed Resin", "Густая смола")),
        220021 => Some(("Parametric Transformer", "Параметрический преобразователь")),
        _ => None,
    };
    if let Some((en, ru)) = known {
        return (
            if russian { ru } else { en }.to_owned(),
            format!("UI_ItemIcon_{id}"),
        );
    }
    (format!("Item #{id}"), format!("UI_ItemIcon_{id}"))
}

fn format_overlay_change(
    batch_id: u64,
    ch: &crate::changes::Change,
    udata: &UpgradeData,
    live: &live_data::Upcoming,
    russian: bool,
) -> Option<OverlayChangeDto> {
    use crate::changes::ChangeKind;
    let (label, icon, is_avatar, delta_text, tone) = match &ch.kind {
        ChangeKind::Primogems => (
            if russian { "Камни истока" } else { "Primogems" }.to_owned(),
            "UI_ItemIcon_201".to_owned(),
            false,
            format!("{:+}", ch.delta),
            if ch.delta >= 0 { "primo" } else { "neg" }.to_owned(),
        ),
        ChangeKind::Mora => (
            if russian { "Мора" } else { "Mora" }.to_owned(),
            "UI_ItemIcon_202".to_owned(),
            false,
            format!("{:+}", ch.delta),
            if ch.delta >= 0 { "mora" } else { "neg" }.to_owned(),
        ),
        ChangeKind::Item(id) => {
            let (name, ico) = resolve_item_name_and_icon(*id, udata, live, russian);
            (
                name,
                ico,
                false,
                format!("{:+}", ch.delta),
                if ch.delta >= 0 { "pos" } else { "neg" }.to_owned(),
            )
        }
        ChangeKind::Level(id) => {
            let (name, ico) = udata
                .avatars
                .get(id)
                .map(|a| (a.name.get(russian).to_owned(), a.icon.clone()))
                .unwrap_or_else(|| (format!("Avatar #{id}"), String::new()));
            (name, ico, true, format!("Lv.{}", ch.delta), "lvl".to_owned())
        }
        ChangeKind::Talent(id, _) => {
            let (name, ico) = udata
                .avatars
                .get(id)
                .map(|a| (a.name.get(russian).to_owned(), a.icon.clone()))
                .unwrap_or_else(|| (format!("Avatar #{id}"), String::new()));
            let suffix = if russian { "Талант" } else { "Talent" };
            (
                format!("{name} · {suffix}"),
                ico,
                true,
                format!("Lv.{}", ch.delta),
                "lvl".to_owned(),
            )
        }
        ChangeKind::Weapon(id) => {
            let (name, ico) = udata
                .weapons
                .get(id)
                .map(|w| (w.name.get(russian).to_owned(), w.icon.clone()))
                .unwrap_or_else(|| (format!("Weapon #{id}"), String::new()));
            (name, ico, false, format!("Lv.{}", ch.delta), "lvl".to_owned())
        }
        ChangeKind::Refinement(id) => {
            let (name, ico) = udata
                .weapons
                .get(id)
                .map(|w| (w.name.get(russian).to_owned(), w.icon.clone()))
                .unwrap_or_else(|| (format!("Weapon #{id}"), String::new()));
            (name, ico, false, format!("R{}", ch.delta), "mora".to_owned())
        }
        ChangeKind::ChestOpened(_) => (
            if russian { "Сундук открыт" } else { "Chest opened" }.to_owned(),
            String::new(),
            false,
            "+1".to_owned(),
            "mora".to_owned(),
        ),
        _ => return None,
    };
    Some(OverlayChangeDto {
        batch_id,
        label,
        icon,
        is_avatar,
        delta_text,
        tone,
    })
}

#[tauri::command]
fn get_overlay_snapshot(backend: tauri::State<'_, Arc<Backend>>) -> OverlaySnapshotDto {
    let settings = backend.settings.lock().unwrap().clone();
    let russian = settings.language == Language::Ru;
    let state = backend.state_rx.borrow().clone();
    let uid = state.profile.as_ref().map(|p| p.uid);
    let udata = upgrade_store::data();
    let live = live_data::current();

    let mut changes = Vec::new();
    for batch in state.changes.iter().rev().take(6) {
        for ch in &batch.changes {
            if let Some(dto) = format_overlay_change(batch.id, ch, udata, &live, russian) {
                changes.push(dto);
            }
        }
    }
    changes.truncate(8);

    let chest_idx = ChestIndex::from_snapshot(&state.chests);

    // Nearby selected markers (or default chests when none selected)
    let mut nearby = Vec::new();
    if settings.show_nearby_tracker
        && let Some(player) = state.player
    {
        let mdata = markers::data();
        let now = now_unix_secs();
        let mut store = backend.marker_store.lock().unwrap();
        store.use_account(uid);

        let watch_labels = backend.overlay_labels.lock().unwrap().clone();

        let player_facing = player
            .facing()
            .map_or(0.0_f32, |[dx, dy]| dy.atan2(dx) + std::f32::consts::FRAC_PI_2);
        let radius = settings.nearby_metres.clamp(20.0, 250.0);

        for lid in watch_labels {
            let Some(lbl) = mdata.label(lid) else {
                continue;
            };
            let refresh = lbl.refresh;
            for pt in mdata.points_of(lid) {
                if u32::from(pt.map) != player.map {
                    continue;
                }
                if chest_idx.classify(pt, &state.chests, &store, refresh, now) == 2 {
                    continue;
                }
                let dx = pt.x - player.at[0];
                let dy = pt.y - player.at[1];
                let dist = (dx * dx + dy * dy).sqrt();
                if dist > radius {
                    continue;
                }
                // Angle relative to player facing direction (0 deg = straight ahead)
                let world_ang = dy.atan2(dx) + std::f32::consts::FRAC_PI_2;
                let rel_deg = (world_ang - player_facing).to_degrees();
                let elev = if u32::from(pt.floor) == player.floor {
                    0
                } else if pt.floor != 0 && player.floor == 0 {
                    -1
                } else {
                    1
                };
                nearby.push(OverlayNearbyDto {
                    id: pt.id,
                    label: lid,
                    name: lbl.name(russian).to_owned(),
                    dist_m: dist,
                    angle_deg: rel_deg,
                    elev,
                });
            }
        }
        nearby.sort_by(|a, b| a.dist_m.total_cmp(&b.dist_m));
        nearby.truncate(6);
    }

    let ach_done = uid
        .and_then(|u| {
            backend
                .achievements
                .lock()
                .ok()
                .and_then(|a| a.by_profile.get(&u).map(|s| s.len()))
        })
        .unwrap_or(0);

    let mdata_ov = markers::data();
    let show_tp_ov = backend
        .overlay_show_teleports
        .load(std::sync::atomic::Ordering::Relaxed);
    let selected_labels = backend.overlay_labels.lock().unwrap().clone();
    let mut overlay_map_labels: Vec<u32> = selected_labels
        .iter()
        .copied()
        .filter(|&lid| show_tp_ov || mdata_ov.group_of(lid) != 1)
        .collect();
    if show_tp_ov {
        for tp_id in [2u32, 3, markers::DOMAIN_LABEL] {
            if !overlay_map_labels.contains(&tp_id) {
                overlay_map_labels.push(tp_id);
            }
        }
    }

    let (minimap_visible, game_map_open, game_map_marks) = {
        let gm = backend.game_map.lock().unwrap();
        let mm_vis = gm.minimap_visible();
        let is_open = gm.map_open();
        let mut marks = Vec::new();
        if is_open
            && settings.on_game_map
            && let Some(synced) = gm.synced()
        {
            if let Some(world) = mdata_ov.atlas.map(crate::atlas::WORLD) {
                let now = now_unix_secs();
                let mut store = backend.marker_store.lock().unwrap();
                store.use_account(uid);
                let [rx, ry, rw, rh] = synced.rect;
                let min_x = rx as f32 - 20.0;
                let max_x = (rx + rw) as f32 + 20.0;
                let min_y = ry as f32 - 20.0;
                let max_y = (ry + rh) as f32 + 20.0;
                for &lid in &selected_labels {
                    // Never draw teleportable points (Waypoints group 1: Statues, Teleports, Domains, etc.)
                    // over Genshin's own Big In-Game Map (M).
                    if mdata_ov.group_of(lid) == 1 {
                        continue;
                    }
                    let refresh = mdata_ov.label(lid).map_or(0, |l| l.refresh);
                    for pt in mdata_ov.points_of(lid) {
                        if u32::from(pt.map) != crate::atlas::WORLD || pt.floor != 0 {
                            continue;
                        }
                        let status = chest_idx.classify(pt, &state.chests, &store, refresh, now);
                        if status == 2 {
                            continue;
                        }
                        let fx = world.origin[0] + pt.x;
                        let fy = world.origin[1] + pt.y;
                        let [lx, ly] = synced.view.to_screen([fx, fy], rw as f32, rh as f32);
                        let sx = rx as f32 + lx;
                        let sy = ry as f32 + ly;
                        if sx < min_x || sx > max_x || sy < min_y || sy > max_y {
                            continue;
                        }
                        marks.push(GameMapMarkDto {
                            x: sx,
                            y: sy,
                            label: lid,
                            collected: false,
                            status,
                        });
                        if marks.len() >= 600 {
                            break;
                        }
                    }
                    if marks.len() >= 600 {
                        break;
                    }
                }
            }
        }
        (mm_vis, is_open, marks)
    };

    OverlaySnapshotDto {
        show_capture_popup: settings.show_capture_popup,
        show_changes_popup: settings.show_changes_popup,
        show_nearby_tracker: settings.show_nearby_tracker,
        show_range: settings.show_range,
        nearby_metres: settings.nearby_metres,
        overlay_hotkey: settings.overlay_hotkey,
        capturing: state.capturing,
        capture_error: state.capture_error,
        capture_progress: CaptureProgressDto {
            session: state.capture_progress.session,
            key_found: state.capture_progress.key_found,
            items: state.capture_progress.items,
            characters: state.capture_progress.characters,
            achievements: state.capture_progress.achievements,
            failed: state.capture_progress.failed,
        },
        uid,
        wish_key_seq: backend
            .wish_key_seq
            .load(std::sync::atomic::Ordering::Relaxed),
        avatar_count: state.roster.characters.len(),
        item_count: state.roster.items.len(),
        ach_done,
        changes,
        nearby,
        active_route: backend.active_route.lock().unwrap().clone(),
        player: state.player.map(|p| PlayerDto {
            scene: p.scene,
            map: p.map,
            at: p.at,
            x: p.position[0],
            y: p.position[1],
            z: p.position[2],
            floor: p.floor,
            yaw: p.yaw,
            facing: p
                .facing()
                .map_or(0.0, |[dx, dy]| dy.atan2(dx) + std::f32::consts::FRAC_PI_2),
            range_px: if p.map == crate::atlas::WORLD {
                crate::chest_watch::radar() * p.scale
            } else {
                p.range * p.scale
            },
        }),
        map_overlay_enabled: backend
            .map_overlay_enabled
            .load(std::sync::atomic::Ordering::Relaxed),
        overlay_labels: overlay_map_labels,
        minimap_visible,
        game_map_open,
        game_map_marks,
    }
}

#[tauri::command]
fn sync_active_route(
    app: tauri::AppHandle,
    backend: tauri::State<'_, Arc<Backend>>,
    route: Option<ActiveRouteSyncDto>,
) {
    *backend.active_route.lock().unwrap() = route;
    let _ = app.emit("aaru://overlay-sync", ());
}

#[tauri::command]
fn set_overlay_selected_labels(
    app: tauri::AppHandle,
    backend: tauri::State<'_, Arc<Backend>>,
    label_ids: Vec<u32>,
    show_teleports: Option<bool>,
) {
    *backend.overlay_labels.lock().unwrap() = label_ids;
    if let Some(tp) = show_teleports {
        backend
            .overlay_show_teleports
            .store(tp, std::sync::atomic::Ordering::Relaxed);
    }
    let _ = app.emit("aaru://overlay-sync", ());
}

#[tauri::command]
fn set_hud_visible(
    app: tauri::AppHandle,
    backend: tauri::State<'_, Arc<Backend>>,
    visible: bool,
) {
    use std::sync::atomic::Ordering;
    backend.hud_wants_visible.store(visible, Ordering::Relaxed);
    let in_front = backend.game_in_front.load(Ordering::Relaxed);
    let editing = backend.overlay_edit_mode.load(Ordering::Relaxed);
    if let Some(win) = app.get_webview_window("hud") {
        if (visible && in_front) || editing {
            let _ = win.set_ignore_cursor_events(!editing);
            let _ = win.show();
        } else {
            let _ = win.hide();
        }
    }
}

#[tauri::command]
fn toggle_map_overlay_window(
    app: tauri::AppHandle,
    backend: tauri::State<'_, Arc<Backend>>,
) {
    use std::sync::atomic::Ordering;
    let next = !backend.map_overlay_enabled.load(Ordering::Relaxed);
    backend.map_overlay_enabled.store(next, Ordering::Relaxed);
    let _ = app.emit("aaru://overlay-sync", ());
}

#[tauri::command]
fn center_map_overlay_on_player(app: tauri::AppHandle) {
    let _ = app.emit("aaru://overlay-center", ());
}

#[tauri::command]
fn set_map_overlay_clickthrough(app: tauri::AppHandle, locked: bool) {
    if let Some(win) = app.get_webview_window("map-overlay") {
        let _ = win.set_ignore_cursor_events(locked);
    }
}

fn show_main_window(app: &tauri::AppHandle) {
    let app_handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let win = app_handle.get_webview_window("main").or_else(|| {
            // Recreate main window if it was ever destroyed while tray/HUD remained alive.
            let url = if find_disk_ui_dir().is_some() {
                tauri::WebviewUrl::External("http://aaru-ui.localhost/index.html".parse().ok()?)
            } else {
                tauri::WebviewUrl::App("index.html".into())
            };
            let mut b = tauri::WebviewWindowBuilder::new(&app_handle, "main", url)
                .title("Aaru")
                .inner_size(1320.0, 840.0)
                .min_inner_size(860.0, 560.0)
                .decorations(false)
                .resizable(true)
                .center();
            if let Ok(icon) =
                tauri::image::Image::from_bytes(include_bytes!("../assets/icon-256.png"))
            {
                b = b.icon(icon).unwrap_or_else(|_| {
                    tauri::WebviewWindowBuilder::new(&app_handle, "main", tauri::WebviewUrl::App("index.html".into()))
                });
            }
            b.build().ok()
        });
        if let Some(win) = win {
            let _ = win.show();
            let _ = win.unminimize();
            #[cfg(windows)]
            if let Ok(hwnd) = win.hwnd() {
                use windows::Win32::UI::WindowsAndMessaging::{
                    BringWindowToTop, IsIconic, SW_RESTORE, SW_SHOW, SetForegroundWindow,
                    ShowWindow,
                };
                unsafe {
                    if IsIconic(hwnd).as_bool() {
                        let _ = ShowWindow(hwnd, SW_RESTORE);
                    } else {
                        let _ = ShowWindow(hwnd, SW_SHOW);
                    }
                    let _ = BringWindowToTop(hwnd);
                    let _ = SetForegroundWindow(hwnd);
                }
            }
            // Brief topmost toggle bypasses Windows foreground focus lock when restoring from tray.
            let _ = win.set_always_on_top(true);
            let _ = win.set_always_on_top(false);
            let _ = win.set_focus();
        }
    });
}

#[cfg(windows)]
#[derive(Clone, Copy, PartialEq, Eq)]
enum ForegroundKind {
    Game,
    OurOverlay,
    Other,
}

#[cfg(windows)]
fn foreground_kind() -> ForegroundKind {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId,
    };
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return ForegroundKind::Other;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return ForegroundKind::Other;
        }
        if pid == std::process::id() {
            let mut title_buf = [0u16; 64];
            let tlen = GetWindowTextW(hwnd, &mut title_buf);
            let title = String::from_utf16_lossy(&title_buf[..tlen.max(0) as usize]);
            if title == "Aaru HUD" || title == "Aaru Map Overlay" {
                return ForegroundKind::OurOverlay;
            }
            return ForegroundKind::Other;
        }
        let Ok(proc) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return ForegroundKind::Other;
        };
        let mut buf = [0u16; 260];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            proc,
            PROCESS_NAME_FORMAT(0),
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(proc);
        if !ok {
            return ForegroundKind::Other;
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]).to_lowercase();
        if path.ends_with("genshinimpact.exe") || path.ends_with("yuanshen.exe") {
            ForegroundKind::Game
        } else {
            ForegroundKind::Other
        }
    }
}

fn overlay_url(page: &str) -> tauri::WebviewUrl {
    if find_disk_ui_dir().is_some()
        && let Ok(url) = format!("http://aaru-ui.localhost/{page}").parse()
    {
        return tauri::WebviewUrl::External(url);
    }
    tauri::WebviewUrl::App(PathBuf::from(page))
}

#[cfg(windows)]
fn vk_from_code(code: &str) -> i32 {
    match code {
        "CapsLock" => 0x14,
        "Tab" => 0x09,
        "Backquote" => 0xC0,
        "Insert" => 0x2D,
        "Home" => 0x24,
        "PageUp" => 0x21,
        "PageDown" => 0x22,
        "F1" => 0x70,
        "F2" => 0x71,
        "F3" => 0x72,
        "F4" => 0x73,
        "F5" => 0x74,
        "F6" => 0x75,
        "F7" => 0x76,
        "F8" => 0x77,
        "F9" => 0x78,
        "F10" => 0x79,
        "F11" => 0x7A,
        "F12" => 0x7B,
        s if s.starts_with("Key") && s.len() == 4 => s.as_bytes()[3].to_ascii_uppercase() as i32,
        s if s.starts_with("Digit") && s.len() == 6 => s.as_bytes()[5] as i32,
        _ => 0x14, // default CapsLock
    }
}

#[cfg(windows)]
struct SingleInstanceGuard {
    _mutex: isize,
    wake_event: isize,
}

#[cfg(windows)]
fn acquire_single_instance() -> Option<SingleInstanceGuard> {
    use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    use windows::Win32::System::Threading::{
        CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, OpenEventW, SetEvent,
    };
    use windows::core::w;

    unsafe {
        let mutex = CreateMutexW(None, false, w!("Local\\AaruSingleInstanceMutex")).ok()?;
        let already = GetLastError() == ERROR_ALREADY_EXISTS;
        if already {
            if let Ok(ev) = OpenEventW(EVENT_MODIFY_STATE, false, w!("Local\\AaruShowWindowEvent"))
            {
                let _ = SetEvent(ev);
            }
            return None;
        }
        let wake_event = CreateEventW(None, false, false, w!("Local\\AaruShowWindowEvent")).ok()?;
        Some(SingleInstanceGuard {
            _mutex: mutex.0 as isize,
            wake_event: wake_event.0 as isize,
        })
    }
}

// ---------------------------------------------------------------------------
// Entry point

pub fn run(
    mut reload_handle: ReloadHandle,
    capture_backend: capture::BackendType,
    minimized: bool,
) -> Result<()> {
    #[cfg(windows)]
    let single_guard = match acquire_single_instance() {
        Some(guard) => guard,
        None => {
            tracing::info!("Another Aaru instance is already running; signalled it to focus.");
            return Ok(());
        }
    };

    let settings = load_settings();
    reload_handle.set_filter(settings.tracing_level.get_filter());

    let (ui_tx, ui_rx) = mpsc::unbounded_channel::<Message>();
    let (state_tx, state_rx) = watch::channel(AppState::new());
    let (wish_tx, wish_rx) = watch::channel(None);
    let (log_packets_tx, log_packets_rx) = watch::channel(false);

    if settings.auto_start_capture || minimized {
        let _ = ui_tx.send(Message::StartCapture);
    }
    if let Some(uid) = settings.active_profile {
        let _ = ui_tx.send(Message::SelectProfile(Some(uid)));
    }

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let rt_handle = rt.handle().clone();

    let mut monitor_state_rx = state_rx.clone();
    let monitor_rt = rt_handle.clone();
    crate::spawn_named("app-runtime", move || {
        monitor_rt.block_on(async move {
            tokio::spawn(async move {
                if let Ok(mut w) = wish::Wish::new(wish_tx).await {
                    let _ = w.monitor().await;
                }
            });
            match Monitor::new(state_tx, ui_rx, log_packets_rx, capture_backend).await {
                Ok(monitor) => monitor.run().await,
                Err(e) => tracing::error!("error loading monitor task: {e}"),
            }
        });
    });

    let icon_client = reqwest::Client::builder()
        .user_agent("Aaru")
        .timeout(std::time::Duration::from_secs(20))
        .build()?;

    let init_lang = settings.language;
    let backend = Arc::new(Backend {
        ui_tx,
        state_rx,
        wish_rx,
        log_packets_tx,
        reload_handle: Mutex::new(reload_handle),
        settings: Mutex::new(settings),
        planner: Mutex::new(Planner::load()),
        achievements: Mutex::new(load_achievements()),
        ach_db: Mutex::new((init_lang, AchievementDb::load(init_lang).ok())),
        launch_status: Default::default(),
        icon_client,
        weapon_passives: Mutex::new(None),
        marker_store: Mutex::new(markers::Store::default()),
        tile_dl: Arc::new(TileDownloadState::default()),
        quitting: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        overlay_labels: Mutex::new(Vec::new()),
        overlay_show_teleports: Arc::new(std::sync::atomic::AtomicBool::new(true)),
        active_route: Mutex::new(None),
        game_map: Mutex::new(crate::game_map::GameMap::new()),
        game_in_front: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        map_overlay_enabled: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        overlay_edit_mode: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        hud_wants_visible: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        wish_url_captured_at: Arc::new(std::sync::atomic::AtomicI64::new(0)),
        wish_key_seq: Arc::new(std::sync::atomic::AtomicU64::new(0)),
        updater: crate::update::UpdateManager::new(),
        rt: rt_handle.clone(),
    });

    let icon_backend = backend.clone();
    let tile_backend = backend.clone();
    let micon_backend = backend.clone();
    let floor_backend = backend.clone();
    let setup_backend = backend.clone();
    let close_backend = backend.clone();
    let tray_backend = backend.clone();

    tauri::Builder::default()
        .manage(backend)
        .register_uri_scheme_protocol("aaru-ui", move |_ctx, req| {
            let Some(root) = find_disk_ui_dir() else {
                return tauri::http::Response::builder()
                    .status(404)
                    .body(Vec::new())
                    .unwrap();
            };
            let rel = req.uri().path().trim_start_matches('/');
            let rel = if rel.is_empty() { "index.html" } else { rel };
            if rel.contains("..") || rel.contains('\\') {
                return tauri::http::Response::builder()
                    .status(403)
                    .body(Vec::new())
                    .unwrap();
            }
            let path = root.join(rel);
            match std::fs::read(&path) {
                Ok(bytes) => {
                    let mime = match path.extension().and_then(|e| e.to_str()) {
                        Some("html") => "text/html; charset=utf-8",
                        Some("css") => "text/css; charset=utf-8",
                        Some("js") => "application/javascript; charset=utf-8",
                        Some("svg") => "image/svg+xml",
                        Some("png") => "image/png",
                        Some("webp") => "image/webp",
                        Some("json") => "application/json; charset=utf-8",
                        _ => "application/octet-stream",
                    };
                    tauri::http::Response::builder()
                        .status(200)
                        .header("Content-Type", mime)
                        .header("Cache-Control", "no-store")
                        .body(bytes)
                        .unwrap()
                }
                Err(_) => tauri::http::Response::builder()
                    .status(404)
                    .body(Vec::new())
                    .unwrap(),
            }
        })
        .register_uri_scheme_protocol("aaru-icon", move |_ctx, req| {
            let raw_name = req.uri().path().trim_start_matches('/').to_owned();
            let name = raw_name
                .strip_suffix(".png")
                .or_else(|| raw_name.strip_suffix(".webp"))
                .unwrap_or(&raw_name);
            let res = icon_backend.rt.block_on(icons::load_raw_bytes(
                &icon_backend.icon_client,
                name,
            ));
            match res {
                Ok((bytes, mime)) => tauri::http::Response::builder()
                    .status(200)
                    .header("Content-Type", mime)
                    .header("Cache-Control", "public, max-age=86400")
                    .body(bytes)
                    .unwrap(),
                Err(_) => tauri::http::Response::builder()
                    .status(404)
                    .body(Vec::new())
                    .unwrap(),
            }
        })
        .register_asynchronous_uri_scheme_protocol("aaru-tile", move |_ctx, req, responder| {
            let path_str = req.uri().path().trim_start_matches('/').to_owned();
            let client = tile_backend.icon_client.clone();
            tile_backend.rt.spawn(async move {
                // Expected path: {map_id}/{version}/{level}/{x}/{y}.webp
                let parts: Vec<&str> = path_str.split('/').collect();
                if parts.len() != 5 {
                    responder.respond(
                        tauri::http::Response::builder()
                            .status(400)
                            .body(Vec::new())
                            .unwrap(),
                    );
                    return;
                }
                let (map_id, version, level_s, x_s, y_raw) =
                    (parts[0], parts[1], parts[2], parts[3], parts[4]);
                let y_s = y_raw.strip_suffix(".webp").unwrap_or(y_raw);
                let valid_ver = !version.is_empty()
                    && version.len() <= 64
                    && version.bytes().all(|b| b.is_ascii_alphanumeric());
                let (Ok(map_num), Ok(level), Ok(x), Ok(y)) = (
                    map_id.parse::<u32>(),
                    level_s.parse::<u32>(),
                    x_s.parse::<u32>(),
                    y_s.parse::<u32>(),
                ) else {
                    responder.respond(
                        tauri::http::Response::builder()
                            .status(400)
                            .body(Vec::new())
                            .unwrap(),
                    );
                    return;
                };
                if !valid_ver {
                    responder.respond(
                        tauri::http::Response::builder()
                            .status(400)
                            .body(Vec::new())
                            .unwrap(),
                    );
                    return;
                }
                let suffix = if level == 0 {
                    "P0".to_owned()
                } else {
                    format!("N{level}")
                };
                let filename = format!("{x}_{y}_{suffix}.webp");
                let cache_path = crate::storage_dir(APP_ID)
                    .map(|d| d.join("map_tiles").join(version).join(&filename));
                if let Some(ref p) = cache_path
                    && let Ok(bytes) = tokio::fs::read(p).await
                    && !bytes.is_empty()
                {
                    responder.respond(
                        tauri::http::Response::builder()
                            .status(200)
                            .header("Content-Type", "image/webp")
                            .header("Cache-Control", "public, max-age=604800")
                            .body(bytes)
                            .unwrap(),
                    );
                    return;
                }
                let url = format!(
                    "https://act-webstatic.mihoyo.com/ys-map-op/map/{map_num}/{version}/{filename}"
                );
                let fetched = match client.get(&url).send().await {
                    Ok(resp) if resp.status().is_success() => {
                        resp.bytes().await.ok().map(|b| b.to_vec())
                    }
                    _ => None,
                };
                match fetched {
                    Some(bytes) if !bytes.is_empty() => {
                        if let Some(ref p) = cache_path {
                            if let Some(parent) = p.parent() {
                                let _ = tokio::fs::create_dir_all(parent).await;
                            }
                            let tmp = p.with_extension("webp.tmp");
                            if tokio::fs::write(&tmp, &bytes).await.is_ok() {
                                let _ = tokio::fs::rename(&tmp, p).await;
                            }
                        }
                        responder.respond(
                            tauri::http::Response::builder()
                                .status(200)
                                .header("Content-Type", "image/webp")
                                .header("Cache-Control", "public, max-age=604800")
                                .body(bytes)
                                .unwrap(),
                        );
                    }
                    _ => {
                        responder.respond(
                            tauri::http::Response::builder()
                                .status(404)
                                .body(Vec::new())
                                .unwrap(),
                        );
                    }
                }
            });
        })
        .register_asynchronous_uri_scheme_protocol("aaru-micon", move |_ctx, req, responder| {
            let raw = req.uri().path().trim_start_matches('/').to_owned();
            let id_s = raw
                .strip_suffix(".webp")
                .or_else(|| raw.strip_suffix(".png"))
                .unwrap_or(&raw)
                .to_owned();
            let client = micon_backend.icon_client.clone();
            micon_backend.rt.spawn(async move {
                let Ok(label_id) = id_s.parse::<u32>() else {
                    responder.respond(
                        tauri::http::Response::builder()
                            .status(400)
                            .body(Vec::new())
                            .unwrap(),
                    );
                    return;
                };
                let cache_path = crate::storage_dir(APP_ID)
                    .map(|d| d.join("map_icons").join(format!("{label_id}.webp")));
                if let Some(ref p) = cache_path
                    && let Ok(bytes) = tokio::fs::read(p).await
                    && !bytes.is_empty()
                {
                    let mime = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
                        "image/png"
                    } else {
                        "image/webp"
                    };
                    responder.respond(
                        tauri::http::Response::builder()
                            .status(200)
                            .header("Content-Type", mime)
                            .header("Cache-Control", "public, max-age=604800")
                            .body(bytes)
                            .unwrap(),
                    );
                    return;
                }
                let icon_url = markers::data()
                    .label(label_id)
                    .map(|l| l.icon.clone())
                    .unwrap_or_default();
                if icon_url.is_empty() {
                    responder.respond(
                        tauri::http::Response::builder()
                            .status(404)
                            .body(Vec::new())
                            .unwrap(),
                    );
                    return;
                }
                let fetched = match client.get(&icon_url).send().await {
                    Ok(resp) if resp.status().is_success() => {
                        resp.bytes().await.ok().map(|b| b.to_vec())
                    }
                    _ => None,
                };
                match fetched {
                    Some(bytes) if !bytes.is_empty() => {
                        if let Some(ref p) = cache_path {
                            if let Some(parent) = p.parent() {
                                let _ = tokio::fs::create_dir_all(parent).await;
                            }
                            let _ = tokio::fs::write(p, &bytes).await;
                        }
                        let mime = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
                            "image/png"
                        } else {
                            "image/webp"
                        };
                        responder.respond(
                            tauri::http::Response::builder()
                                .status(200)
                                .header("Content-Type", mime)
                                .header("Cache-Control", "public, max-age=604800")
                                .body(bytes)
                                .unwrap(),
                        );
                    }
                    _ => {
                        responder.respond(
                            tauri::http::Response::builder()
                                .status(404)
                                .body(Vec::new())
                                .unwrap(),
                        );
                    }
                }
            });
        })
        .register_asynchronous_uri_scheme_protocol("aaru-floor", move |_ctx, req, responder| {
            let path_str = req.uri().path().trim_start_matches('/').to_owned();
            let client = floor_backend.icon_client.clone();
            floor_backend.rt.spawn(async move {
                // Expected path: {map_id}/{floor_id}.png
                let parts: Vec<&str> = path_str.split('/').collect();
                if parts.len() != 2 {
                    responder.respond(
                        tauri::http::Response::builder()
                            .status(400)
                            .body(Vec::new())
                            .unwrap(),
                    );
                    return;
                }
                let f_raw = parts[1]
                    .strip_suffix(".png")
                    .or_else(|| parts[1].strip_suffix(".webp"))
                    .unwrap_or(parts[1]);
                let (Ok(map_id), Ok(floor_id)) = (parts[0].parse::<u32>(), f_raw.parse::<u32>())
                else {
                    responder.respond(
                        tauri::http::Response::builder()
                            .status(400)
                            .body(Vec::new())
                            .unwrap(),
                    );
                    return;
                };
                let cache_path = crate::storage_dir(APP_ID)
                    .map(|d| d.join("map_floors").join(format!("{map_id}_{floor_id}.img")));
                let detect_mime = |bytes: &[u8]| -> &'static str {
                    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
                        "image/png"
                    } else if bytes.starts_with(b"RIFF") {
                        "image/webp"
                    } else {
                        "image/jpeg"
                    }
                };
                if let Some(ref p) = cache_path
                    && let Ok(bytes) = tokio::fs::read(p).await
                    && !bytes.is_empty()
                {
                    responder.respond(
                        tauri::http::Response::builder()
                            .status(200)
                            .header("Content-Type", detect_mime(&bytes))
                            .header("Cache-Control", "public, max-age=604800")
                            .body(bytes)
                            .unwrap(),
                    );
                    return;
                }
                let url = markers::data()
                    .atlas
                    .map(map_id)
                    .and_then(|m| m.sites.iter().find_map(|s| s.floor(floor_id)))
                    .map(|f| f.url.clone())
                    .unwrap_or_default();
                if url.is_empty() {
                    responder.respond(
                        tauri::http::Response::builder()
                            .status(404)
                            .body(Vec::new())
                            .unwrap(),
                    );
                    return;
                }
                let fetched = match client.get(&url).send().await {
                    Ok(resp) if resp.status().is_success() => {
                        resp.bytes().await.ok().map(|b| b.to_vec())
                    }
                    _ => None,
                };
                match fetched {
                    Some(bytes) if !bytes.is_empty() => {
                        if let Some(ref p) = cache_path {
                            if let Some(parent) = p.parent() {
                                let _ = tokio::fs::create_dir_all(parent).await;
                            }
                            let _ = tokio::fs::write(p, &bytes).await;
                        }
                        responder.respond(
                            tauri::http::Response::builder()
                                .status(200)
                                .header("Content-Type", detect_mime(&bytes))
                                .header("Cache-Control", "public, max-age=604800")
                                .body(bytes)
                                .unwrap(),
                        );
                    }
                    _ => {
                        responder.respond(
                            tauri::http::Response::builder()
                                .status(404)
                                .body(Vec::new())
                                .unwrap(),
                        );
                    }
                }
            });
        })
        .setup(move |app| {
            let handle = app.handle().clone();
            if let Some(win) = app.get_webview_window("main") {
                if let Some(ui_dir) = find_disk_ui_dir() {
                    tracing::info!("Serving live UI from disk: {}", ui_dir.display());
                    if let Ok(url) = "http://aaru-ui.localhost/index.html".parse() {
                        let _ = win.navigate(url);
                    }
                }
                if minimized {
                    let _ = win.hide();
                }
            }

            // 1. Window & System Tray Icon & Menu (Открыть Aaru, Закрыть Aaru; double-click LMB opens window)
            if let Ok(icon) = tauri::image::Image::from_bytes(include_bytes!("../assets/icon-256.png")) {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.set_icon(icon.clone());
                }
                let open_i = tauri::menu::MenuItem::with_id(app, "open", "Открыть Aaru", true, None::<&str>)?;
                let quit_i = tauri::menu::MenuItem::with_id(app, "quit", "Закрыть Aaru", true, None::<&str>)?;
                let menu = tauri::menu::Menu::with_items(app, &[&open_i, &quit_i])?;
                let tb = tray_backend.clone();
                let _ = tauri::tray::TrayIconBuilder::with_id("aaru-tray")
                    .icon(icon)
                    .tooltip("Aaru")
                    .menu(&menu)
                    .show_menu_on_left_click(false)
                    .on_tray_icon_event(|tray, event| {
                        if let tauri::tray::TrayIconEvent::DoubleClick {
                            button: tauri::tray::MouseButton::Left,
                            ..
                        } = event
                        {
                            show_main_window(tray.app_handle());
                        }
                    })
                    .on_menu_event(move |app, ev| match ev.id().as_ref() {
                        "open" => show_main_window(app),
                        "quit" => {
                            tb.quitting.store(true, std::sync::atomic::Ordering::SeqCst);
                            app.exit(0);
                        }
                        _ => {}
                    })
                    .build(app);
            }

            // 2. Wake-up watcher for Single-Instance launches
            #[cfg(windows)]
            {
                let wake_handle = handle.clone();
                let wake_ev_raw = single_guard.wake_event;
                crate::spawn_named("single-instance-wake", move || {
                    use windows::Win32::Foundation::HANDLE;
                    use windows::Win32::System::Threading::{INFINITE, WaitForSingleObject};
                    let ev = HANDLE(wake_ev_raw as *mut std::ffi::c_void);
                    loop {
                        unsafe {
                            WaitForSingleObject(ev, INFINITE);
                        }
                        show_main_window(&wake_handle);
                    }
                });
            }

            // 3. Transparent click-through HUD window (Sync Popup + Nearby Tracker + Loot Feed + Route Mini-HUD)
            let (mon_w, mon_h) = app
                .primary_monitor()
                .ok()
                .flatten()
                .map(|m| {
                    let sf = m.scale_factor();
                    let sz = m.size();
                    (sz.width as f64 / sf, sz.height as f64 / sf)
                })
                .unwrap_or((1920.0, 1080.0));
            if let Ok(hud) = tauri::WebviewWindowBuilder::new(app, "hud", overlay_url("overlay.html?mode=hud"))
                .title("Aaru HUD")
                .inner_size(mon_w, mon_h)
                .position(0.0, 0.0)
                .transparent(true)
                .decorations(false)
                .shadow(false)
                .always_on_top(true)
                .skip_taskbar(true)
                .resizable(false)
                .focused(false)
                .visible(false)
                .build()
            {
                let _ = hud.set_ignore_cursor_events(true);
            }

            // 4. Global Windows Foreground + Tap/Hold Hotkey poller (single unified HUD window)
            //    - Overlays ONLY appear over Genshin Impact (hidden on Alt+Tab).
            //    - Quick tap (< 280 ms) on overlay_hotkey toggles click-through Map Overlay panel.
            //    - Hold (>= 280 ms) enters interactive Edit Mode for moving/resizing map & all HUD popups.
            #[cfg(windows)]
            {
                let hk_handle = handle.clone();
                let hk_backend = setup_backend.clone();
                crate::spawn_named("overlay-hotkey", move || {
                    use std::sync::atomic::Ordering;
                    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
                    const HOLD_MS: u128 = 280;
                    let mut was_down = false;
                    let mut down_at: Option<std::time::Instant> = None;
                    let mut hold_active = false;
                    let mut last_in_front = false;

                    loop {
                        let fg = foreground_kind();
                        let in_front = match fg {
                            ForegroundKind::Game => true,
                            ForegroundKind::OurOverlay => {
                                hold_active || hk_backend.game_in_front.load(Ordering::Relaxed)
                            }
                            ForegroundKind::Other => false,
                        };

                        if in_front != last_in_front {
                            last_in_front = in_front;
                            hk_backend.game_in_front.store(in_front, Ordering::Relaxed);
                            if !in_front {
                                if hold_active {
                                    hold_active = false;
                                    hk_backend.overlay_edit_mode.store(false, Ordering::Relaxed);
                                    let _ = hk_handle.emit("aaru://overlay-edit", false);
                                }
                                if let Some(w) = hk_handle.get_webview_window("hud") {
                                    let _ = w.set_ignore_cursor_events(true);
                                    let _ = w.hide();
                                }
                            } else {
                                let wants = hk_backend.hud_wants_visible.load(Ordering::Relaxed)
                                    || hk_backend.map_overlay_enabled.load(Ordering::Relaxed);
                                if wants && let Some(w) = hk_handle.get_webview_window("hud") {
                                    let _ = w.set_ignore_cursor_events(true);
                                    let _ = w.show();
                                    let _ = hk_handle.emit("aaru://overlay-sync", ());
                                }
                            }
                        }

                        if in_front {
                            let code = hk_backend
                                .settings
                                .lock()
                                .map(|s| s.overlay_hotkey.clone())
                                .unwrap_or_else(|_| "CapsLock".to_owned());
                            let vk = vk_from_code(&code);
                            let is_down = unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 };

                            if is_down && !was_down {
                                down_at = Some(std::time::Instant::now());
                                hold_active = false;
                            } else if is_down
                                && !hold_active
                                && down_at.is_some_and(|t| t.elapsed().as_millis() >= HOLD_MS)
                            {
                                hold_active = true;
                                hk_backend.overlay_edit_mode.store(true, Ordering::Relaxed);
                                if let Some(w) = hk_handle.get_webview_window("hud") {
                                    let _ = w.set_ignore_cursor_events(false);
                                    let _ = w.show();
                                }
                                let _ = hk_handle.emit("aaru://overlay-edit", true);
                            } else if !is_down && was_down {
                                if hold_active {
                                    hold_active = false;
                                    hk_backend.overlay_edit_mode.store(false, Ordering::Relaxed);
                                    let _ = hk_handle.emit("aaru://overlay-edit", false);
                                    if let Some(w) = hk_handle.get_webview_window("hud") {
                                        let _ = w.set_ignore_cursor_events(true);
                                        let wants = hk_backend.hud_wants_visible.load(Ordering::Relaxed)
                                            || hk_backend.map_overlay_enabled.load(Ordering::Relaxed);
                                        if !wants {
                                            let _ = w.hide();
                                        }
                                    }
                                } else {
                                    let next = !hk_backend
                                        .map_overlay_enabled
                                        .load(Ordering::Relaxed);
                                    hk_backend
                                        .map_overlay_enabled
                                        .store(next, Ordering::Relaxed);
                                    if next && let Some(w) = hk_handle.get_webview_window("hud") {
                                        let _ = w.set_ignore_cursor_events(true);
                                        let _ = w.show();
                                    }
                                    let _ = hk_handle.emit("aaru://overlay-sync", ());
                                }
                                down_at = None;
                            }
                            was_down = is_down;
                        } else {
                            was_down = false;
                            down_at = None;
                        }

                        std::thread::sleep(std::time::Duration::from_millis(35));
                    }
                });
            }

            // 5. Start GameMap watcher (detects when Genshin's big map M is open and aligns markers onto it)
            let gm_handle = handle.clone();
            let gm_notify: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
                let _ = gm_handle.emit("aaru://overlay-sync", ());
            });
            let refresh_game_map = {
                let b = setup_backend.clone();
                let n = gm_notify.clone();
                move || {
                    let align = b.settings.lock().map(|s| s.on_game_map).unwrap_or(true);
                    let mdata = markers::data();
                    let world_info = mdata.atlas.map(crate::atlas::WORLD).map(|m| m.info());
                    let map_arg = world_info.and_then(|info| {
                        let dir = crate::storage_dir(APP_ID)?.join("map_tiles").join(&info.version);
                        Some((dir, info))
                    });
                    let player_xy = b.state_rx.borrow().player.and_then(|p| {
                        (p.map == crate::atlas::WORLD).then(|| {
                            let origin = mdata
                                .atlas
                                .map(crate::atlas::WORLD)
                                .map_or([0.0, 0.0], |m| m.origin);
                            [origin[0] + p.at[0], origin[1] + p.at[1]]
                        })
                    });
                    if let Ok(mut gm) = b.game_map.lock() {
                        gm.update(n.clone(), true, align, player_xy, map_arg);
                    }
                }
            };
            refresh_game_map();

            // Emit state updates to the frontend whenever packets or profiles change.
            let emit_handle = handle.clone();
            setup_backend.rt.spawn(async move {
                while monitor_state_rx.changed().await.is_ok() {
                    refresh_game_map();
                    let _ = emit_handle.emit("aaru://updated", ());
                    let _ = emit_handle.emit("aaru://overlay-sync", ());
                }
            });

            // Watch wish URL capture (fresh authkey from Genshin Impact's webCaches)
            {
                let wb = setup_backend.clone();
                let wh = handle.clone();
                let mut wrx = setup_backend.wish_rx.clone();
                if wrx.borrow().is_some() {
                    wb.wish_url_captured_at.store(
                        chrono::Utc::now().timestamp(),
                        std::sync::atomic::Ordering::Relaxed,
                    );
                }
                setup_backend.rt.spawn(async move {
                    while wrx.changed().await.is_ok() {
                        if wrx.borrow().is_some() {
                            wb.wish_url_captured_at.store(
                                chrono::Utc::now().timestamp(),
                                std::sync::atomic::Ordering::Relaxed,
                            );
                            wb.wish_key_seq
                                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                            let _ = wh.emit("aaru://updated", ());
                            let _ = wh.emit("aaru://overlay-sync", ());
                        }
                    }
                });
            }

            // Start advanced Windows notifications background evaluator
            {
                let nb = setup_backend.clone();
                crate::notifications::start_background(
                    &setup_backend.rt,
                    Arc::new(move || {
                        let uid = nb
                            .state_rx
                            .borrow()
                            .profile
                            .as_ref()
                            .map(|p| p.uid)
                            .or_else(|| nb.settings.lock().ok().and_then(|s| s.active_profile));
                        let (notif_cfg, russian) = nb
                            .settings
                            .lock()
                            .map(|s| (s.notifications.clone(), matches!(s.language, Language::Ru)))
                            .unwrap_or_default();
                        let hoyolab = uid
                            .map(crate::hoyolab::cached_snapshot)
                            .unwrap_or_else(|| crate::hoyolab::HoYoSnapshot {
                                status: "not_linked".to_owned(),
                                ..Default::default()
                            });
                        let now_ts = chrono::Utc::now().timestamp();
                        let evs = events::all(now_ts);
                        crate::notifications::EvalContext {
                            uid,
                            settings: notif_cfg,
                            game_running: game_launch::game_running(),
                            russian,
                            hoyolab,
                            events: evs,
                        }
                    }),
                );
            }

            // Start live_data, mob_drops, hoyolab, and events refreshers.
            crate::mob_drops::start(&setup_backend.rt);
            {
                let hb = setup_backend.clone();
                let hh = handle.clone();
                crate::hoyolab::start_background(
                    &setup_backend.rt,
                    Arc::new(move || {
                        let uid = hb
                            .state_rx
                            .borrow()
                            .profile
                            .as_ref()
                            .map(|p| p.uid)
                            .or_else(|| hb.settings.lock().ok().and_then(|s| s.active_profile))?;
                        let auto_ci = hb
                            .settings
                            .lock()
                            .map(|s| s.auto_checkin)
                            .unwrap_or(true);
                        Some((uid, is_russian(&hb), auto_ci))
                    }),
                    Arc::new(move |toast_msg| {
                        let _ = hh.emit("aaru://updated", ());
                        if let Some(msg) = toast_msg {
                            let _ = hh.emit("aaru://toast", (msg, "ok"));
                        }
                    }),
                );
            }
            let live_handle = handle.clone();
            live_data::start_with_notify(Arc::new(move || {
                let _ = live_handle.emit("aaru://updated", ());
            }));
            let ev_handle = handle.clone();
            events::refresh_in_background_notify(
                false,
                Arc::new(move || {
                    let _ = ev_handle.emit("aaru://updated", ());
                }),
            );
            {
                let ub = setup_backend.clone();
                let uh = handle.clone();
                crate::update::start_background(
                    &setup_backend.rt,
                    setup_backend.updater.clone(),
                    Arc::new(move || {
                        ub.settings
                            .lock()
                            .map(|s| (s.auto_check_updates, s.auto_install_updates))
                            .unwrap_or((true, false))
                    }),
                    Arc::new(move |toast_msg| {
                        let _ = uh.emit("aaru://updated", ());
                        if let Some(msg) = toast_msg {
                            let _ = uh.emit("aaru://toast", (msg, "ok"));
                        }
                    }),
                );
            }
            Ok(())
        })
        .on_window_event(move |window, event| {
            if window.label() == "main"
                && let tauri::WindowEvent::CloseRequested { api, .. } = event
            {
                let quitting = close_backend
                    .quitting
                    .load(std::sync::atomic::Ordering::SeqCst);
                let to_tray = close_backend
                    .settings
                    .lock()
                    .map(|s| s.close_to_tray)
                    .unwrap_or(true);
                if !quitting && to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                } else if !quitting {
                    // Close-to-tray is disabled: ask for confirmation before exiting the app.
                    api.prevent_close();
                    let _ = window.emit("aaru://confirm-close", ());
                } else {
                    window.app_handle().exit(0);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_hub_snapshot,
            get_characters_data,
            get_weapon_passive,
            preview_weapon_stats,
            get_materials_data,
            get_planner_data,
            planner_add_goal,
            planner_update_goal,
            planner_remove_goal,
            planner_set_flags,
            get_achievements_data,
            toggle_achievement,
            sync_achievements,
            get_events_data,
            get_map_data,
            get_map_points,
            get_domain_details,
            locate_material_on_map,
            toggle_map_mark,
            build_map_route,
            get_map_cache_info,
            start_map_tile_download,
            cancel_map_tile_download,
            clear_map_tile_cache,
            get_tile_download_progress,
            get_overlay_snapshot,
            sync_active_route,
            set_overlay_selected_labels,
            set_hud_visible,
            toggle_map_overlay_window,
            center_map_overlay_on_player,
            set_map_overlay_clickthrough,
            toggle_capture,
            select_profile,
            delete_profile,
            launch_game,
            export_good_json,
            get_wish_url,
            get_wishes_data,
            fetch_wishes_from_game,
            import_wishes_file,
            export_wishes_file,
            get_settings,
            save_settings,
            set_language,
            set_sidebar_collapsed,
            open_folder,
            open_external_url,
            set_probe_enabled,
            export_backup_zip,
            autostart_status,
            set_autostart,
            get_update_status,
            check_for_updates,
            install_update,
            restart_for_update,
            quit_app,
            test_notification,
            open_hoyolab_login,
            save_hoyolab_cookies,
            set_auto_checkin,
            logout_hoyolab,
            refresh_hoyolab,
            hoyolab_checkin,
        ])
        .run(tauri::generate_context!())
        .map_err(|e| anyhow::anyhow!("tauri error: {e}"))?;

    // Keep runtime alive until window closes.
    drop(rt);
    Ok(())
}
