use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::{Local, Timelike};
use serde::{Deserialize, Serialize};

use crate::APP_ID;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct NotificationSettings {
    pub enabled: bool,
    pub sound: bool,
    pub mute_in_game: bool,
    pub group_notifications: bool,
    pub dnd_enabled: bool,
    /// Quiet hours start in local time ("HH:MM"), e.g. "23:00"
    pub dnd_start: String,
    /// Quiet hours end in local time ("HH:MM"), e.g. "08:00"
    pub dnd_end: String,

    pub resin_near: bool,
    pub resin_near_threshold: u32,
    pub resin_full: bool,

    pub checkin_available: bool,
    pub transformer_ready: bool,

    pub home_coin_near: bool,
    pub home_coin_near_pct: u32,
    pub home_coin_full: bool,

    pub daily_commissions: bool,
    /// Local time ("HH:MM") after which we remind about unfinished commissions/Katheryne, default "21:00"
    pub daily_commissions_time: String,

    pub expeditions_done: bool,

    pub event_started: bool,
    pub event_ending_soon: bool,
    pub event_ending_hours: u32,
}

impl Default for NotificationSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            sound: true,
            mute_in_game: false,
            group_notifications: true,
            dnd_enabled: false,
            dnd_start: "23:00".to_owned(),
            dnd_end: "08:00".to_owned(),

            resin_near: true,
            resin_near_threshold: 180,
            resin_full: true,

            checkin_available: true,
            transformer_ready: true,

            home_coin_near: true,
            home_coin_near_pct: 90,
            home_coin_full: true,

            daily_commissions: true,
            daily_commissions_time: "21:00".to_owned(),

            expeditions_done: true,

            event_started: true,
            event_ending_soon: true,
            event_ending_hours: 24,
        }
    }
}

const MIN_COOLDOWN_SECS: i64 = 180;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct PersistedState {
    /// Active boolean latches (cleared when condition goes false so it can fire again next cycle).
    active_latches: HashSet<String>,
    /// One-shot keys (date-stamped or event-id-stamped) that never re-fire once sent.
    sent_once: HashMap<String, i64>,
    /// Unix timestamp of the last notification dispatched (enforces >= 3 min cooldown).
    #[serde(default)]
    last_sent_at: i64,
}

fn state_path() -> Option<PathBuf> {
    crate::storage_dir(APP_ID).map(|d| d.join("notifications_state.json"))
}

