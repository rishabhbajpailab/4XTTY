//! Unit types and unit instances.

use super::map::Pos;

// Worker, Swordsman and Horseman arrive with tech in Phase 3.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitKind {
    Settler,
    Worker,
    Scout,
    Warrior,
    Archer,
    Swordsman,
    Horseman,
}

/// What cities can build before tech exists (Phase 3 adds the rest).
pub const BUILDABLE: [UnitKind; 4] = [
    UnitKind::Warrior,
    UnitKind::Settler,
    UnitKind::Scout,
    UnitKind::Archer,
];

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unit {
    pub id: u32,
    pub owner: u8,
    pub kind: UnitKind,
    pub pos: Pos,
    pub moves_left: u8,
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
            skipped: false,
            path: Vec::new(),
        }
    }

    /// Waiting for orders this turn.
    pub fn is_ready(&self) -> bool {
        self.moves_left > 0 && !self.skipped && self.path.is_empty()
    }
}
