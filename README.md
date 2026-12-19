# Aaru

> Aaru is a fork of [konkers/irminsul](https://github.com/konkers/irminsul), the original packet-capture exporter for Genshin Impact. The original project is licensed under the MIT License, and the license file is kept in this repository.

Aaru reads Genshin Impact's network traffic passively (packet capture, no screen scanning or memory injection) and turns it into a modern **Tauri v2** desktop companion with an **Obsidian Monochrome** interface: [Genshin Optimizer](https://frzyc.github.io/genshin-optimizer/) GOOD export, HoYoLAB dashboard, Wish History & luck analytics, character/weapon/material browser, farming planner, interactive map with in-game HUD overlays, and native Windows notifications.

Nothing is injected into the game and no game files are modified.

## Features

### Hub & HoYoLAB Integration
- **Game Version & Capture Status**: live packet-capture status, session key UID binding (highlights key mismatch across accounts with one-click switching), HoYoLAB link status, and Wish Key freshness pill.
- **Resin & Endgame Trackers**: Original Resin with live `+1` and `200/200` countdowns, Condensed / Fragile / Transient Resin counts, Spiral Abyss, Imaginarium Theater, and Stygian Onslaught.
- **Expeditions & Daily Notes**: active/completed expeditions, Daily Commissions, Realm Currency, Parametric Transformer, and Weekly Boss discounts.
- **HoYoLAB Daily Check-In**: 5-day reward strip with manual and automatic daily check-in.
- **Active Events & Quick Summary**: shortest-to-longest active events list and compact Achievements + Planner overview.

### Wishes & Luck Analytics
- **Active Banners** strip with live countdown timers.
- **Wish History** in Grid and Table views with lazy loading (`IntersectionObserver`), sticky search/filter/sort toolbar, and floating **↑ Top** button.
- **6 Analytics Metrics**: Median & Mean 5★ Pity, Effective Limited 5★ Cost, 50/50 Win Rate & Streak, Early 5★ Rate, Percentile Luck Index, and Pity Distribution Histogram.
- **Import & Export**: UIGF v2/v3/v4 (**StarDB** with synthetic ID collision handling), native **Paimon.moe** backup JSON, duplicate-free merging, and direct in-game Wish URL capture (with an in-game top-center Dynamic Pill confirmation).

### Characters, Weapons, Materials & Planner
- **Characters & Weapons**: element and weapon-type filters, keyboard `↑ / ↓` navigation, level & refinement (`R1–R5`) stat/passive preview with highlighted scaling values, and `Beta` tab for upcoming characters and weapons.
- **Materials & Farming Planner**: combined level + ascension slider, total requirements summary, and **Show on Map** buttons jumping directly to specialties, enemies, bosses, or specific domains.
- **GOOD Export & Achievements**: export characters, weapons, artifacts, and materials in [GOOD](https://frzyc.github.io/genshin-optimizer/#/doc) format to clipboard or file, plus achievement tracking and sync.

### Interactive Map & In-Game Overlays
- **Official Interactive Map**: all regions, multi-level underground maps (`G / B1 / B2`), domain drop schedules, and regional tile pre-downloading.
- **Farming Route Planner**: teleport-aware multi-stage farming routes with step-by-step navigation.
- **In-Game HUD Overlays**: sync progress popup, live loot feed, Nearby Tracker with minimap-calibrated directional arrows, route mini-widget, map overlay, and big-map (`M`) marker alignment.
- **Edit Mode (`Caps Lock`)**: tap to toggle the map overlay; hold to drag, resize, and configure all HUD popups with saved positions.
- **3 Chest States + Run History**: opened/verified-missing chests are hidden, unverified chests are dimmed, and server-confirmed chests are highlighted.

### Windows Notifications & Auto-Updates
- **Native Windows Toast Notifications**: configurable per-category alerts (Resin near/full, HoYoLAB check-in, Parametric Transformer, Realm Currency near/full, completed Expeditions, Daily Commissions reminder at a chosen local time, and Event start/ending soon), automatic **notification grouping**, 3-minute anti-spam cooldown, and **Do Not Disturb** quiet hours.
- **Auto-Update**: automatic checks via GitHub Releases with optional background download, PE header verification, atomic `aaru.exe` replacement, and one-click restart.
- **System Tray & Single-Instance**: double-click LMB to restore from tray, optional minimize-to-tray, and close confirmation modal.

## Requirements

- Windows 10 (version 1809 or newer) or Windows 11, 64-bit
- Administrator rights (needed to capture local game traffic via `pktmon`)
- [Microsoft Visual C++ Redistributable (x64)](https://aka.ms/vs/17/release/vc_redist.x64.exe)
- Internet access for map tiles, icons, live game data, and HoYoLAB sync
- Optional: [Npcap](https://npcap.com/#download) (only if running with `--capture-backend pcap`)

Aaru is distributed as a single standalone `aaru.exe`. Profiles, settings, and caches are stored in `%APPDATA%\Aaru`.

## Getting Started

1. Download `aaru.exe` from the [latest release](https://github.com/Neiroromo/Aaru/releases/latest).
2. Run it and accept the administrator prompt.
3. Start Genshin Impact (or use the built-in launcher) so Aaru captures the login handshake.
4. Once synced, all tabs populate automatically with your live account data.

## Command-Line Options

- `--capture-backend <pktmon|pcap>` (`-b`): `pktmon` is the default and requires no driver; `pcap` requires Npcap and a build with the `pcap` feature
- `--no-admin`: skip the automatic elevation prompt

## Building

```bash
cargo build --release
```

A network connection is required during the build to fetch game metadata.

## License

MIT License, as in the original project. See [LICENSE](LICENSE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
