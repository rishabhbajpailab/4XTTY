//! The world map: a flat grid of tiles.

use ratatui::style::Color;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Terrain {
    Grassland,
    Hills,
    Forest,
    Water,
}

/// Food, production and gold produced by a worked tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Yields {
    pub food: u8,
    pub prod: u8,
    pub gold: u8,
}

impl Terrain {
    pub fn name(self) -> &'static str {
        match self {
            Terrain::Grassland => "Grassland",
            Terrain::Hills => "Hills",
            Terrain::Forest => "Forest",
            Terrain::Water => "Water",
        }
    }

    pub fn glyph(self, ascii: bool) -> char {
        match self {
            Terrain::Grassland => '.',
            Terrain::Hills => '^',
            Terrain::Forest if ascii => 'T',
            Terrain::Forest => '♣',
            Terrain::Water => '~',
        }
    }

    pub fn color(self) -> Color {
        match self {
            Terrain::Grassland => Color::Green,
            Terrain::Hills => Color::Yellow,
            Terrain::Forest => Color::LightGreen,
            Terrain::Water => Color::Blue,
        }
    }

    pub fn yields(self) -> Yields {
        let (food, prod, gold) = match self {
            Terrain::Grassland => (2, 0, 0),
            Terrain::Hills => (0, 2, 0),
            Terrain::Forest => (1, 1, 0),
            Terrain::Water => (1, 0, 1),
        };
        Yields { food, prod, gold }
    }

    /// Movement points to enter, or `None` if land units cannot enter.
    pub fn move_cost(self) -> Option<u8> {
        match self {
            Terrain::Grassland => Some(1),
            Terrain::Hills | Terrain::Forest => Some(2),
            Terrain::Water => None,
        }
    }
}

/// A bonus resource adds +1 to one yield.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resource {
    Wheat,
    Iron,
    Gems,
}

impl Resource {
    pub fn name(self) -> &'static str {
        match self {
            Resource::Wheat => "Wheat",
            Resource::Iron => "Iron",
            Resource::Gems => "Gems",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tile {
    pub terrain: Terrain,
    pub resource: Option<Resource>,
}

impl Tile {
    pub fn yields(&self) -> Yields {
        let mut y = self.terrain.yields();
        match self.resource {
            Some(Resource::Wheat) => y.food += 1,
            Some(Resource::Iron) => y.prod += 1,
            Some(Resource::Gems) => y.gold += 1,
            None => {}
        }
        y
    }
}

#[derive(Debug, Clone)]
pub struct Map {
    pub width: u16,
    pub height: u16,
    pub seed: u64,
    tiles: Vec<Tile>,
}

impl Map {
    pub fn new(width: u16, height: u16, seed: u64, tiles: Vec<Tile>) -> Self {
        assert_eq!(tiles.len(), width as usize * height as usize);
        Self {
            width,
            height,
            seed,
            tiles,
        }
    }

    pub fn get(&self, x: u16, y: u16) -> Option<&Tile> {
        (x < self.width && y < self.height)
            .then(|| &self.tiles[y as usize * self.width as usize + x as usize])
    }

    #[cfg(test)]
    pub fn tiles(&self) -> &[Tile] {
        &self.tiles
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resource_adds_one_yield() {
        let t = Tile {
            terrain: Terrain::Hills,
            resource: Some(Resource::Iron),
        };
        assert_eq!(
            t.yields(),
            Yields {
                food: 0,
                prod: 3,
                gold: 0
            }
        );
    }

    #[test]
    fn get_is_bounds_checked() {
        let tile = Tile {
            terrain: Terrain::Water,
            resource: None,
        };
        let map = Map::new(2, 2, 0, vec![tile; 4]);
        assert!(map.get(1, 1).is_some());
        assert!(map.get(2, 0).is_none());
        assert!(map.get(0, 2).is_none());
    }
}
