//! The planner: pick characters and weapons, say how far each should be taken,
//! and see in total what has to be farmed and how much of it there is already.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::live_data;
use crate::player_data::Roster;
use crate::roster_tab::{
    MORA, add_step, ascension_of, depot_of, guessed_talent_ids, level_of, merge, talent_level,
};
use crate::upgrade_data::{Step, Text, UpgradeData};
use crate::APP_ID;

const STAR_LEVELS: [u32; 6] = [20, 40, 50, 60, 70, 80];

/// Experience items and how much experience each gives.
pub(crate) const CHARACTER_BOOKS: [(u32, u64); 3] = [(104001, 1000), (104002, 5000), (104003, 20000)];
pub(crate) const WEAPON_ORES: [(u32, u64); 3] = [(104011, 400), (104012, 2000), (104013, 10000)];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) enum Goal {
    Character {
        id: u32,
        level: u32,
        ascension: u32,
        talents: [u32; 3],
    },
    Weapon {
        id: u32,
        /// The weapon of the account this is, if it is one of those.
        guid: Option<u64>,
        level: u32,
        ascension: u32,
    },
}

#[derive(Default, Serialize, Deserialize)]
struct Saved {
    goals: Vec<Goal>,
    #[serde(default)]
    overlay: serde_json::Value,
    #[serde(default)]
    percent_mode: bool,
}

pub struct Planner {
    pub(crate) goals: Vec<Goal>,
    pub(crate) percent_mode: bool,
    overlay: serde_json::Value,
    pub(crate) only_missing: bool,
}

fn file_path() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("IRMINSUL_PLANNER_FILE") {
        return Some(path.into());
    }
    Some(crate::storage_dir(APP_ID)?.join("planner.json"))
}

/// What taking something to a goal needs.
#[derive(Default)]
pub(crate) struct Needs {
    /// Items, the mora of the levels included.
    pub(crate) items: BTreeMap<u32, u32>,
    /// Experience of the levels.
    pub(crate) exp: u64,
    /// Whether some step of the way is not known.
    pub(crate) incomplete: bool,
}

/// Where something stands now.
pub(crate) struct Now {
    pub(crate) level: u32,
    pub(crate) ascension: u32,
    pub(crate) talents: [u32; 3],
    /// Whether it is the account's, or counted from the start.
    pub(crate) owned: bool,
}

fn short(count: u64) -> String {
    let trimmed = |value: f64, suffix: &str| {
        let text = format!("{value:.1}");
        format!("{}{suffix}", text.trim_end_matches('0').trim_end_matches('.'))
    };
    if count >= 1_000_000 {
        trimmed(count as f64 / 1_000_000., "M")
    } else if count >= 10_000 {
        trimmed(count as f64 / 1_000., "k")
    } else {
        count.to_string()
    }
}

/// A number with its thousands apart.
pub(crate) fn grouped(count: u64) -> String {
    let digits = count.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            out.push(' ');
        }
        out.push(digit);
    }
    out
}

fn step_into(needs: &mut Needs, step: Option<Step>) {
    match step {
        Some(step) => add_step(&mut needs.items, &step),
        None => needs.incomplete = true,
    }
}

pub(crate) fn character_now(data: &UpgradeData, roster: &Roster, id: u32) -> Now {
    let info = roster
        .characters
        .iter()
        .find(|info| info.avatar_id == id && info.avatar_type == 1);
    match info {
        Some(info) => {
            let mut talents = [1; 3];
            if let Some(depot) = depot_of(data, info) {
                for (index, talent) in [&depot.normal, &depot.skill, &depot.burst]
                    .into_iter()
                    .enumerate()
                {
                    talents[index] = talent_level(info, talent).0;
                }
            } else if let Some(ids) = guessed_talent_ids(info) {
                for (index, skill_id) in ids.into_iter().enumerate() {
                    talents[index] = info.skill_level_map.get(&skill_id).copied().unwrap_or(1);
                }
            }
            Now {
                level: level_of(info),
                ascension: ascension_of(info),
                talents,
                owned: true,
            }
        }
        None => Now {
            level: 1,
            ascension: 0,
            talents: [1; 3],
            owned: false,
        },
    }
}

