# Quest, Challenge, and Event Tracking Logic (Design Notes)

Status as of 2026-11-08: maps currently enable **chests only**. Other trackers are implemented behind `EXTRA_MARKS = false` in `src/monitor.rs` (code and data are in place and can be toggled with one line). All analysis was performed on logs under `%APPDATA%\Aaru\data\log\` (`census-*.log`, `track-*.log`, `probe-raw-*.log`) and `debug\timeline-*.log`.

## 0. Overview
- **Traffic**: KCP game packets decrypted with the session key (`session_key.bin`). Mid-session attach advances KCP to the first observed segment (`skip_to` in `vendor/auto-artifactarium/src/kcp.rs`); `GameCommand.from_client` separates client vs. server commands.
- **Commands** (2026-11 patch; IDs shift with game updates): `20584` player position every 6s (field 13 = yaw, field 14 = position); `24007`/`5791` client movement (for map display only, not inference); `4469` scene entities appear (gadgets: id, group, config, state); `20297` gadget interaction (`kind 3` = chest); `7608` item delta (only applied when full inventory is loaded); `27748` enter scene; `26942` teleport (waypoint id); `897` full quest list on login; `26691` story update; `24303` quest step (`id`, `state 1..4`, `story`); `4955` step variables.
- **Coordinates**: map pixel = `(-s * z + a, -s * x + b)`; overworld: `s = 1, a = -750, b = 2321`. Official map pins can be offset by ~12–30 px from actual entities; matching uses both nearest entity and group centroid with a 14–32 px tolerance.
- **Observation rule**: the server only sends uncompleted objects. Streaming radius is ~100–130 m while moving (190–260 m for many types), up to ~580 m on scene entry; some types stream from anywhere (`70800xxx`, `70620xxx`, `70950xxx`, `73122xxx`), while single oculus `70520017` only streams within ~30 m.
- **Safety rule**: "not sent" is treated as completed **only** for types known to stream at that distance. Any object sent later immediately reverts its marker back to uncompleted (always trust the game server).

## 1. Chests (Enabled)
- **Overworld**: `chests.rs` (tracker: chest gadget → found; opened via `20297 kind 3` and `7608` rewards within a 3s window) + `coverage.rs` (walked nearby, no chest sent → likely opened).
- **Sub-maps (Enkanomiya, etc.)**: `chest_watch.rs`. Chest sent → closed; state `102` or interaction → opened; passed within radar radius twice (three times at far range) without receiving it → opened. Radar radius is configurable (`40–130 m`) and adapts to observed scene streaming range.
- **Unseen chest opened on late attach**: matched to the nearest unopened chest of the same tier within 14 m horizontal / 25 m vertical of the player (`chests::chest_by_player`).

## 2. Oculi & Seelies (`object_watch.rs`, Disabled)
- Mapping between game object types and map labels uses seed entries (Seelie `70710010`; local oculus `70520017`; global `70800004/08/09/07`) plus position-based learning (≥ 4 observations, ≥ 80% agreement).
- Streaming class (`Local` / `Bulk` / `Anywhere`) is inferred from first-appearance distances. "Absent on scene entry" checks run only for `Bulk`/`Anywhere` within 420 m; never for `Local` oculi.
- Seelie Court (`70710006/07`) state `203` = completed; matched to Seelie markers within 16 px.

## 3. Puzzles & Challenges (`puzzle_watch.rs`, Disabled)
- Puzzle objects and reward chests share the same `group_id`. Marked completed when the chest is opened or when a non-`101` reward chest spawns ≥ 4s after the rest of the group while the player is within 50 m.
- Matched to the unique nearest marker in Group `186` ("Puzzle Treasures") within 32 px (second nearest must be > 1.5× farther).
- Completed states: elemental monuments/pillars `70900007` state `201` (uncompleted `901`), Seelie Court `203`, orbs `70360008` state `203`; other puzzles (rocks, torches, time trials) disappear from streaming → verified by absence across two consecutive reports.
- Rollback: if objects reappear at a marker marked by absence, the mark is cleared.
- Gatherables: item delta `+1..3` with full inventory + matching English marker name within 8 m → marked collected for the label's `refresh` duration (72h assumed for ores).

## 4. Quests (`quest_watch.rs`, Disabled)
- Login list (`cmd 897`): story with steps; all steps `3` = finished; any step `2` = active; no steps = offered. Updates via `26691` (full story) and `24303` (single step).
- Marker → story mapping stored in `src/data/quest_markers.json` (~68 of 647 markers mapped via normalized names from official map info + Dimbreath AnimeGameData + Project Amber).
- Single-step updates (`24303` without `26691`) do not mark completion.

## 5. Diagnostics
- `census-<date>.log`: gadgets (scene, entity, id, group, config, state, position) and `quest`/`story`/`queststory` lines.
- `track-<date>.log`: position reports (scene, position, yaw, floor, map).
- `commands in 20 s` in debug timeline: per-opcode packet counters.

## 6. Re-enabling Extra Trackers
1. Set `EXTRA_MARKS = true` in `src/monitor.rs`.
2. Restrict manual marks to one-time collectibles only (see Section 7).

## 7. Manual Map Marks
- Only permanent one-time collectibles (oculi, chests, puzzles, one-time finds) can be manually marked as collected. Respawning objects (enemies, plants, ores, specialties, wood, wildlife, fish, investigation spots) are excluded.
