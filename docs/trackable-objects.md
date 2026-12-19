# Trackable Map Objects — Complete Lists

Source: all official interactive map marker types (821 types, groups, and point counts taken from `src/data/map_labels.json` and `map_points.json.gz`). Map `refresh` field: `24` = resets every 24h, `72` = resets every 72h, `0` = map provides no reset interval. Everything else (ore/wood respawn intervals, quests, events) comes from game knowledge; unverified items are marked "verify".

Column **"Traffic visibility"**:
- **YES** — confirmed from packet logs.
- **LIKELY** — expected to behave like chests, not yet verified.
- **NO DATA** — not yet investigated in packet captures.

## Part 1. One-Time Collectibles (Permanent State)

### 1.1. Chests and Open-World Rewards
| Item | Labels (id) | Points | Traffic visibility | App status |
|---|---|---|---|---|
| 5 Chest Tiers (Common, Exquisite, Precious, Luxurious, Remarkable) | 17, 44, 45, 46, 269 | 4,000 | YES: chest gadget arrives closed (`101`) within ~100 m; opened chests are not sent (non-overworld scenes occasionally send `102`) | Overworld: tracker + coverage. Other maps: `chest_watch` |
| Mora Chests ("Experience"): Wooden, Stone, Fontaine, Natlan, Gravel, Nod-Krai, Lunar, Snezhnaya | 129, 359, 366, 596, 329, 723, 819, 838 | ~2,260 | LIKELY: same chest gadgets | Not tracked |
| Secret Rooms: Tribal Secret Spaces, Stashes, Noble Treasury, Shadow Realm Vault, Secret Hall of Worlds | 639, 724, 792, 839, 793 | 21 | NO DATA | Not tracked |
| Buried/Hidden: Buried Chest, Sealed Chest, Sand Pile, Dendro Pile, Rock | 69, 75, 439, 416, 884 | ~540 | LIKELY | Not tracked |

### 1.2. Valuables ("Valuable Items" Group)
All collected once permanently per account.

| Item | id | Points |
|---|---|---|
| Anemoculus | 5 | 66 |
| Geoculus | 6 | 131 |
| Electroculus | 194 | 181 |
| Dendroculus | 403 | 271 |
| Hydroculus | 508 | 271 |
| Pyroculus | 626 | 271 |
| Lunoculus | 694 | 271 |
| Cryoculus | 833 | 230 |
| Crimson Agate | 141 | 80 |
| Shadowfall | 834 | 73 |
| Key Sigils I–V | 320, 325, 326, 327, 328 | 62 |
| Lumenspar | 357 | 83 |
| Sacred Seal | 429 | 108 |
| Radiant Spincrystal | 356 | 159 |
| Archaic Stone | 184 | 9 |
| Plume of Purifying Light | 470 | 36 |
| Spirit Carp | 554 | 50 |
| Mnemonic Cluster | 791 | 30 |
| Chess Pieces, Device, Slate | 458, 466, 465 | 18 |
| Udumbara, Khvarena Inscription Fragment | 471, 472 | 10 |
| Conches (Echoing, Phantasmal), Treasure Map, Voucher | 182, 362, 383, 555, 271 | 0 (no points) |

Traffic visibility: Oculi and similar collectibles arrive as gadgets (`7xxxxxxx`). Collection is inferred when the gadget is no longer sent (same as chests). Collected oculi also increment the item counter in `cmd 7608`.

### 1.3. "Puzzle Treasures" (Group 186, 141 types, ~3,500 points)
One-time rewards for solving puzzles or defeating challenges. Possible exceptions noted below.

| Subgroup | Types (id) | Points |
|---|---|---|
| Shrines of Depths | Mondstadt 8, Liyue 9, Inazuma 212, Sumeru 411, Fontaine 509, Natlan 577, Borderland 703, Snezhnaya 835 | ~75 |
| **Seelies** | Seelie 18 (534 pts), Electro Seelie 205 (82), Warming Seelie 148 (33) | 649 |
| Challenges | Time Trial 64 (756), Unique Enemy 79 (149), Elemental Monument 70 (227), Torch Puzzle 71 (106), Mini-Puzzles 77 (855), Light Plates 231 (6), Totem 647 (12) | ~2,100 |
| Mechanisms | Pressure Plate 67, Windmill 65, Large/Small Rock Piles 72/73, Relay Stones 230, Probes 258, Sword Hilt 259, Storm Barrier 83, Cubes 216, Pneumousia 499, Airship 520 | ~330 |
| Floating/Slimes | Bloatty Floatty 68, Floating Anemo Slime 66, Geogranum 76, Illusion 270 | ~140 |
| Regional (Sumeru, Fontaine, Natlan, Nod-Krai) | Sumeru 369, Unique Stones 353, Withering 354, Primal Obelisk 444, and 445–448, 460–464, 473–485, 542–562, 576–588 | ~1,000 |
| Other | Local Legend 547, Buried Chest 69, Ancient Rime 155 | ~50 |