pub(crate) fn weapon_now(roster: &Roster, guid: Option<u64>) -> Now {
    let item = guid.and_then(|guid| {
        roster
            .items
            .iter()
            .find(|item| item.guid == guid && item.has_equip() && item.equip().has_weapon())
    });
    match item {
        Some(item) => Now {
            level: item.equip().weapon().level,
            ascension: item.equip().weapon().promote_level,
            talents: [1; 3],
            owned: true,
        },
        None => Now {
            level: 1,
            ascension: 0,
            talents: [1; 3],
            owned: false,
        },
    }
}

fn exp_between(table: &[u32], from: u32, to: u32) -> u64 {
    (from..to)
        .filter_map(|level| table.get(level as usize - 1))
        .map(|exp| *exp as u64)
        .sum()
}

pub(crate) fn character_needs(
    data: &UpgradeData,
    live: &live_data::Upcoming,
    id: u32,
    now: &Now,
    level: u32,
    ascension: u32,
    talents: [u32; 3],
) -> Needs {
    let mut needs = Needs::default();
    let embedded = data.avatars.get(&id);
    let new = live.characters.iter().find(|c| c.id == id);

    for step in now.ascension + 1..=ascension {
        let cost = match (embedded, new) {
            (Some(avatar), _) => avatar
                .promotions
                .get(step as usize)
                .map(|promotion| promotion.cost.clone()),
            (None, Some(new)) => new.ascension_steps.get(step as usize - 1).cloned(),
            _ => None,
        };
        step_into(&mut needs, cost);
    }

    let depot = embedded.and_then(|avatar| data.depots.get(&avatar.default_depot));
    for (index, target) in talents.into_iter().enumerate() {
        for from in now.talents[index]..target {
            let cost = match (depot, new) {
                (Some(depot), _) => [&depot.normal, &depot.skill, &depot.burst][index]
                    .upgrades
                    .get(from as usize - 1)
                    .cloned(),
                (None, Some(new)) => new.talent_steps.get(from as usize - 1).cloned(),
                _ => None,
            };
            step_into(&mut needs, cost);
        }
    }

    needs.exp = exp_between(&data.avatar_exp, now.level, level);
    if needs.exp > 0 {
        *needs.items.entry(MORA).or_default() += (needs.exp / 5) as u32;
    }
    needs
}

pub(crate) fn weapon_needs(
    data: &UpgradeData,
    live: &live_data::Upcoming,
    id: u32,
    now: &Now,
    level: u32,
    ascension: u32,
) -> Needs {
    let mut needs = Needs::default();
    let embedded = data.weapons.get(&id);
    let new = live.weapons.iter().find(|w| w.id == id);
    let rarity = embedded
        .map(|weapon| weapon.rarity)
        .or_else(|| new.map(|new| new.rarity))
        .unwrap_or(5);

    for step in now.ascension + 1..=ascension {
        let cost = match (embedded, new) {
            (Some(weapon), _) => weapon
                .promotions
                .get(step as usize)
                .map(|promotion| promotion.cost.clone()),
            (None, Some(new)) => new.ascension_steps.get(step as usize - 1).cloned(),
            _ => None,
        };
        step_into(&mut needs, cost);
    }

    if let Some(table) = data.weapon_exp.get(&rarity) {
        needs.exp = exp_between(table, now.level, level);
    }
    if needs.exp > 0 {
        *needs.items.entry(MORA).or_default() += (needs.exp / 10) as u32;
    }
    needs
}

/// Name, picture and rarity of what a goal is about.
pub(crate) struct Subject {
    pub(crate) name: Text,
    pub(crate) icon: String,
    pub(crate) rarity: u32,
    /// Not out yet.
    pub(crate) upcoming: bool,
}

pub(crate) fn character_subject(data: &UpgradeData, live: &live_data::Upcoming, id: u32) -> Option<Subject> {
    if let Some(avatar) = data.avatars.get(&id) {
        return Some(Subject {
            name: avatar.name.clone(),
            icon: avatar.icon.clone(),
            rarity: avatar.rarity,
            upcoming: false,
        });
    }
    live.characters.iter().find(|c| c.id == id).map(|c| Subject {
        name: c.name.clone(),
        icon: c.icon.clone(),
        rarity: c.rarity,
        upcoming: !live.is_released_character(id),
    })
}

