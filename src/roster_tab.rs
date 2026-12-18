//! Pure roster helpers (character/weapon stat decoding, talent levels,
//! upgrade step accumulation) shared by the Tauri backend and unit tests.

use std::collections::BTreeMap;

use crate::player_data::{AvatarInfo, Item};
use crate::upgrade_data::{self as ud, Step, UpgradeData};

pub(crate) const MORA: u32 = 202;

/// A count for a small place: from a thousand on, rounded and shortened
/// (1.2k, 23.8M).
pub(crate) fn compact(count: u64) -> String {
    let trimmed = |value: f64, suffix: &str| {
        let text = format!("{value:.1}");
        format!("{}{suffix}", text.trim_end_matches('0').trim_end_matches('.'))
    };
    if count >= 1_000_000 {
        trimmed(count as f64 / 1_000_000., "M")
    } else if count >= 1_000 {
        trimmed(count as f64 / 1_000., "k")
    } else {
        count.to_string()
    }
}

/// The game's name for an element, how it is shown, and its RGB colour.
pub(crate) fn element(game_name: &str, russian: bool) -> (&'static str, (u8, u8, u8)) {
    let (en, ru, color) = match game_name {
        "Fire" => ("Pyro", "Пиро", (0xff, 0x6b, 0x4a)),
        "Water" => ("Hydro", "Гидро", (0x4a, 0xa3, 0xff)),
        "Wind" => ("Anemo", "Анемо", (0x4a, 0xde, 0xbd)),
        "Electric" => ("Electro", "Электро", (0xc0, 0x7b, 0xff)),
        "Grass" => ("Dendro", "Дендро", (0x8a, 0xd6, 0x4a)),
        "Ice" => ("Cryo", "Крио", (0x9f, 0xdf, 0xff)),
        "Rock" => ("Geo", "Гео", (0xff, 0xcc, 0x4a)),
        _ => ("", "", (0xaa, 0xaa, 0xaa)),
    };
    (if russian { ru } else { en }, color)
}

pub(crate) fn weapon_type_name(game_name: &str, russian: bool) -> &'static str {
    match (game_name, russian) {
        ("WEAPON_SWORD_ONE_HAND", false) => "Sword",
        ("WEAPON_SWORD_ONE_HAND", true) => "Меч",
        ("WEAPON_CLAYMORE", false) => "Claymore",
        ("WEAPON_CLAYMORE", true) => "Двуручный меч",
        ("WEAPON_POLE", false) => "Polearm",
        ("WEAPON_POLE", true) => "Копьё",
        ("WEAPON_BOW", false) => "Bow",
        ("WEAPON_BOW", true) => "Лук",
        ("WEAPON_CATALYST", false) => "Catalyst",
        ("WEAPON_CATALYST", true) => "Катализатор",
        (_, false) => "Weapon",
        (_, true) => "Оружие",
    }
}

pub(crate) fn level_of(info: &AvatarInfo) -> u32 {
    info.prop_map.get(&4001).map_or(1, |prop| prop.val as u32)
}

pub(crate) fn ascension_of(info: &AvatarInfo) -> u32 {
    info.prop_map.get(&1002).map_or(0, |prop| prop.val as u32)
}

/// Guesses the skill ids of a character's normal attack, elemental skill and
/// burst from the packet's `skill_level_map`. Only used for characters the
/// built-in data does not have.
pub(crate) fn guessed_talent_ids(info: &AvatarInfo) -> Option<[u32; 3]> {
    if let Some(n) = info.avatar_id.checked_sub(10_000_000) {
        let base = 10_000 + n * 10;
        let standard = [base + 1, base + 2, base + 5];
        if standard
            .iter()
            .all(|id| info.skill_level_map.contains_key(id))
        {
            return Some(standard);
        }
    }
    let mut keys: Vec<u32> = info.skill_level_map.keys().copied().collect();
    keys.sort_unstable();
    match keys.len() {
        0..=2 => None,
        3 => Some([keys[0], keys[1], keys[2]]),
        _ => Some([keys[0], keys[1], *keys.last()?]),
    }
}

pub(crate) fn depot_of<'a>(data: &'a UpgradeData, info: &AvatarInfo) -> Option<&'a ud::Depot> {
    data.depots.get(&info.skill_depot_id).or_else(|| {
        let avatar = data.avatars.get(&info.avatar_id)?;
        data.depots.get(&avatar.default_depot)
    })
}

pub(crate) fn weapon_refinement(weapon: &Item) -> u32 {
    weapon
        .equip()
        .weapon()
        .affix_map
        .values()
        .next()
        .copied()
        .unwrap_or(0)
        + 1
}

pub(crate) fn is_weapon(item: &Item) -> bool {
    item.has_equip() && item.equip().has_weapon()
}

pub(crate) fn add_step(totals: &mut BTreeMap<u32, u32>, step: &Step) {
    if step.mora > 0 {
        *totals.entry(MORA).or_default() += step.mora;
    }
    for cost in &step.items {
        *totals.entry(cost.id).or_default() += cost.count;
    }
}

pub(crate) fn talent_level(info: &AvatarInfo, talent: &ud::Talent) -> (u32, u32) {
    (
        info.skill_level_map
            .get(&talent.skill_id)
            .copied()
            .unwrap_or(1),
        info.proud_skill_extra_level_map
            .get(&talent.skill_id)
            .copied()
            .unwrap_or(0),
    )
}

pub(crate) fn merge(into: &mut BTreeMap<u32, u32>, from: &BTreeMap<u32, u32>) {
    for (id, count) in from {
        *into.entry(*id).or_default() += count;
    }
}

#[cfg(test)]
mod tests {
    use super::{AvatarInfo, compact, guessed_talent_ids};

    #[test]
    fn counts_from_a_thousand_are_shortened() {
        assert_eq!(compact(0), "0");
        assert_eq!(compact(999), "999");
        assert_eq!(compact(1000), "1k");
        assert_eq!(compact(1234), "1.2k");
        assert_eq!(compact(45_600), "45.6k");
        assert_eq!(compact(23_813_567), "23.8M");
    }

    #[test]
    fn guesses_talent_ids_from_standard_pattern_or_sorted_keys() {
        let mut danica = AvatarInfo::default();
        danica.avatar_id = 10_000_147;
        for id in [11471, 11472, 11473, 11475] {
            danica.skill_level_map.insert(id, 1);
        }
        assert_eq!(guessed_talent_ids(&danica), Some([11471, 11472, 11475]));

        let mut valeriy = AvatarInfo::default();
        valeriy.avatar_id = 10_000_137;
        for id in [30605, 30601, 30602] {
            valeriy.skill_level_map.insert(id, 1);
        }
        assert_eq!(guessed_talent_ids(&valeriy), Some([30601, 30602, 30605]));
    }
}
