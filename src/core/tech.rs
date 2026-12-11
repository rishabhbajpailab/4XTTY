//! A single linear tech track. Each step unlocks one thing.

use super::building::Building;
use super::unit::UnitKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unlock {
    Unit(UnitKind),
    Building(Building),
    /// +25% defence for every city.
    CityDefence,
    /// +2 science in every city.
    Science,
}

pub struct Tech {
    pub name: &'static str,
    pub unlock: Unlock,
}

pub const TECHS: [Tech; 10] = [
    Tech {
        name: "Agriculture",
        unlock: Unlock::Unit(UnitKind::Worker),
    },
    Tech {
        name: "Pottery",
        unlock: Unlock::Building(Building::Granary),
    },
    Tech {
        name: "Mining",
        unlock: Unlock::Building(Building::Workshop),
    },
    Tech {
        name: "Bronze Working",
        unlock: Unlock::Unit(UnitKind::Swordsman),
    },
    Tech {
        name: "Currency",
        unlock: Unlock::Building(Building::Market),
    },
    Tech {
        name: "Masonry",
        unlock: Unlock::Building(Building::Walls),
    },
    Tech {
        name: "Horseback Riding",
        unlock: Unlock::Unit(UnitKind::Horseman),
    },
    Tech {
        name: "Writing",
        unlock: Unlock::Building(Building::Library),
    },
    Tech {
        name: "Construction",
        unlock: Unlock::CityDefence,
    },
    Tech {
        name: "Philosophy",
        unlock: Unlock::Science,
    },
];

/// Science needed for tech number `i` (0-based).
pub fn cost(i: usize) -> u32 {
    20 + 15 * i as u32
}

impl Unlock {
    pub fn describe(self) -> String {
        match self {
            Unlock::Unit(k) => format!("{} unit", k.name()),
            Unlock::Building(b) => format!("{} ({})", b.name(), b.effect()),
            Unlock::CityDefence => "+25% city defence".into(),
            Unlock::Science => "+2 science per city".into(),
        }
    }
}

/// Whether `known` researched techs include the given unlock.
pub fn has(known: usize, unlock: Unlock) -> bool {
    TECHS[..known.min(TECHS.len())]
        .iter()
        .any(|t| t.unlock == unlock)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unlocks_follow_the_track() {
        assert!(!has(0, Unlock::Unit(UnitKind::Worker)));
        assert!(has(1, Unlock::Unit(UnitKind::Worker)));
        assert!(!has(3, Unlock::Unit(UnitKind::Swordsman)));
        assert!(has(4, Unlock::Unit(UnitKind::Swordsman)));
        assert!(has(99, Unlock::Science));
        assert!(cost(1) > cost(0));
    }
}