fn load_state() -> PersistedState {
    state_path()
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save_state(st: &PersistedState) {
    if let Some(p) = state_path() {
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(bytes) = serde_json::to_vec_pretty(st) {
            let _ = std::fs::write(p, bytes);
        }
    }
}

pub fn parse_hhmm(s: &str) -> Option<u32> {
    let mut parts = s.trim().split(':');
    let h: u32 = parts.next()?.parse().ok()?;
    let m: u32 = parts.next()?.parse().ok()?;
    if h < 24 && m < 60 {
        Some(h * 60 + m)
    } else {
        None
    }
}

/// Returns true if `now_mins` (minutes since midnight) falls inside `[start, end)`.
/// Supports overnight intervals such as `23:00`..`08:00`.
pub fn is_in_dnd_mins(now_mins: u32, start_mins: u32, end_mins: u32) -> bool {
    if start_mins == end_mins {
        return false;
    }
    if start_mins < end_mins {
        now_mins >= start_mins && now_mins < end_mins
    } else {
        now_mins >= start_mins || now_mins < end_mins
    }
}

pub fn is_quiet_hours_now(cfg: &NotificationSettings) -> bool {
    if !cfg.dnd_enabled {
        return false;
    }
    let Some(start) = parse_hhmm(&cfg.dnd_start) else {
        return false;
    };
    let Some(end) = parse_hhmm(&cfg.dnd_end) else {
        return false;
    };
    let now = Local::now();
    let now_mins = now.hour() * 60 + now.minute();
    is_in_dnd_mins(now_mins, start, end)
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(windows)]
fn ensure_aumid_registered() {
    use std::sync::Once;
    static REG: Once = Once::new();
    REG.call_once(|| {
        let icon_path = crate::storage_dir(APP_ID).map(|d| d.join("aaru_toast_icon.png"));
        if let Some(ref p) = icon_path {
            if let Some(dir) = p.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(p, include_bytes!("../assets/icon-256.png"));
        }
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let icon_line = icon_path
            .as_ref()
            .and_then(|p| p.to_str())
            .map(|s| {
                let esc = s.replace('\'', "''");
                format!("Set-ItemProperty -Path $k -Name 'IconUri' -Value '{esc}';")
            })
            .unwrap_or_default();
        let reg_script = format!(
            "$k = 'HKCU:\\Software\\Classes\\AppUserModelId\\moe.aaru.app'; \
             if (!(Test-Path $k)) {{ New-Item -Path $k -Force | Out-Null }}; \
             Set-ItemProperty -Path $k -Name 'DisplayName' -Value 'Aaru'; \
             Set-ItemProperty -Path $k -Name 'IconBackgroundColor' -Value 'FF0B0B10'; \
             {icon_line}"
        );
        let _ = std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                &reg_script,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
    });
}

/// Send a native Windows Toast Notification (runs hidden PowerShell WinRT call, non-blocking).
pub fn send_windows_toast(title: &str, body: &str, sound: bool) {
    #[cfg(windows)]
    {
        ensure_aumid_registered();
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let t = xml_escape(title);
        let b = xml_escape(body);
        let audio_tag = if sound {
            ""
        } else {
            r#"<audio silent="true"/>"#
        };
        let xml = format!(
            r#"<toast><visual><binding template="ToastGeneric"><text>{t}</text><text>{b}</text></binding></visual>{audio_tag}</toast>"#
        );
        // Single-quoted PowerShell literal: double any single quotes.
        let xml_ps = xml.replace('\'', "''");
        let script = format!(
            "$null = [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]; \
             $null = [Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime]; \
             $doc = New-Object Windows.Data.Xml.Dom.XmlDocument; \
             $doc.LoadXml('{xml_ps}'); \
             $toast = New-Object Windows.UI.Notifications.ToastNotification $doc; \
             $notifier = [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('moe.aaru.app'); \
             $notifier.Show($toast);"
        );

        let _ = std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                &script,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = (title, body, sound);
    }
}

pub fn send_test_notification(sound: bool) {
    send_windows_toast(
        "Aaru · Тест уведомлений",
        "Уведомления работают корректно! Вы будете получать напоминания по выбранным пунктам.",
        sound,
    );
}

pub struct EvalContext {
    pub uid: Option<u32>,
    pub settings: NotificationSettings,
    pub game_running: bool,
    pub russian: bool,
    pub hoyolab: crate::hoyolab::HoYoSnapshot,
    pub events: Vec<crate::events::Event>,
}

pub fn start_background(
    rt: &tokio::runtime::Handle,
    get_ctx: Arc<dyn Fn() -> EvalContext + Send + Sync>,
) {
    let state = Arc::new(Mutex::new(load_state()));
    rt.spawn(async move {
        // Give startup & initial HoYoLAB fetch a moment to settle.
        tokio::time::sleep(Duration::from_secs(18)).await;
        loop {
            let ctx = get_ctx();
            evaluate_and_notify(&ctx, &state);
            tokio::time::sleep(Duration::from_secs(60)).await;
        }
    });
}

enum PendingKind {
    Latch(String),
    Once(String),
}

struct PendingToast {
    kind: PendingKind,
    title: String,
    body: String,
    short_line: String,
}

fn format_grouped_title(count: usize) -> String {
    let n100 = count % 100;
    let n10 = count % 10;
    let word = if (11..=19).contains(&n100) {
        "уведомлений"
    } else if n10 == 1 {
        "уведомление"
    } else if (2..=4).contains(&n10) {
        "уведомления"
    } else {
        "уведомлений"
    };
    format!("Aaru · {count} {word}")
}

fn evaluate_and_notify(ctx: &EvalContext, state_lock: &Mutex<PersistedState>) {
    let cfg = &ctx.settings;
    if !cfg.enabled {
        return;
    }
    if cfg.mute_in_game && ctx.game_running {
        return;
    }
    if is_quiet_hours_now(cfg) {
        return;
    }

    let now_utc = chrono::Utc::now().timestamp();
    let now_local = Local::now();
    let today_str = now_local.format("%Y-%m-%d").to_string();
    let now_mins = now_local.hour() * 60 + now_local.minute();

    let mut st = match state_lock.lock() {
        Ok(g) => g,
        Err(_) => return,
    };

    // Enforce minimum 3-minute cooldown between notifications (without losing pending alerts).
    if st.last_sent_at > 0 && now_utc.saturating_sub(st.last_sent_at) < MIN_COOLDOWN_SECS {
        return;
    }

    let mut dirty = false;
    let mut pending: Vec<PendingToast> = Vec::new();

    // 1. HoYoLAB account-based notifications
    if let Some(uid) = ctx.uid {
        let hl = &ctx.hoyolab;
        let elapsed: i64 = if hl.fetched_at > 0 {
            (now_utc - hl.fetched_at).max(0)
        } else {
            0
        };

        if let Some(note) = &hl.daily_note {
            // Live resin interpolation (1 resin per 480s)
            let max_r = note.max_resin.max(1);
            let live_resin = if note.current_resin >= max_r || note.resin_recovery_secs <= 0 {
                note.current_resin.min(max_r)
            } else {
                let rem = note.resin_recovery_secs.saturating_sub(elapsed).max(0);
                if rem == 0 {
                    max_r
                } else {
                    let missing = ((rem + 479) / 480) as u32;
                    max_r.saturating_sub(missing)
                }
            };

            if cfg.resin_full {
                let k = format!("resin_full:{uid}");
                if live_resin >= max_r {
                    if !st.active_latches.contains(&k) {
                        pending.push(PendingToast {
                            kind: PendingKind::Latch(k),
                            title: "Aaru · Смола заполнена".to_owned(),
                            body: format!("Первородная смола достигла максимума ({live_resin}/{max_r})."),
                            short_line: format!("Смола заполнена ({live_resin}/{max_r})"),
                        });
                    }
                } else if st.active_latches.remove(&k) {
                    dirty = true;
                }
            }
            if cfg.resin_near {
                let thr = cfg.resin_near_threshold.clamp(100, max_r.saturating_sub(1));
                let k = format!("resin_near:{uid}");
                if live_resin < thr {
                    if st.active_latches.remove(&k) {
                        dirty = true;
                    }
                } else if live_resin < max_r && !st.active_latches.contains(&k) {
                    pending.push(PendingToast {
                        kind: PendingKind::Latch(k),
                        title: "Aaru · Смола почти заполнена".to_owned(),
                        body: format!("Накопилось {live_resin}/{max_r} первородной смолы."),
                        short_line: format!("Смола почти полная ({live_resin}/{max_r})"),
                    });
                }
            }

            // Parametric Transformer
            if cfg.transformer_ready && note.transformer_obtained {
                let k = format!("transformer:{uid}");
                let tr_ready =
                    note.transformer_ready || note.transformer_secs.saturating_sub(elapsed) <= 0;
                if tr_ready {
                    if !st.active_latches.contains(&k) {
                        pending.push(PendingToast {
                            kind: PendingKind::Latch(k),
                            title: "Aaru · Преобразователь готов".to_owned(),
                            body: "Параметрический преобразователь восстановился и готов к использованию.".to_owned(),
                            short_line: "Преобразователь готов к использованию".to_owned(),
                        });
                    }
                } else if st.active_latches.remove(&k) {
                    dirty = true;
                }
            }

            // Realm Currency (Home Coin)
            if note.max_home_coin > 0 {
                let max_hc = note.max_home_coin;
                let hc_rem = note.home_coin_recovery_secs.saturating_sub(elapsed).max(0);
                let live_hc = if note.current_home_coin >= max_hc || hc_rem == 0 {
                    max_hc
                } else if note.home_coin_recovery_secs > 0 {
                    let total_missing = max_hc.saturating_sub(note.current_home_coin) as f64;
                    let frac_rem = (hc_rem as f64 / note.home_coin_recovery_secs as f64).clamp(0.0, 1.0);
                    let cur_missing = (total_missing * frac_rem).ceil() as u32;
                    max_hc.saturating_sub(cur_missing)
                } else {
                    note.current_home_coin
                };

                if cfg.home_coin_full {
                    let k = format!("home_coin_full:{uid}");
                    if live_hc >= max_hc {
                        if !st.active_latches.contains(&k) {
                            pending.push(PendingToast {
                                kind: PendingKind::Latch(k),
                                title: "Aaru · Монеты Чайника заполнены".to_owned(),
                                body: format!("Сокровищница Чайника полна ({live_hc}/{max_hc}). Пора собрать монеты!"),
                                short_line: format!("Монеты Чайника заполнены ({live_hc}/{max_hc})"),
                            });
                        }
                    } else if st.active_latches.remove(&k) {
                        dirty = true;
                    }
                }
                if cfg.home_coin_near {
                    let pct = cfg.home_coin_near_pct.clamp(50, 99);
                    let thr = ((max_hc as u64 * pct as u64) / 100) as u32;
                    let k = format!("home_coin_near:{uid}");
                    if live_hc < thr {
                        if st.active_latches.remove(&k) {
                            dirty = true;
                        }
                    } else if live_hc < max_hc && !st.active_latches.contains(&k) {
                        pending.push(PendingToast {
                            kind: PendingKind::Latch(k),
                            title: "Aaru · Монеты Чайника почти заполнены".to_owned(),
                            body: format!("В Чайнике накопилось {live_hc}/{max_hc} монет ({pct}%+)."),
                            short_line: format!("Монеты Чайника почти полны ({live_hc}/{max_hc})"),
                        });
                    }
                }
            }

            // Expeditions finished
            if cfg.expeditions_done {
                let k = format!("expeditions:{uid}");
                let finished_cnt = note
                    .expeditions
                    .iter()
                    .filter(|e| {
                        e.status == "Finished" || e.remained_secs.saturating_sub(elapsed) <= 0
                    })
                    .count();
                if finished_cnt > 0 {
                    if !st.active_latches.contains(&k) {
                        let body = if finished_cnt == 1 {
                            "1 экспедиция завершена и ждёт сбора у Катерины.".to_owned()
                        } else {
                            format!("Завершено экспедиций: {finished_cnt} — можно забрать награды.")
                        };
                        pending.push(PendingToast {
                            kind: PendingKind::Latch(k),
                            title: "Aaru · Экспедиции завершены".to_owned(),
                            body,
                            short_line: format!("Экспедиции завершены ({finished_cnt})"),
                        });
                    }
                } else if st.active_latches.remove(&k) {
                    dirty = true;
                }
            }

            // Daily Commissions / Katheryne reward reminder after configured local time
            if cfg.daily_commissions {
                let remind_mins = parse_hhmm(&cfg.daily_commissions_time).unwrap_or(21 * 60);
                if now_mins >= remind_mins {
                    let unfinished = note.finished_tasks < note.total_tasks;
                    let unclaimed = !note.extra_task_claimed;
                    if unfinished || unclaimed {
                        let k = format!("dailies:{uid}:{today_str}");
                        if !st.sent_once.contains_key(&k) {
                            let (body, short_line) = if unfinished {
                                (
                                    format!(
                                        "Ежедневные поручения выполнены не полностью ({}/{}).",
                                        note.finished_tasks, note.total_tasks
                                    ),
                                    format!("Ежедневные поручения ({}/{})", note.finished_tasks, note.total_tasks),
                                )
                            } else {
                                (
                                    "Ежедневные поручения выполнены (4/4), но награда у Катерины не забрана!".to_owned(),
                                    "Награда за ежедневки не забрана у Катерины".to_owned(),
                                )
                            };
                            pending.push(PendingToast {
                                kind: PendingKind::Once(k),
                                title: "Aaru · Ежедневные поручения".to_owned(),
                                body,
                                short_line,
                            });
                        }
                    }
                }
            }
        }

        // Daily HoYoLAB Check-in available
        if cfg.checkin_available
            && let Some(ci) = &hl.checkin
            && !ci.is_signed
        {
            let k = format!("checkin:{uid}:{today_str}");
            if !st.sent_once.contains_key(&k) {
                pending.push(PendingToast {
                    kind: PendingKind::Once(k),
                    title: "Aaru · Ежедневная отметка HoYoLAB".to_owned(),
                    body: "Доступна сегодняшняя награда в календаре отметок HoYoLAB.".to_owned(),
                    short_line: "Доступна ежедневная отметка HoYoLAB".to_owned(),
                });
            }
        }
    }

    // 2. Game Events notifications
    let end_window_secs = (cfg.event_ending_hours.clamp(1, 168) as i64) * 3600;
    for ev in &ctx.events {
        let title = ev.title(ctx.russian);
        if title.trim().is_empty() {
            continue;
        }
        let ev_key = format!("{}:{}", ev.start, ev.title(false));

        if cfg.event_started && now_utc >= ev.start && now_utc < ev.end && (now_utc - ev.start) <= 86400 {
            let k = format!("ev_start:{ev_key}");
            if !st.sent_once.contains_key(&k) {
                pending.push(PendingToast {
                    kind: PendingKind::Once(k),
                    title: "Aaru · Началось событие".to_owned(),
                    body: format!("Событие «{title}» уже доступно в игре!"),
                    short_line: format!("Началось событие «{title}»"),
                });
            }
        }

        if cfg.event_ending_soon && now_utc >= ev.start && now_utc < ev.end {
            let rem = ev.end - now_utc;
            if rem <= end_window_secs {
                let k = format!("ev_end:{ev_key}");
                if !st.sent_once.contains_key(&k) {
                    let hrs = (rem / 3600).max(1);
                    pending.push(PendingToast {
                        kind: PendingKind::Once(k),
                        title: "Aaru · Событие скоро закончится".to_owned(),
                        body: format!("«{title}» завершится примерно через {hrs} ч."),
                        short_line: format!("«{title}» закончится через ~{hrs} ч."),
                    });
                }
            }
        }
    }

    let dispatch: Option<(String, String)> = if pending.is_empty() {
        None
    } else if pending.len() == 1 || !cfg.group_notifications {
        // Dispatch only the first pending notification; remaining ones wait for the 3-minute cooldown.
        let first = pending.remove(0);
        match first.kind {
            PendingKind::Latch(k) => { st.active_latches.insert(k); }
            PendingKind::Once(k) => { st.sent_once.insert(k, now_utc); }
        }
        st.last_sent_at = now_utc;
        dirty = true;
        Some((first.title, first.body))
    } else {
        // Group all pending notifications into a single clean Windows toast.
        let count = pending.len();
        let mut lines = Vec::with_capacity(count);
        for item in pending {
            match item.kind {
                PendingKind::Latch(k) => { st.active_latches.insert(k); }
                PendingKind::Once(k) => { st.sent_once.insert(k, now_utc); }
            }
            lines.push(format!("• {}", item.short_line));
        }
        st.last_sent_at = now_utc;
        dirty = true;
        Some((format_grouped_title(count), lines.join("\n")))
    };

    if dirty {
        st.sent_once.retain(|_, ts| now_utc - *ts < 60 * 86400);
        save_state(&st);
    }
    drop(st);

    if let Some((title, body)) = dispatch {
        send_windows_toast(&title, &body, cfg.sound);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dnd_overnight_and_daytime_ranges() {
        // Overnight: 23:00 -> 08:00
        let s = parse_hhmm("23:00").unwrap();
        let e = parse_hhmm("08:00").unwrap();
        assert!(is_in_dnd_mins(23 * 60 + 30, s, e));
        assert!(is_in_dnd_mins(2 * 60, s, e));
        assert!(!is_in_dnd_mins(8 * 60, s, e));
        assert!(!is_in_dnd_mins(14 * 60, s, e));

        // Same day: 13:00 -> 15:00
        let ds = parse_hhmm("13:00").unwrap();
        let de = parse_hhmm("15:00").unwrap();
        assert!(is_in_dnd_mins(13 * 60, ds, de));
        assert!(is_in_dnd_mins(14 * 60 + 59, ds, de));
        assert!(!is_in_dnd_mins(15 * 60, ds, de));
        assert!(!is_in_dnd_mins(12 * 60, ds, de));
    }

    #[test]
    fn xml_escape_handles_special_chars() {
        assert_eq!(xml_escape("A & <B> \"C\""), "A &amp; &lt;B&gt; &quot;C&quot;");
    }

    #[test]
    fn grouped_title_pluralization() {
        assert_eq!(format_grouped_title(2), "Aaru · 2 уведомления");
        assert_eq!(format_grouped_title(5), "Aaru · 5 уведомлений");
        assert_eq!(format_grouped_title(11), "Aaru · 11 уведомлений");
        assert_eq!(format_grouped_title(21), "Aaru · 21 уведомление");
    }
}
