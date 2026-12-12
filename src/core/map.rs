//! The world map: a flat grid of tiles.

use ratatui::style::Color;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Terrain {
    Grassland,
    Hills,
    Forest,
    Water,
}

/// Food, production and gold produced by a worked tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tile {
    pub terrain: Terrain,
    pub resource: Option<Resource>,
    /// Improved by a Worker: farm (+1 food) on grassland, mine (+1 prod)
    /// on hills and forest.
    pub improved: bool,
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
        if self.improved {
            match self.terrain {
                Terrain::Grassland => y.food += 1,
                Terrain::Hills | Terrain::Forest => y.prod += 1,
                Terrain::Water => {}
            }
        }
        y
    }

    pub fn can_improve(&self) -> bool {
        !self.improved && self.terrain != Terrain::Water
    }
}

/// A tile coordinate.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Default, PartialOrd, Ord, Serialize, Deserialize,
)]
pub struct Pos {
    pub x: u16,
    pub y: u16,
}

impl Pos {
    pub const fn new(x: u16, y: u16) -> Self {
        Self { x, y }
    }

    /// Chebyshev distance: diagonal steps count as one.
    pub fn dist(self, other: Pos) -> u16 {
        self.x.abs_diff(other.x).max(self.y.abs_diff(other.y))
    }

    /// Offset by (dx, dy), or `None` if that leaves the non-negative range.
    pub fn offset(self, dx: i32, dy: i32) -> Option<Pos> {
        let x = u16::try_from(self.x as i32 + dx).ok()?;
        let y = u16::try_from(self.y as i32 + dy).ok()?;
        Some(Pos { x, y })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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

    pub fn at(&self, p: Pos) -> Option<&Tile> {
        self.get(p.x, p.y)
    }

    pub fn at_mut(&mut self, p: Pos) -> Option<&mut Tile> {
        if self.contains(p) {
            let i = self.index(p);
            Some(&mut self.tiles[i])
        } else {
            None
        }
    }

    pub fn contains(&self, p: Pos) -> bool {
        p.x < self.width && p.y < self.height
    }

    /// Flat index of an in-bounds position.
    pub fn index(&self, p: Pos) -> usize {
        p.y as usize * self.width as usize + p.x as usize
    }

    pub fn len(&self) -> usize {
        self.tiles.len()
    }

    /// All in-bounds positions within `radius` of `center` (including it).
    pub fn around(&self, center: Pos, radius: u16) -> impl Iterator<Item = Pos> + '_ {
        let r = radius as i32;
        (-r..=r)
            .flat_map(move |dy| (-r..=r).map(move |dx| (dx, dy)))
            .filter_map(move |(dx, dy)| center.offset(dx, dy))
            .filter(|&p| self.contains(p))
    }

    /// Every position on the map, row by row.
    pub fn positions(&self) -> impl Iterator<Item = Pos> + '_ {
        (0..self.height).flat_map(move |y| (0..self.width).map(move |x| Pos::new(x, y)))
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
            improved: false,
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
    fn pos_helpers() {
        assert_eq!(Pos::new(1, 1).dist(Pos::new(4, 2)), 3);
        assert_eq!(Pos::new(0, 0).offset(-1, 0), None);
        let map = Map::new(
            3,
            3,
            0,
            vec![
                Tile {
                    terrain: Terrain::Water,
                    resource: None,
                    improved: false,
                };
                9
            ],
        );
        assert_eq!(map.around(Pos::new(0, 0), 1).count(), 4);
        assert_eq!(map.around(Pos::new(1, 1), 1).count(), 9);
    }

    #[test]
    fn get_is_bounds_checked() {
        let tile = Tile {
            terrain: Terrain::Water,
            resource: None,
            improved: false,
        };
        let map = Map::new(2, 2, 0, vec![tile; 4]);
        assert!(map.get(1, 1).is_some());
        assert!(map.get(2, 0).is_none());
        assert!(map.get(0, 2).is_none());
    }
}