Exceptions (may respawn, verify): Harvestable Plant 74, Bloatty Floatty 68, Geogranum 76.

Traffic visibility: YES for several (Time Trial: gadget `70350093` state `202`; Elemental Monument; Seal Location: `70590044–48` state `201`). Seelie gadget is likely `70710010`; completion follows the same "nearby, gadget absent" logic as chests.

### 1.4. Waypoints & Unlockables
Unlocked once: Statues of The Seven (2), Teleport Waypoints (3), Domains (154), regional waypoints (693, 518, 761, etc.), Obelisks, Phase Gates (253, 322), Viewpoints (85), Seelie Courts (147), and misc terrain markers. NO DATA; unlocked status is sent in the login waypoint packet (not yet decoded).

### 1.5. Other One-Time Finds ("Experience")
One-time pickups & interactions: Books 111, Recipes 112, Ancient Flower 828, Amber 361, Aranara 395/424, Seal Locations I–V (260, 321, 332, 330, 331), Bake-Danuki 264, Unusual Hilichurl 87, Eight Stone Tablets 156, Three Boxes 159, Mysterious Carvings 268, Keys/Tokens/Fragments (574, 575, 601, 602, 640–642, 664, 672–735, 760, 763, 766–767, 789, 794–795, 825, 842, 884), Reward Interactions 317, Interactive Text 453, World Quests 52.

### 1.6. Quests (Non-Map Markers)
One-time: Archon/Story Quests, World Quests (marker 52, ~650 points), Events, Achievements (`AchievementAllDataNotify`, already decoded), Teapot Gift Sets, Battle Pass rewards.

## Part 2. Respawning / Timed Objects

| Item | Interval | Labels | Points | Traffic visibility |
|---|---|---|---|---|
| Enemies (Common, Elite) | 24h (per map) | Group 50: 112 types | ~15,000 | YES: arrive as monsters; disappear on death |
| Bosses (Weekly) | Weekly (verify) | 132–138, 157, 181, etc. | ~60 | NO DATA |
| Local Specialties | 72h (per map) | Group 10: 63 types | ~5,000 | YES: gather gadgets (`7052xxxx`, `7054xxxx`), stateless |
| Ores | ~3 days (verify) | 15, 16, 80, 139, 142, 172, 202, 507, 702 | ~5,800 | YES: gather gadgets |
| Plants & Ingredients | 1–2 days (verify) | Group 60: 65 types | ~25,000 | YES: gather gadgets |
| Wood | 1+ day (verify) | Group 173: 33 types | ~12,000 | LIKELY |
| Wildlife | On area reload | Group 273: 121 types | ~7,000 | YES: gadgets `70290xxx` |
| Fishing Spots | Unlimited | Group 232: 60 types | ~600 | Not needed |
| Investigation Spots ("Experience"): Artifacts 114, Mora 127, Food 130, Weapons 223, Ore 224, etc. | Varies | ~7,000 | LIKELY |
| Ley Line Blossoms 572 | On trigger; daily cap | 265 | YES: gadget present until triggered |
| Campfires, Torches, Braziers, Cooking Pots 144–146 | On reload (verify) | ~290 | NO DATA |
| Merchants 171 | Shop refresh | 128 | NO DATA |
| Domains 154 | Daily / weekly | 74 | Tracked by counters, not markers |

### Periodic Quests & Resets
Daily Commissions (04:00 server time), Weekly Bosses & Domain rewards (Monday 04:00), Parametric Transformer (weekly), Spiral Abyss (1st & 16th), Imaginarium Theater (monthly), Teapot & Ley Line daily rewards.

## Currently Tracked
- Overworld chests (tracker + coverage) and chests on sub-maps (`chest_watch`: sent by game → closed; opened / state `102` / walked within radar radius without seeing it → opened).
- Everything else on the map is marked manually.

## Packet Traffic Summary
- Each world object arrives as a gadget with an 8-digit `gadget_id`, `group_id`, `config_id`, and `state` (`101`, `102`, `201`–`204`, `300`–`302`, `902`).
- States: `101` chest closed, `102` opened, `201` standard mechanism, `202` time trial, `203` day/night switch, `301/302` triangular mechanisms.
- Monsters, NPCs, and Seelies use separate packets; `census-<date>.log` records full entity censuses for diagnostics.
