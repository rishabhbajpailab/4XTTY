//! A* pathfinding over the tile grid with 8-way movement.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

use super::map::{Map, Pos};

/// Cheapest path from `from` to `to`, excluding `from`.
///
/// `cost(p)` is the price of entering `p`, or `None` if it cannot be entered.
pub fn find_path(
    map: &Map,
    from: Pos,
    to: Pos,
    cost: impl Fn(Pos) -> Option<u32>,
) -> Option<Vec<Pos>> {
    if from == to {
        return Some(Vec::new());
    }
    cost(to)?;
    let mut open = BinaryHeap::new();
    let mut best: HashMap<Pos, u32> = HashMap::from([(from, 0)]);
    let mut came_from: HashMap<Pos, Pos> = HashMap::new();
    open.push(Reverse((from.dist(to) as u32, 0u32, from)));

    while let Some(Reverse((_, g, cur))) = open.pop() {
        if cur == to {
            let mut path = vec![to];
            let mut p = to;
            while let Some(&prev) = came_from.get(&p) {
                if prev == from {
                    break;
                }
                path.push(prev);
                p = prev;
            }
            path.reverse();
            return Some(path);
        }
        if g > best.get(&cur).copied().unwrap_or(u32::MAX) {
            continue;
        }
        for next in map.around(cur, 1).filter(|&p| p != cur) {
            let Some(step) = cost(next) else { continue };
            let ng = g + step;
            if ng < best.get(&next).copied().unwrap_or(u32::MAX) {
                best.insert(next, ng);
                came_from.insert(next, cur);
                open.push(Reverse((ng + next.dist(to) as u32, ng, next)));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::map::{Terrain, Tile};

    /// Build a map from rows of `.` (grass), `^` (hills) and `~` (water).
    fn map(rows: &[&str]) -> Map {
        let tiles = rows
            .iter()
            .flat_map(|r| r.chars())
            .map(|c| Tile {
                terrain: match c {
                    '^' => Terrain::Hills,
                    '~' => Terrain::Water,
                    _ => Terrain::Grassland,
                },
                resource: None,
                improved: false,
            })
            .collect();
        Map::new(rows[0].len() as u16, rows.len() as u16, 0, tiles)
    }

    fn land_cost(m: &Map) -> impl Fn(Pos) -> Option<u32> + '_ {
        |p| m.at(p).and_then(|t| t.terrain.move_cost()).map(u32::from)
    }

    #[test]
    fn straight_line() {
        let m = map(&["....."]);
        let p = find_path(&m, Pos::new(0, 0), Pos::new(4, 0), land_cost(&m)).unwrap();
        assert_eq!(p.len(), 4);
        assert_eq!(*p.last().unwrap(), Pos::new(4, 0));
    }

    #[test]
    fn goes_around_water() {
        let m = map(&["..~..", "..~..", "....."]);
        let p = find_path(&m, Pos::new(0, 0), Pos::new(4, 0), land_cost(&m)).unwrap();
        assert!(
            p.iter()
                .all(|&q| m.at(q).unwrap().terrain != Terrain::Water)
        );
        assert_eq!(*p.last().unwrap(), Pos::new(4, 0));
    }

    #[test]
    fn prefers_cheap_terrain() {
        let m = map(&[".^^^.", "....."]);
        let p = find_path(&m, Pos::new(0, 0), Pos::new(4, 0), land_cost(&m)).unwrap();
        assert!(
            p.iter()
                .all(|&q| m.at(q).unwrap().terrain != Terrain::Hills)
        );
    }

    #[test]
    fn unreachable_is_none() {
        let m = map(&["..~.."]);
        assert!(find_path(&m, Pos::new(0, 0), Pos::new(4, 0), land_cost(&m)).is_none());
        assert!(find_path(&m, Pos::new(0, 0), Pos::new(2, 0), land_cost(&m)).is_none());
    }
}
