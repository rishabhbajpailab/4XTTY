//! Cities: growth from food, units from production.

use super::map::{Map, Pos, Yields};
use super::unit::UnitKind;

pub const CITY_NAMES: [&str; 16] = [
    "Ashford",
    "Brightwater",
    "Coldharbor",
    "Dunmere",
    "Eastvale",
    "Fernhollow",
    "Greystone",
    "Highmoor",
    "Ironbridge",
    "Juniper",
    "Kingsreach",
    "Lowmarsh",
    "Millbrook",
    "Northwatch",
    "Oakhurst",
    "Pinecrest",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct City {
    pub id: u32,
    pub owner: u8,
    pub name: String,
    pub pos: Pos,
    pub size: u16,
    pub food: i32,
    pub prod: u32,
    pub producing: UnitKind,
    pub capital: bool,
}

impl City {
    pub fn new(id: u32, owner: u8, name: String, pos: Pos, capital: bool) -> Self {
        Self {
            id,
            owner,
            name,
            pos,
            size: 1,
            food: 0,
            prod: 0,
            producing: UnitKind::Warrior,
            capital,
        }
    }

    pub fn radius(&self) -> u16 {
        if self.size >= 5 { 2 } else { 1 }
    }

    /// The city tile plus its best `size` surrounding tiles.
    pub fn worked_tiles(&self, map: &Map) -> Vec<Pos> {
        let score = |p: &Pos| {
            let y = map.at(*p).map(|t| t.yields()).unwrap_or_default();
            y.food as u32 * 3 + y.prod as u32 * 2 + y.gold as u32
        };
        let mut ring: Vec<Pos> = map
            .around(self.pos, self.radius())
            .filter(|&p| p != self.pos)
            .collect();
        // Highest score first; position breaks ties so the choice is stable.
        ring.sort_by_key(|p| (std::cmp::Reverse(score(p)), *p));
        ring.truncate(self.size as usize);
        ring.insert(0, self.pos);
        ring
    }

    /// Total yields this turn. The city tile always gives at least 1 production.
    pub fn yields(&self, map: &Map) -> Yields {
        let mut total = Yields::default();
        for p in self.worked_tiles(map) {
            let mut y = map.at(p).map(|t| t.yields()).unwrap_or_default();
            if p == self.pos {
                y.prod = y.prod.max(1);
            }
            total.food += y.food;
            total.prod += y.prod;
            total.gold += y.gold;
        }
        total
    }

    pub fn food_surplus(&self, map: &Map) -> i32 {
        self.yields(map).food as i32 - 2 * self.size as i32
    }

    pub fn growth_threshold(&self) -> i32 {
        10 + 5 * self.size as i32
    }
}
