//! Unit types and unit instances.

use super::map::Pos;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnitKind {
    Settler,
    Worker,
    Scout,
    Warrior,
    Archer,
    Swordsman,
    Horseman,
}

pub const ALL_UNITS: [UnitKind; 7] = [
    UnitKind::Warrior,
    UnitKind::Settler,
    UnitKind::Worker,
    UnitKind::Scout,
    UnitKind::Archer,
    UnitKind::Swordsman,
    UnitKind::Horseman,
];

/// Full hit points.
pub const MAX_HP: u8 = 10;

impl UnitKind {
    pub fn name(self) -> &'static str {
        match self {
            UnitKind::Settler => "Settler",
            UnitKind::Worker => "Worker",
            UnitKind::Scout => "Scout",
            UnitKind::Warrior => "Warrior",
            UnitKind::Archer => "Archer",
            UnitKind::Swordsman => "Swordsman",
            UnitKind::Horseman => "Horseman",
        }
    }

    pub fn glyph(self) -> char {
        match self {
            UnitKind::Settler => 'S',
            UnitKind::Worker => 'w',
            UnitKind::Scout => 's',
            UnitKind::Warrior => 'W',
            UnitKind::Archer => 'A',
            UnitKind::Swordsman => 'X',
            UnitKind::Horseman => 'H',
        }
    }

    pub fn moves(self) -> u8 {
        match self {
            UnitKind::Scout => 3,
            UnitKind::Horseman => 2,
            _ => 1,
        }
    }

    /// Combat strength; 0 means it cannot fight and is destroyed if attacked.
    pub fn strength(self) -> u8 {
        match self {
            UnitKind::Settler | UnitKind::Worker => 0,
            UnitKind::Scout => 1,
            UnitKind::Warrior => 2,
            UnitKind::Archer | UnitKind::Horseman => 3,
            UnitKind::Swordsman => 4,
        }
    }

    pub fn is_military(self) -> bool {
        self.strength() > 0
    }

    /// Available without any tech.
    pub fn is_basic(self) -> bool {
        matches!(
            self,
            UnitKind::Warrior | UnitKind::Settler | UnitKind::Scout | UnitKind::Archer
        )
    }

    /// Production needed to build one.
    pub fn cost(self) -> u32 {
        match self {
            UnitKind::Settler => 30,
            UnitKind::Worker => 20,
            UnitKind::Scout | UnitKind::Warrior => 15,
            UnitKind::Archer => 25,
            UnitKind::Swordsman => 35,
            UnitKind::Horseman => 30,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unit {
    pub id: u32,
    pub owner: u8,
    pub kind: UnitKind,
    pub pos: Pos,
    pub moves_left: u8,
    pub hp: u8,
    /// Took part in combat this turn (no healing).
    pub fought: bool,
    /// Skipped by the player for the rest of this turn.
    pub skipped: bool,
    /// Remaining steps of a multi-turn move, next step first.
    pub path: Vec<Pos>,
}

impl Unit {
    pub fn new(id: u32, owner: u8, kind: UnitKind, pos: Pos) -> Self {
        Self {
            id,
            owner,
            kind,
            pos,
            moves_left: kind.moves(),
            hp: MAX_HP,
            fought: false,
            skipped: false,
            path: Vec::new(),
        }
    }

    /// Waiting for orders this turn.
    pub fn is_ready(&self) -> bool {
        self.moves_left > 0 && !self.skipped && self.path.is_empty()
    }
}