pub(crate) fn weapon_subject(data: &UpgradeData, live: &live_data::Upcoming, id: u32) -> Option<Subject> {
    if let Some(weapon) = data.weapons.get(&id) {
        return Some(Subject {
            name: weapon.name.clone(),
            icon: weapon.icon.clone(),
            rarity: weapon.rarity,
            upcoming: false,
        });
    }
    live.weapons.iter().find(|w| w.id == id).map(|w| Subject {
        name: w.name.clone(),
        icon: w.icon.clone(),
        rarity: w.rarity,
        upcoming: !live.is_released_weapon(id),
    })
}

/// The items with how many there are and how many are needed, in rows that
/// fit the width, red where there are too few.
pub(crate) struct Family {
    /// The lowest rarity first.
    pub(crate) ids: Vec<u32>,
    /// What making one of each costs in mora; the first is not made.
    pub(crate) mora: Vec<u32>,
}

/// The chains there are: those of the data built in, and the new ones that
/// only the upcoming content has.
pub(crate) fn families(data: &UpgradeData, live: &live_data::Upcoming) -> Vec<Family> {
    let made_from: HashMap<u32, (u32, u32)> = data
        .recipes
        .iter()
        .map(|recipe| (recipe.result, (recipe.input, recipe.mora)))
        .collect();
    let next: HashMap<u32, u32> = data
        .recipes
        .iter()
        .map(|recipe| (recipe.input, recipe.result))
        .collect();
    let heads: BTreeSet<u32> = data
        .recipes
        .iter()
        .map(|recipe| recipe.input)
        .filter(|input| !made_from.contains_key(input))
        .collect();
    let mut families = Vec::new();
    for head in heads {
        let mut ids = vec![head];
        let mut mora = vec![0];
        let mut current = head;
        while let Some(&result) = next.get(&current) {
            if ids.len() > 8 {
                break;
            }
            ids.push(result);
            mora.push(made_from[&result].1);
            current = result;
        }
        if ids.len() >= 2 {
            families.push(Family { ids, mora });
        }
    }
    let mut known: HashSet<u32> = families.iter().flat_map(|f| f.ids.iter().copied()).collect();
    for chain in live
        .characters
        .iter()
        .flat_map(|c| &c.chains)
        .chain(live.weapons.iter().flat_map(|w| &w.chains))
    {
        if chain.iter().any(|id| known.contains(id)) {
            continue;
        }
        known.extend(chain.iter().copied());
        families.push(Family {
            ids: chain.clone(),
            // What the new ones cost to craft is not known.
            mora: vec![0; chain.len()],
        });
    }
    families
}

/// What crafting can and cannot do for a family.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Craft {
    /// How many of each are made, in the order of the family.
    pub(crate) crafted: Vec<u64>,
    /// What is still missing of the lowest, which cannot be made.
    pub(crate) farm: u64,
    /// What the crafting costs in mora.
    pub(crate) mora: u64,
}

/// Works from the top down: what is missing of a rarity has to be made of the
/// one below, three for each.  What is left over of a lower rarity cannot be
/// made into a lower one, nor does a higher one help with a lower need.
pub(crate) fn solve(family: &Family, need: impl Fn(u32) -> u64, have: impl Fn(u32) -> u64) -> Craft {
    let count = family.ids.len();
    let mut crafted = vec![0; count];
    let mut demand = 0u64;
    let mut farm = 0;
    for index in (0..count).rev() {
        let id = family.ids[index];
        let short = (need(id) + demand).saturating_sub(have(id));
        if index == 0 {
            farm = short;
        } else {
            crafted[index] = short;
            demand = short * 3;
        }
    }
    let mora = crafted
        .iter()
        .zip(&family.mora)
        .map(|(crafted, mora)| crafted * *mora as u64)
        .sum();
    Craft { crafted, farm, mora }
}

const CELL: f32 = 72.;
const GAP: f32 = 8.;

