//! City buildings: each gives one flat bonus.

use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Building {
    Granary,
    Workshop,
    Market,
    Walls,
    Library,
}

pub const ALL_BUILDINGS: [Building; 5] = [
    Building::Granary,
    Building::Workshop,
    Building::Market,
    Building::Walls,
    Building::Library,
];

impl Building {
    pub fn name(self) -> &'static str {
        match self {
            Building::Granary => "Granary",
            Building::Workshop => "Workshop",
            Building::Market => "Market",
            Building::Walls => "Walls",
            Building::Library => "Library",
        }
    }

    pub fn cost(self) -> u32 {
        match self {
            Building::Granary => 30,
            Building::Walls => 35,
            Building::Workshop | Building::Market | Building::Library => 40,
        }
    }

    pub fn effect(self) -> &'static str {
        match self {
            Building::Granary => "+2 food",
            Building::Workshop => "+2 production",
            Building::Market => "+2 gold",
            Building::Walls => "+100% defence",
            Building::Library => "+2 science",
        }
    }
}
