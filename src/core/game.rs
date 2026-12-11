//! Game state and the rules that change it.
//!
//! Every change goes through [`Game::apply`] with a [`Command`], whether it
//! comes from the keyboard or (later) from an AI player.

use super::city::{CITY_NAMES, City};
use super::map::{Map, Pos, Terrain};
use super::path::find_path;
use super::unit::{BUILDABLE, Unit, UnitKind};

pub const HUMAN: u8 = 0;
/// How far units and cities can see.
pub const VISION: u16 = 2;
/// Cities must be at least this far apart.
pub const MIN_CITY_DISTANCE: u16 = 4;
/// Log lines kept in memory.
const LOG_LIMIT: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Move one step in a direction (dx, dy each -1..=1).
    Step {
        unit: u32,
        dx: i32,
        dy: i32,
    },
    /// Travel to a tile over one or more turns.
    Goto {
        unit: u32,
        target: Pos,
    },
    FoundCity {
        unit: u32,
    },
    /// Do nothing with this unit for the rest of the turn.
    Skip {
        unit: u32,
    },
    /// Wake a skipped or travelling unit so it asks for orders again.
    Wake {
        unit: u32,
    },
    CycleProduction {
        city: u32,
    },
    EndTurn,
}

#[derive(Debug, Clone)]
pub struct Game {
    pub map: Map,
    pub units: Vec<Unit>,
    pub cities: Vec<City>,
    pub turn: u32,
    pub log: Vec<String>,
    explored: Vec<bool>,
    visible: Vec<bool>,
    next_id: u32,
}

impl Game {
    pub fn new(map: Map) -> Self {
        let n = map.len();
        let mut game = Self {
            map,
            units: Vec::new(),
            cities: Vec::new(),
            turn: 1,
            log: Vec::new(),
            explored: vec![false; n],
            visible: vec![false; n],
            next_id: 1,
        };
        let start = game.start_spot();
        for kind in [UnitKind::Settler, UnitKind::Warrior, UnitKind::Scout] {
            game.spawn(HUMAN, kind, start);
        }
        game.refresh_vision();
        game.note("Settlers arrive. Press f to found a city.");
        game
    }

    /// The best starting tile: lots of land and food nearby, near the middle.
    fn start_spot(&self) -> Pos {
        let map = &self.map;
        let centre = Pos::new(map.width / 2, map.height / 2);
        map.positions()
            .filter(|&p| map.at(p).is_some_and(|t| t.terrain == Terrain::Grassland))
            .max_by_key(|&p| {
                let nearby: i32 = map
                    .around(p, 2)
                    .filter_map(|q| map.at(q))
                    .map(|t| {
                        let y = t.yields();
                        let land = i32::from(t.terrain != Terrain::Water);
                        land * 2 + y.food as i32 + y.prod as i32
                    })
                    .sum();
                (nearby * 4 - p.dist(centre) as i32, std::cmp::Reverse(p))
            })
            .unwrap_or(centre)
    }