/// How much of a chain of materials is there, from 0 to 1: of everything that
/// has to be farmed of the lowest rarity for what is needed, how much is not to
/// be farmed any more, what is on hand and crafting being counted.  Counted in
/// the lowest rarity, as three of one rarity make one of the next.
pub(crate) fn family_percent(
    family: &Family,
    need: impl Fn(u32) -> u64 + Copy,
    have: impl Fn(u32) -> u64 + Copy,
) -> f32 {
    let mut required = 0u64;
    let mut weight = 1u64;
    for id in &family.ids {
        required += need(*id) * weight;
        weight *= 3;
    }
    if required == 0 {
        return 1.;
    }
    let farm = solve(family, need, have).farm;
    (required.saturating_sub(farm)) as f32 / required as f32
}

/// The rarity that stands for the chain: the highest one that is needed.
pub(crate) fn chain_top(family: &Family, need: impl Fn(u32) -> u64) -> u32 {
    family
        .ids
        .iter()
        .rev()
        .copied()
        .find(|id| need(*id) > 0)
        .unwrap_or(*family.ids.last().unwrap_or(&0))
}

/// A chain as one picture, with how much of it there is in per cent.

impl Planner {
    pub fn load() -> Self {
        let saved: Saved = file_path()
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            goals: saved.goals,
            percent_mode: saved.percent_mode,
            overlay: saved.overlay,
            only_missing: false,
        }
    }

    pub(crate) fn save(&self) {
        let Some(path) = file_path() else {
            return;
        };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let saved = Saved {
            goals: self.goals.clone(),
            overlay: self.overlay.clone(),
            percent_mode: self.percent_mode,
        };
        let temp = path.with_extension("json.tmp");
        if let Ok(bytes) = serde_json::to_vec(&saved)
            && std::fs::write(&temp, bytes).is_ok()
        {
            let _ = std::fs::rename(&temp, &path);
        }
    }

    /// Total materials needed across all active goals for `roster`.
    pub fn needs_total(&self, roster: &Roster) -> Option<BTreeMap<u32, u32>> {
        if self.goals.is_empty() {
            return None;
        }
        let data = crate::upgrade_store::data();
        let live = live_data::current();
        let mut totals = BTreeMap::new();
        for goal in &self.goals {
            let needs = match goal {
                Goal::Character {
                    id,
                    level,
                    ascension,
                    talents,
                } => {
                    let now = character_now(data, roster, *id);
                    character_needs(data, &live, *id, &now, *level, *ascension, *talents)
                }
                Goal::Weapon {
                    id,
                    guid,
                    level,
                    ascension,
                } => {
                    let now = weapon_now(roster, *guid);
                    weapon_needs(data, &live, *id, &now, *level, *ascension)
                }
            };
            merge(&mut totals, &needs.items);
        }
        Some(totals)
    }
}

