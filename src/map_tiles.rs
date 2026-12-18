//! Map tile metadata types shared by `atlas` and `map_sync`.

use serde::{Deserialize, Serialize};

pub const TILE: f32 = 256.;

/// What the map is: which version of it, how big it is, and where the middle of
/// the world is on it.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct MapInfo {
    /// Which map of the official interactive map it is (2 is the world).
    #[serde(default = "world")]
    pub map: u32,
    pub version: String,
    /// Where the game's origin is, in pixels of the full size map.
    pub origin: [f32; 2],
    /// The size of the full size map, in pixels.
    pub size: [f32; 2],
    /// The coarsest level there is.
    pub max_level: u32,
}

fn world() -> u32 {
    crate::atlas::WORLD
}

impl Default for MapInfo {
    fn default() -> Self {
        Self {
            map: world(),
            version: "bd70cde160dbd523926208d9fa8961a1".to_owned(),
            origin: [24207., 16411.],
            size: [36864., 32768.],
            max_level: 4,
        }
    }
}

/// A tile: its level of detail (0 is the finest), and its place in the grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TileKey {
    pub level: u32,
    pub x: u32,
    pub y: u32,
}