    fn spawn(&mut self, owner: u8, kind: UnitKind, pos: Pos) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        self.units.push(Unit::new(id, owner, kind, pos));
        id
    }

    fn note(&mut self, msg: impl Into<String>) {
        self.log.push(format!("T{} {}", self.turn, msg.into()));
        if self.log.len() > LOG_LIMIT {
            self.log.remove(0);
        }
    }

    pub fn unit(&self, id: u32) -> Option<&Unit> {
        self.units.iter().find(|u| u.id == id)
    }

    fn unit_mut(&mut self, id: u32) -> Option<&mut Unit> {
        self.units.iter_mut().find(|u| u.id == id)
    }

    pub fn units_at(&self, p: Pos) -> impl Iterator<Item = &Unit> {
        self.units.iter().filter(move |u| u.pos == p)
    }

    #[cfg(test)]
    pub fn city(&self, id: u32) -> Option<&City> {
        self.cities.iter().find(|c| c.id == id)
    }

    pub fn city_at(&self, p: Pos) -> Option<&City> {
        self.cities.iter().find(|c| c.pos == p)
    }

    pub fn is_explored(&self, p: Pos) -> bool {
        self.map.contains(p) && self.explored[self.map.index(p)]
    }

    pub fn is_visible(&self, p: Pos) -> bool {
        self.map.contains(p) && self.visible[self.map.index(p)]
    }

    /// The next of the player's units that needs orders, cycling after `after`.
    pub fn next_ready_unit(&self, after: Option<u32>) -> Option<u32> {
        let ready = || {
            self.units
                .iter()
                .filter(|u| u.owner == HUMAN && u.is_ready())
        };
        let after = after.unwrap_or(0);
        ready()
            .find(|u| u.id > after)
            .or_else(|| ready().next())
            .map(|u| u.id)
    }

    fn refresh_vision(&mut self) {
        self.visible.iter_mut().for_each(|v| *v = false);
        let eyes: Vec<Pos> = self
            .units
            .iter()
            .filter(|u| u.owner == HUMAN)
            .map(|u| u.pos)
            .chain(
                self.cities
                    .iter()
                    .filter(|c| c.owner == HUMAN)
                    .map(|c| c.pos),
            )
            .collect();
        for eye in eyes {
            let seen: Vec<usize> = self
                .map
                .around(eye, VISION)
                .map(|p| self.map.index(p))
                .collect();
            for i in seen {
                self.visible[i] = true;
                self.explored[i] = true;
            }
        }
    }

    fn own_unit(&self, id: u32) -> Result<&Unit, String> {
        match self.unit(id) {
            Some(u) if u.owner == HUMAN => Ok(u),
            _ => Err("No such unit".into()),
        }
    }

    pub fn apply(&mut self, cmd: Command) -> Result<(), String> {
        match cmd {
            Command::Step { unit, dx, dy } => {
                let u = self.own_unit(unit)?;
                let to = u.pos.offset(dx, dy).ok_or("Edge of the world")?;
                self.step(unit, to)?;
                if let Some(u) = self.unit_mut(unit) {
                    u.path.clear();
                }
                Ok(())
            }
            Command::Goto { unit, target } => self.goto(unit, target),
            Command::FoundCity { unit } => self.found_city(unit),
            Command::Skip { unit } => {
                self.own_unit(unit)?;
                if let Some(u) = self.unit_mut(unit) {
                    u.skipped = true;
                }
                Ok(())
            }
            Command::Wake { unit } => {
                self.own_unit(unit)?;
                if let Some(u) = self.unit_mut(unit) {
                    u.skipped = false;
                    u.path.clear();
                }
                Ok(())
            }
            Command::CycleProduction { city } => {
                let c = self
                    .cities
                    .iter_mut()
                    .find(|c| c.id == city && c.owner == HUMAN)
                    .ok_or("No such city")?;
                let i = BUILDABLE.iter().position(|&k| k == c.producing);
                c.producing = BUILDABLE[i.map_or(0, |i| (i + 1) % BUILDABLE.len())];
                Ok(())
            }
            Command::EndTurn => {
                self.end_turn();
                Ok(())
            }
        }
    }

    /// Move one tile. Entering costs the terrain's move cost, but a unit
    /// with any moves left may always make one more step.
    fn step(&mut self, id: u32, to: Pos) -> Result<(), String> {
        let u = self.own_unit(id)?;
        if u.moves_left == 0 {
            return Err(format!("{} has no moves left", u.kind.name()));
        }
        if u.pos.dist(to) != 1 {
            return Err("Too far".into());
        }
        let tile = self.map.at(to).ok_or("Edge of the world")?;
        let cost = tile
            .terrain
            .move_cost()
            .ok_or("Land units cannot enter water")?;
        let u = self.unit_mut(id).expect("checked above");
        u.pos = to;
        u.moves_left = u.moves_left.saturating_sub(cost);
        self.refresh_vision();
        Ok(())
    }

    fn goto(&mut self, id: u32, target: Pos) -> Result<(), String> {
        let from = self.own_unit(id)?.pos;
        if !self.is_explored(target) {
            return Err("You have not explored there".into());
        }
        let path = find_path(&self.map, from, target, |p| {
            if !self.is_explored(p) {
                return None;
            }
            self.map
                .at(p)
                .and_then(|t| t.terrain.move_cost())
                .map(u32::from)
        })
        .ok_or("No land route there")?;
        if let Some(u) = self.unit_mut(id) {
            u.path = path;
            u.skipped = false;
        }
        self.advance(id);
        Ok(())
    }

    /// Follow a unit's stored path as far as its moves allow.
    fn advance(&mut self, id: u32) {
        while let Some(u) = self.unit(id) {
            let Some(&next) = u.path.first() else { break };
            if u.moves_left == 0 {
                break;
            }
            if self.step(id, next).is_err() {
                if let Some(u) = self.unit_mut(id) {
                    u.path.clear();
                }
                break;
            }
            if let Some(u) = self.unit_mut(id) {
                u.path.remove(0);
            }
        }
    }

    fn found_city(&mut self, id: u32) -> Result<(), String> {
        let u = self.own_unit(id)?;
        if u.kind != UnitKind::Settler {
            return Err("Only a Settler can found a city".into());
        }
        let pos = u.pos;
        if let Some(c) = self
            .cities
            .iter()
            .find(|c| c.pos.dist(pos) < MIN_CITY_DISTANCE)
        {
            return Err(format!("Too close to {}", c.name));
        }
        let own = self.cities.iter().filter(|c| c.owner == HUMAN).count();
        let name = CITY_NAMES
            .get(self.cities.len())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("City {}", self.cities.len() + 1));
        let city_id = self.next_id;
        self.next_id += 1;
        self.cities
            .push(City::new(city_id, HUMAN, name.clone(), pos, own == 0));
        self.units.retain(|u| u.id != id);
        self.refresh_vision();
        self.note(format!("{name} is founded"));
        Ok(())
    }

    fn end_turn(&mut self) {
        let mut spawns = Vec::new();
        let mut notes = Vec::new();
        for city in &mut self.cities {
            let y = city.yields(&self.map);
            city.food += city.food_surplus(&self.map);
            if city.food >= city.growth_threshold() {
                city.food = 0;
                city.size += 1;
                notes.push(format!("{} grows to size {}", city.name, city.size));
            } else if city.food < 0 {
                city.food = 0;
                if city.size > 1 {
                    city.size -= 1;
                    notes.push(format!("{} is starving", city.name));
                }
            }

            let cost = city.producing.cost();
            let before = city.prod;
            city.prod = (before + y.prod as u32).min(cost);
            if city.prod >= cost {
                if city.producing == UnitKind::Settler && city.size < 2 {
                    if before < cost {
                        notes.push(format!(
                            "{} must reach size 2 to build a Settler",
                            city.name
                        ));
                    }
                } else {
                    city.prod = 0;
                    if city.producing == UnitKind::Settler {
                        city.size -= 1;
                    }
                    spawns.push((city.owner, city.producing, city.pos));
                    notes.push(format!("{} built a {}", city.name, city.producing.name()));
                }
            }
        }
        for (owner, kind, pos) in spawns {
            self.spawn(owner, kind, pos);
        }

        self.turn += 1;
        for n in notes {
            self.note(n);
        }
        for u in &mut self.units {
            u.moves_left = u.kind.moves();
            u.skipped = false;
        }
        let travelling: Vec<u32> = self
            .units
            .iter()
            .filter(|u| !u.path.is_empty())
            .map(|u| u.id)
            .collect();
        for id in travelling {
            self.advance(id);
        }
        self.refresh_vision();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mapgen;

    fn game() -> Game {
        Game::new(mapgen::generate(42, 60, 30))
    }

    fn first(g: &Game, kind: UnitKind) -> u32 {
        g.units.iter().find(|u| u.kind == kind).unwrap().id
    }

    #[test]
    fn starts_with_three_units_on_grassland() {
        let g = game();
        assert_eq!(g.units.len(), 3);
        let pos = g.units[0].pos;
        assert_eq!(g.map.at(pos).unwrap().terrain, Terrain::Grassland);
        assert!(g.is_visible(pos) && g.is_explored(pos));
        assert!(!g.is_explored(Pos::new(0, 0)));
    }

    #[test]
    fn found_city_consumes_settler_and_blocks_close_cities() {
        let mut g = game();
        let settler = first(&g, UnitKind::Settler);
        g.apply(Command::FoundCity { unit: settler }).unwrap();
        assert_eq!(g.cities.len(), 1);
        assert!(g.cities[0].capital);
        assert!(g.unit(settler).is_none());
        let warrior = first(&g, UnitKind::Warrior);
        assert!(g.apply(Command::FoundCity { unit: warrior }).is_err());

        let pos = g.cities[0].pos;
        let id = g.spawn(HUMAN, UnitKind::Settler, pos);
        let err = g.apply(Command::FoundCity { unit: id }).unwrap_err();
        assert!(err.contains("Too close"), "{err}");
    }

    #[test]
    fn steps_cost_moves_and_water_blocks() {
        let mut g = game();
        let scout = first(&g, UnitKind::Scout);
        let start = g.unit(scout).unwrap().pos;
        let land = g
            .map
            .around(start, 1)
            .find(|&p| p != start && g.map.at(p).unwrap().terrain == Terrain::Grassland)
            .unwrap();
        let (dx, dy) = (
            land.x as i32 - start.x as i32,
            land.y as i32 - start.y as i32,
        );
        g.apply(Command::Step {
            unit: scout,
            dx,
            dy,
        })
        .unwrap();
        assert_eq!(g.unit(scout).unwrap().pos, land);
        assert_eq!(g.unit(scout).unwrap().moves_left, 2);

        let warrior = first(&g, UnitKind::Warrior);
        g.apply(Command::Skip { unit: warrior }).unwrap();
        assert!(!g.unit(warrior).unwrap().is_ready());

        // Find any water tile next to land and try to walk into it.
        let (shore, sea) = g
            .map
            .positions()
            .filter(|&p| g.map.at(p).unwrap().terrain == Terrain::Grassland)
            .find_map(|p| {
                g.map
                    .around(p, 1)
                    .find(|&q| g.map.at(q).unwrap().terrain == Terrain::Water)
                    .map(|q| (p, q))
            })
            .unwrap();
        g.unit_mut(scout).unwrap().pos = shore;
        let err = g
            .apply(Command::Step {
                unit: scout,
                dx: sea.x as i32 - shore.x as i32,
                dy: sea.y as i32 - shore.y as i32,
            })
            .unwrap_err();
        assert!(err.contains("water"), "{err}");
    }

    #[test]
    fn end_turn_resets_moves_and_advances_turn() {
        let mut g = game();
        let warrior = first(&g, UnitKind::Warrior);
        g.unit_mut(warrior).unwrap().moves_left = 0;
        g.apply(Command::EndTurn).unwrap();
        assert_eq!(g.turn, 2);
        assert_eq!(g.unit(warrior).unwrap().moves_left, 1);
    }

    #[test]
    fn cities_grow_and_build() {
        let mut g = game();
        let settler = first(&g, UnitKind::Settler);
        g.apply(Command::FoundCity { unit: settler }).unwrap();
        let units_before = g.units.len();
        for _ in 0..40 {
            g.apply(Command::EndTurn).unwrap();
        }
        assert!(g.cities[0].size > 1, "city never grew");
        assert!(g.units.len() > units_before, "city never built anything");
        assert!(g.log.iter().any(|l| l.contains("built a Warrior")));
    }

    #[test]
    fn cycle_production_walks_the_list() {
        let mut g = game();
        g.apply(Command::FoundCity {
            unit: first(&g, UnitKind::Settler),
        })
        .unwrap();
        let id = g.cities[0].id;
        g.apply(Command::CycleProduction { city: id }).unwrap();
        assert_eq!(g.city(id).unwrap().producing, UnitKind::Settler);
    }

    #[test]
    fn goto_travels_over_turns_and_explores() {
        let mut g = game();
        let warrior = first(&g, UnitKind::Warrior);
        let start = g.unit(warrior).unwrap().pos;
        let explored_before = g.explored.iter().filter(|&&e| e).count();
        // Pick the farthest explored land tile reachable from the start.
        let target = g
            .map
            .positions()
            .filter(|&p| g.is_explored(p) && p.dist(start) == 2)
            .find(|&p| {
                find_path(&g.map, start, p, |q| {
                    g.is_explored(q)
                        .then(|| g.map.at(q).unwrap().terrain.move_cost())
                        .flatten()
                        .map(u32::from)
                })
                .is_some()
            })
            .unwrap();
        g.apply(Command::Goto {
            unit: warrior,
            target,
        })
        .unwrap();
        for _ in 0..6 {
            g.apply(Command::EndTurn).unwrap();
        }
        assert_eq!(g.unit(warrior).unwrap().pos, target);
        assert!(g.explored.iter().filter(|&&e| e).count() > explored_before);
    }

    #[test]
    fn next_ready_unit_cycles() {
        let g = game();
        let a = g.next_ready_unit(None).unwrap();
        let b = g.next_ready_unit(Some(a)).unwrap();
        assert_ne!(a, b);
        let last = g.units.last().unwrap().id;
        assert_eq!(g.next_ready_unit(Some(last)), Some(a));
    }
}