/// The ascension a level goes with.  Passing a star lights it; on the star it
/// is lit only if `ascension` says so, since a character at level 80 may or
/// may not have taken its sixth ascension yet.
fn ascension_for(level: u32, ascension: u32) -> u32 {
    let passed = STAR_LEVELS.iter().filter(|star| **star < level).count() as u32;
    if STAR_LEVELS.contains(&level) && ascension == passed + 1 {
        passed + 1
    } else {
        passed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::upgrade_store;

    fn fresh() -> Now {
        Now {
            level: 1,
            ascension: 0,
            talents: [1; 3],
            owned: false,
        }
    }

    #[test]
    fn a_character_taken_to_the_top_needs_what_the_game_says() {
        let data = upgrade_store::data();
        let live = live_data::Upcoming::default();
        let (id, _) = data
            .avatars
            .iter()
            .find(|(_, avatar)| avatar.name.en == "Venti")
            .unwrap();
        let needs = character_needs(data, &live, *id, &fresh(), 90, 6, [10, 10, 10]);
        assert!(!needs.incomplete);
        assert_eq!(needs.exp, 8_362_650);
        // 420k for the ascensions, three talents of 1.6525M each, and the levels.
        assert_eq!(needs.items[&MORA], 420_000 + 3 * 1_652_500 + 8_362_650 / 5);
        // One Crown of Insight per talent.
        assert_eq!(needs.items[&104319], 3);
    }

    #[test]
    fn nothing_is_needed_when_the_goal_is_reached() {
        let data = upgrade_store::data();
        let live = live_data::Upcoming::default();
        let (id, _) = data.avatars.iter().find(|(_, a)| a.name.en == "Venti").unwrap();
        let now = Now {
            level: 90,
            ascension: 6,
            talents: [10; 3],
            owned: true,
        };
        let needs = character_needs(data, &live, *id, &now, 90, 6, [10, 10, 10]);
        assert!(needs.items.is_empty());
        assert_eq!(needs.exp, 0);
    }

    #[test]
    fn a_five_star_weapon_taken_to_the_top() {
        let data = upgrade_store::data();
        let live = live_data::Upcoming::default();
        let (id, _) = data
            .weapons
            .iter()
            .find(|(_, weapon)| weapon.name.en == "Aquila Favonia")
            .unwrap();
        let needs = weapon_needs(data, &live, *id, &fresh(), 90, 6);
        assert!(!needs.incomplete);
        assert_eq!(needs.exp, 9_064_450);
        assert_eq!(needs.items[&MORA], 225_000 + 906_445);
    }

    #[test]
    fn stars_light_up_as_they_are_passed() {
        assert_eq!(ascension_for(1, 0), 0);
        assert_eq!(ascension_for(19, 3), 0);
        // On a star, only if it was taken.
        assert_eq!(ascension_for(20, 0), 0);
        assert_eq!(ascension_for(20, 1), 1);
        assert_eq!(ascension_for(21, 1), 1);
        assert_eq!(ascension_for(70, 4), 4);
        assert_eq!(ascension_for(80, 6), 6);
        // The top needs all six.
        assert_eq!(ascension_for(90, 0), 6);
    }

    fn gems() -> Family {
        Family {
            ids: vec![1, 2, 3, 4],
            mora: vec![0, 300, 900, 2700],
        }
    }

    #[test]
    fn everything_missing_goes_down_to_the_lowest_rarity() {
        let need = |id: u32| if id == 4 { 6 } else { 0 };
        let craft = solve(&gems(), need, |_| 0);
        // Six of the top need 18 below, 54 below that, and 162 of the lowest.
        assert_eq!(craft.crafted, vec![0, 54, 18, 6]);
        assert_eq!(craft.farm, 162);
        assert_eq!(craft.mora, 54 * 300 + 18 * 900 + 6 * 2700);
    }

    #[test]
    fn what_is_on_hand_in_a_higher_rarity_does_not_help_a_lower_need() {
        // Ten of the lowest are needed; five of the top are on hand.
        let craft = solve(&gems(), |id| if id == 1 { 10 } else { 0 }, |id| if id == 4 { 5 } else { 0 });
        assert_eq!(craft.farm, 10);
        assert!(craft.crafted.iter().all(|count| *count == 0));
    }

    #[test]
    fn lower_rarities_on_hand_are_crafted_up() {
        // Six of the top are needed and 18 of the one below are on hand.
        let craft = solve(&gems(), |id| if id == 4 { 6 } else { 0 }, |id| if id == 3 { 18 } else { 0 });
        assert_eq!(craft.farm, 0);
        assert_eq!(craft.crafted, vec![0, 0, 0, 6]);
        assert_eq!(craft.mora, 6 * 2700);
    }

    #[test]
    fn the_chains_of_the_game_are_found() {
        let list = families(upgrade_store::data(), &live_data::Upcoming::default());
        let gems = list.iter().find(|f| f.ids.contains(&104162)).unwrap();
        assert_eq!(gems.ids, vec![104161, 104162, 104163, 104164]);
        assert_eq!(gems.mora, vec![0, 300, 900, 2700]);
        // Talent books are crafted the same way.
        let books = list.iter().find(|f| f.ids.contains(&104366)).unwrap();
        assert_eq!(books.ids, vec![104365, 104366, 104367]);
        assert_eq!(books.mora, vec![0, 175, 550]);
    }

    #[test]
    fn numbers_are_shortened_and_grouped() {
        assert_eq!(short(23_813_567), "23.8M");
        assert_eq!(short(1_500_000), "1.5M");
        assert_eq!(short(12_500), "12.5k");
        assert_eq!(short(9_999), "9999");
        assert_eq!(grouped(23_813_567), "23 813 567");
        assert_eq!(grouped(12), "12");
    }
}
