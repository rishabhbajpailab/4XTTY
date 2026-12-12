//! Game state and the rules that change it.
//!
//! Every change goes through [`Game::apply_as`] with a [`Command`], whether
//! it comes from the keyboard or from an AI player.

use serde::{Deserialize, Serialize};

use super::ai;
use super::building::{ALL_BUILDINGS, Building};
use super::city::{Build, CITY_NAMES, City};
use super::map::{Map, Pos, Terrain};
use super::path::find_path;
use super::rng::mix64;
use super::tech::{self, TECHS, Unlock};
use super::unit::{ALL_UNITS, MAX_HP, Unit, UnitKind};

pub const HUMAN: u8 = 0;
/// How far units and cities can see.
pub const VISION: u16 = 2;
/// Cities must be at least this far apart.
pub const MIN_CITY_DISTANCE: u16 = 4;
/// Tiles within this distance of a city are its territory.
pub const BORDER_RADIUS: u16 = 2;
/// Units supported for free: a base amount plus some per city. The rest
/// cost 1 gold a turn each.
pub const FREE_UNITS_BASE: usize = 3;
pub const FREE_UNITS_PER_CITY: usize = 2;
/// Gold per point of missing production when rush-buying.
pub const BUY_GOLD_PER_PROD: u32 = 2;
/// The game ends after this turn and the highest score wins.
pub const MAX_TURNS: u32 = 150;
pub const MAX_RIVALS: usize = 3;
/// Log lines kept in memory.
const LOG_LIMIT: usize = 100;

const RIVAL_NAMES: [&str; MAX_RIVALS] = ["the Varn", "the Ossari", "the Kel"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    /// Move (or attack) one step in a direction (dx, dy each -1..=1).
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
    /// Worker: build a farm or mine on its tile.
    Improve {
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
    SetProduction {
        city: u32,
        build: Build,
    },
    /// Finish the current build now for gold.
    Buy {
        city: u32,
    },
    EndTurn,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    Won(String),
    Lost(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Player {
    pub name: String,
    pub gold: i32,
    pub science: u32,
    /// Number of techs researched, in track order.
    pub techs: usize,
    /// Whether the human has seen this player yet.
    pub met: bool,
    /// Where this player's first city stood (the conquest target).
    pub capital: Option<Pos>,
    pub eliminated: bool,
}

impl Player {
    fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            gold: 10,
            science: 0,
            techs: 0,
            met: false,
            capital: None,
            eliminated: false,
        }
    }

    pub fn has(&self, unlock: Unlock) -> bool {
        tech::has(self.techs, unlock)
    }

    /// The tech being researched, if any remain.
    pub fn researching(&self) -> Option<&'static tech::Tech> {
        TECHS.get(self.techs)
    }
}

/// One row of the score table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Score {
    pub owner: u8,
    pub cities: usize,
    pub population: u32,
    pub techs: usize,
    pub total: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Game {
    pub map: Map,
    pub players: Vec<Player>,
    pub units: Vec<Unit>,
    pub cities: Vec<City>,
    pub turn: u32,
    pub log: Vec<String>,
    pub outcome: Option<Outcome>,
    explored: Vec<bool>,
    visible: Vec<bool>,
    next_id: u32,
    rng: u64,
}

impl Game {
    pub fn new(map: Map, rivals: usize) -> Self {
        let rivals = rivals.clamp(1, MAX_RIVALS);
        let n = map.len();
        let rng = mix64(map.seed ^ 0x0063_6F6D_6261);
        let mut players = vec![Player::new("You")];
        players.extend(RIVAL_NAMES[..rivals].iter().map(|&n| Player::new(n)));
        let mut game = Self {
            map,
            players,
            units: Vec::new(),
            cities: Vec::new(),
            turn: 1,
            log: Vec::new(),
            outcome: None,
            explored: vec![false; n],
            visible: vec![false; n],
            next_id: 1,
            rng,
        };
        let mut starts = Vec::new();
        for owner in 0..game.players.len() as u8 {
            let start = game.start_spot(&starts);
            starts.push(start);
            for kind in [UnitKind::Settler, UnitKind::Warrior, UnitKind::Scout] {
                game.spawn(owner, kind, start);
            }
        }
        game.refresh_vision();
        game.note("Settlers arrive. Press f to found a city.");
        game
    }

    /// The best starting tile: lots of land and food nearby, near the middle
    /// for the first player, and as far as possible from `avoid` after that.
    fn start_spot(&self, avoid: &[Pos]) -> Pos {
        let map = &self.map;
        let centre = Pos::new(map.width / 2, map.height / 2);
        map.positions()
            .filter(|&p| map.at(p).is_some_and(|t| t.terrain == Terrain::Grassland))
            .filter(|&p| !avoid.contains(&p))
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
                let score = match avoid.iter().map(|a| a.dist(p)).min() {
                    Some(d) => nearby + d.min(25) as i32 * 6,
                    None => nearby * 4 - p.dist(centre) as i32,
                };
                (score, std::cmp::Reverse(p))
            })
            .unwrap_or(centre)
    }

    pub(crate) fn roll(&mut self) -> u64 {
        self.rng = mix64(self.rng);
        self.rng
    }

    fn spawn(&mut self, owner: u8, kind: UnitKind, pos: Pos) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        self.units.push(Unit::new(id, owner, kind, pos));
        id
    }

    fn add_city(&mut self, owner: u8, pos: Pos) -> String {
        let own = self.cities.iter().filter(|c| c.owner == owner).count();
        let name = CITY_NAMES
            .get(self.cities.len())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("City {}", self.cities.len() + 1));
        let id = self.next_id;
        self.next_id += 1;
        self.cities
            .push(City::new(id, owner, name.clone(), pos, own == 0));
        let p = &mut self.players[owner as usize];
        if p.capital.is_none() {
            p.capital = Some(pos);
        }
        name
    }

    fn note(&mut self, msg: impl Into<String>) {
        self.log.push(format!("T{} {}", self.turn, msg.into()));
        if self.log.len() > LOG_LIMIT {
            self.log.remove(0);
        }
    }

    /// "Your" or "the Varn's", for log lines.
    fn whose(&self, owner: u8) -> String {
        if owner == HUMAN {
            "Your".into()
        } else {
            format!("{}'s", self.players[owner as usize].name)
        }
    }

    pub fn human(&self) -> &Player {
        &self.players[HUMAN as usize]
    }

    /// Players other than the human that are still in the game.
    pub fn rivals(&self) -> impl Iterator<Item = u8> + '_ {
        (1..self.players.len() as u8).filter(|&o| !self.players[o as usize].eliminated)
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

    /// Which player's territory a tile is in (nearest city within range).
    pub fn owner_of(&self, p: Pos) -> Option<u8> {
        self.cities
            .iter()
            .filter(|c| c.pos.dist(p) <= BORDER_RADIUS)
            .min_by_key(|c| (c.pos.dist(p), c.id))
            .map(|c| c.owner)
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

    /// What a player's city may build now, in menu order.
    pub fn build_options(&self, city: &City) -> Vec<Build> {
        let p = &self.players[city.owner as usize];
        let units = ALL_UNITS
            .into_iter()
            .filter(|&k| k.is_basic() || p.has(Unlock::Unit(k)))
            .map(Build::Unit);
        let buildings = ALL_BUILDINGS
            .into_iter()
            .filter(|&b| p.has(Unlock::Building(b)) && !city.has(b))
            .map(Build::Building);
        units.chain(buildings).collect()
    }

    /// Gold change per turn: city gold minus unit upkeep.
    pub fn gold_per_turn(&self, owner: u8) -> i32 {
        let income: i32 = self
            .cities
            .iter()
            .filter(|c| c.owner == owner)
            .map(|c| c.yields(&self.map).gold as i32)
            .sum();
        income - self.upkeep(owner)
    }

    pub fn upkeep(&self, owner: u8) -> i32 {
        let units = self.units.iter().filter(|u| u.owner == owner).count();
        let cities = self.cities.iter().filter(|c| c.owner == owner).count();
        units.saturating_sub(FREE_UNITS_BASE + cities * FREE_UNITS_PER_CITY) as i32
    }

    pub fn science_per_turn(&self, owner: u8) -> u32 {
        let philosophy = self.players[owner as usize].has(Unlock::Science);
        self.cities
            .iter()
            .filter(|c| c.owner == owner)
            .map(|c| c.science(philosophy))
            .sum()
    }

    /// Defensive strength of a unit where it stands.
    pub fn defence(&self, u: &Unit) -> f64 {
        let mut s = u.kind.strength() as f64;
        let terrain = self.map.at(u.pos).map(|t| t.terrain);
        let mut bonus = match terrain {
            Some(Terrain::Hills | Terrain::Forest) => 0.5,
            _ => 0.0,
        };
        if let Some(c) = self.city_at(u.pos) {
            bonus += 0.5;
            if c.has(Building::Walls) {
                bonus += 1.0;
            }
            if self.players[c.owner as usize].has(Unlock::CityDefence) {
                bonus += 0.25;
            }
        }
        s *= 1.0 + bonus;
        s
    }

    /// Scores: 5 per city, 2 per citizen, 3 per tech, 2 per building.
    pub fn scores(&self) -> Vec<Score> {
        (0..self.players.len() as u8)
            .map(|owner| {
                let mine = || self.cities.iter().filter(move |c| c.owner == owner);
                let cities = mine().count();
                let population: u32 = mine().map(|c| c.size as u32).sum();
                let buildings: usize = mine().map(|c| c.buildings.len()).sum();
                let techs = self.players[owner as usize].techs;
                let total =
                    5 * cities as u32 + 2 * population + 3 * techs as u32 + 2 * buildings as u32;
                Score {
                    owner,
                    cities,
                    population,
                    techs,
                    total,
                }
            })
            .collect()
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
        let foreign: Vec<u8> = self
            .units
            .iter()
            .map(|u| (u.owner, u.pos))
            .chain(self.cities.iter().map(|c| (c.owner, c.pos)))
            .filter(|&(o, p)| o != HUMAN && self.is_visible(p))
            .map(|(o, _)| o)
            .collect();
        for owner in foreign {
            let p = &mut self.players[owner as usize];
            if !p.met {
                p.met = true;
                let name = p.name.clone();
                self.note(format!("You meet {name}"));
            }
        }
    }

    fn own_unit(&self, owner: u8, id: u32) -> Result<&Unit, String> {
        match self.unit(id) {
            Some(u) if u.owner == owner => Ok(u),
            _ => Err("No such unit".into()),
        }
    }

    fn own_city_mut(&mut self, owner: u8, id: u32) -> Result<&mut City, String> {
        self.cities
            .iter_mut()
            .find(|c| c.id == id && c.owner == owner)
            .ok_or_else(|| "No such city".into())
    }

    /// Apply a command for the human player.
    pub fn apply(&mut self, cmd: Command) -> Result<(), String> {
        self.apply_as(HUMAN, cmd)
    }

    pub fn apply_as(&mut self, owner: u8, cmd: Command) -> Result<(), String> {
        if self.outcome.is_some() {
            return Err("The game is over".into());
        }
        match cmd {
            Command::Step { unit, dx, dy } => {
                let u = self.own_unit(owner, unit)?;
                let to = u.pos.offset(dx, dy).ok_or("Edge of the world")?;
                self.step(unit, to)?;
                if let Some(u) = self.unit_mut(unit) {
                    u.path.clear();
                }
                Ok(())
            }
            Command::Goto { unit, target } => self.goto(owner, unit, target),
            Command::FoundCity { unit } => self.found_city(owner, unit),
            Command::Improve { unit } => self.improve(owner, unit),
            Command::Skip { unit } => {
                self.own_unit(owner, unit)?;
                if let Some(u) = self.unit_mut(unit) {
                    u.skipped = true;
                }
                Ok(())
            }
            Command::Wake { unit } => {
                self.own_unit(owner, unit)?;
                if let Some(u) = self.unit_mut(unit) {
                    u.skipped = false;
                    u.path.clear();
                }
                Ok(())
            }
            Command::CycleProduction { city } => {
                let c = self.own_city_mut(owner, city)?.clone();
                let options = self.build_options(&c);
                let i = options.iter().position(|&b| b == c.producing);
                let next = options[i.map_or(0, |i| (i + 1) % options.len())];
                self.own_city_mut(owner, city)?.producing = next;
                Ok(())
            }
            Command::SetProduction { city, build } => {
                let c = self.own_city_mut(owner, city)?.clone();
                if !self.build_options(&c).contains(&build) {
                    return Err(format!("{} cannot build that", c.name));
                }
                self.own_city_mut(owner, city)?.producing = build;
                Ok(())
            }
            Command::Buy { city } => self.buy(owner, city),
            Command::EndTurn => {
                if owner == HUMAN {
                    self.end_turn();
                }
                Ok(())
            }
        }
    }

    /// Move one tile, attacking any enemy there. Entering costs the
    /// terrain's move cost, but a unit with any moves left may always make
    /// one more step.
    fn step(&mut self, id: u32, to: Pos) -> Result<(), String> {
        let u = self.unit(id).cloned().ok_or("No such unit")?;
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

        if self.units_at(to).any(|e| e.owner != u.owner) {
            if !u.kind.is_military() {
                return Err(format!("A {} cannot attack", u.kind.name()));
            }
            return self.attack(id, to);
        }
        let enemy_city = self
            .city_at(to)
            .filter(|c| c.owner != u.owner)
            .map(|c| c.id);
        if enemy_city.is_some() && !u.kind.is_military() {
            return Err(format!("A {} cannot capture cities", u.kind.name()));
        }
        let in_city = self.city_at(to).is_some();
        if u.kind.is_military()
            && !in_city
            && self
                .units_at(to)
                .any(|o| o.kind.is_military() && o.id != id)
        {
            return Err("Only one military unit per tile outside cities".into());
        }

        let moved = self.unit_mut(id).expect("checked above");
        moved.pos = to;
        moved.moves_left = moved.moves_left.saturating_sub(cost);
        if let Some(city) = enemy_city {
            self.capture(city, u.owner);
        }
        self.refresh_vision();
        Ok(())
    }

    /// One round of combat. The attacker deals 3 x its strength / the
    /// defender's (±1) and takes the reverse back. Ends the attacker's turn.
    fn attack(&mut self, id: u32, to: Pos) -> Result<(), String> {
        let attacker = self.unit(id).cloned().ok_or("No such unit")?;
        // The strongest defender on the tile fights.
        let defender = self
            .units_at(to)
            .filter(|d| d.owner != attacker.owner)
            .max_by(|a, b| self.defence(a).total_cmp(&self.defence(b)))
            .cloned()
            .ok_or("Nothing to attack")?;

        let att = attacker.kind.strength() as f64;
        let def = self.defence(&defender);
        let (to_def, to_att) = if def <= 0.0 {
            (MAX_HP, 0)
        } else {
            let r1 = (self.roll() % 3) as i32 - 1;
            let r2 = (self.roll() % 3) as i32 - 1;
            let hit = |a: f64, d: f64, r: i32| ((3.0 * a / d).round() as i32 + r).max(0) as u8;
            (hit(att, def, r1).max(1), hit(def, att, r2))
        };

        let dhp = defender.hp.saturating_sub(to_def);
        let ahp = attacker.hp.saturating_sub(to_att);
        if let Some(d) = self.unit_mut(defender.id) {
            d.hp = dhp;
            d.fought = true;
        }
        if let Some(a) = self.unit_mut(id) {
            a.hp = ahp;
            a.moves_left = 0;
            a.fought = true;
        }
        if attacker.owner == HUMAN || defender.owner == HUMAN {
            let a = format!("{} {}", self.whose(attacker.owner), attacker.kind.name());
            let d = format!(
                "{} {}",
                self.whose(defender.owner).to_lowercase(),
                defender.kind.name()
            );
            if dhp == 0 {
                self.note(format!("{a} destroyed {d}"));
            } else {
                self.note(format!("{a} hit {d} ({dhp} hp left)"));
            }
            if ahp == 0 {
                self.note(format!("{a} died attacking"));
            }
        }
        if dhp == 0 {
            self.units.retain(|u| u.id != defender.id);
        }
        if ahp == 0 {
            self.units.retain(|u| u.id != id);
        }
        self.refresh_vision();
        Ok(())
    }

    fn capture(&mut self, city_id: u32, new_owner: u8) {
        let Some(city) = self.cities.iter_mut().find(|c| c.id == city_id) else {
            return;
        };
        let old_owner = city.owner;
        city.owner = new_owner;
        city.size = city.size.saturating_sub(1).max(1);
        city.prod = 0;
        city.food = 0;
        city.capital = false;
        city.producing = Build::Unit(UnitKind::Warrior);
        city.buildings.retain(|&b| b != Building::Walls);
        let name = city.name.clone();
        // Any civilians left inside are lost.
        let pos = city.pos;
        self.units.retain(|u| u.pos != pos || u.owner == new_owner);
        if new_owner == HUMAN {
            self.note(format!("You captured {name}!"));
        } else if old_owner == HUMAN {
            let who = self.players[new_owner as usize].name.clone();
            self.note(format!("{who} captured your city {name}!"));
        }
    }

    fn goto(&mut self, owner: u8, id: u32, target: Pos) -> Result<(), String> {
        let from = self.own_unit(owner, id)?.pos;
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

    /// Follow a unit's stored path as far as its moves allow. Stops before
    /// walking into enemies rather than attacking by accident.
    fn advance(&mut self, id: u32) {
        while let Some(u) = self.unit(id) {
            let Some(&next) = u.path.first() else { break };
            let owner = u.owner;
            let blocked = self.units_at(next).any(|o| o.owner != owner)
                || self.city_at(next).is_some_and(|c| c.owner != owner);
            if u.moves_left == 0 {
                break;
            }
            if blocked || self.step(id, next).is_err() {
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

    /// Why a Settler could not found a city at `pos`, if it can't.
    pub fn found_error(&self, owner: u8, pos: Pos) -> Option<String> {
        if self.map.at(pos).is_none_or(|t| t.terrain == Terrain::Water) {
            return Some("Cities must be on land".into());
        }
        if let Some(c) = self
            .cities
            .iter()
            .find(|c| c.pos.dist(pos) < MIN_CITY_DISTANCE)
        {
            return Some(format!("Too close to {}", c.name));
        }
        if self.owner_of(pos).is_some_and(|o| o != owner) {
            return Some("That land belongs to someone else".into());
        }
        None
    }

    fn found_city(&mut self, owner: u8, id: u32) -> Result<(), String> {
        let u = self.own_unit(owner, id)?;
        if u.kind != UnitKind::Settler {
            return Err("Only a Settler can found a city".into());
        }
        let pos = u.pos;
        if let Some(e) = self.found_error(owner, pos) {
            return Err(e);
        }
        let name = self.add_city(owner, pos);
        self.units.retain(|u| u.id != id);
        self.refresh_vision();
        if owner == HUMAN {
            self.note(format!("{name} is founded"));
        }
        Ok(())
    }

    fn improve(&mut self, owner: u8, id: u32) -> Result<(), String> {
        let u = self.own_unit(owner, id)?;
        if u.kind != UnitKind::Worker {
            return Err("Only a Worker can improve land".into());
        }
        if u.moves_left == 0 {
            return Err("Worker has no moves left".into());
        }
        let pos = u.pos;
        let tile = self.map.at_mut(pos).ok_or("Edge of the world")?;
        if !tile.can_improve() {
            return Err("Nothing to improve here".into());
        }
        tile.improved = true;
        let what = if tile.terrain == Terrain::Grassland {
            "farm"
        } else {
            "mine"
        };
        if let Some(u) = self.unit_mut(id) {
            u.moves_left = 0;
        }
        if owner == HUMAN {
            self.note(format!("Worker built a {what}"));
        }
        Ok(())
    }

    /// Gold needed to finish a city's build now.
    pub fn buy_cost(&self, city: &City) -> u32 {
        city.producing.cost().saturating_sub(city.prod) * BUY_GOLD_PER_PROD
    }

    fn buy(&mut self, owner: u8, id: u32) -> Result<(), String> {
        let city = self.own_city_mut(owner, id)?.clone();
        let cost = self.buy_cost(&city) as i32;
        if cost == 0 {
            return Err("Already finished; it completes at end of turn".into());
        }
        let gold = self.players[owner as usize].gold;
        if gold < cost {
            return Err(format!("Need {cost} gold, you have {gold}"));
        }
        self.players[owner as usize].gold -= cost;
        let c = self.own_city_mut(owner, id)?;
        c.prod = c.producing.cost();
        let msg = format!(
            "Bought {} in {} for {cost} gold",
            c.producing.name(),
            c.name
        );
        if owner == HUMAN {
            self.note(msg);
        }
        Ok(())
    }

    fn end_turn(&mut self) {
        let rivals: Vec<u8> = self.rivals().collect();
        for owner in rivals {
            ai::take_turn(self, owner);
        }

        let mut spawns = Vec::new();
        let mut notes = Vec::new();
        let mut built = Vec::new();
        for city in &mut self.cities {
            let mine = city.owner == HUMAN;
            let y = city.yields(&self.map);
            city.food += city.food_surplus(&self.map);
            if city.food >= city.growth_threshold() {
                city.food = 0;
                city.size += 1;
                if mine {
                    notes.push(format!("{} grows to size {}", city.name, city.size));
                }
            } else if city.food < 0 {
                city.food = 0;
                if city.size > 1 {
                    city.size -= 1;
                    if mine {
                        notes.push(format!("{} is starving", city.name));
                    }
                }
            }

            let cost = city.producing.cost();
            let before = city.prod;
            city.prod = (before + y.prod as u32).min(cost);
            if city.prod < cost {
                continue;
            }
            match city.producing {
                Build::Unit(UnitKind::Settler) if city.size < 2 => {
                    if before < cost && mine {
                        notes.push(format!(
                            "{} must reach size 2 to build a Settler",
                            city.name
                        ));
                    }
                }
                Build::Unit(kind) => {
                    city.prod = 0;
                    if kind == UnitKind::Settler {
                        city.size -= 1;
                    }
                    spawns.push((city.owner, kind, city.pos));
                    if mine {
                        notes.push(format!("{} built a {}", city.name, kind.name()));
                    }
                }
                Build::Building(b) => {
                    city.prod = 0;
                    city.buildings.push(b);
                    built.push(city.id);
                    if mine {
                        notes.push(format!("{} built a {}", city.name, b.name()));
                    }
                }
            }
        }
        for (owner, kind, pos) in spawns {
            self.spawn(owner, kind, pos);
        }
        // A finished building can't be built twice: move on to a Warrior.
        for id in built {
            if let Some(c) = self.cities.iter_mut().find(|c| c.id == id) {
                c.producing = Build::Unit(UnitKind::Warrior);
            }
        }

        // Gold, upkeep and research for every player.
        for owner in 0..self.players.len() as u8 {
            let gold = self.gold_per_turn(owner);
            let science = self.science_per_turn(owner);
            let p = &mut self.players[owner as usize];
            p.gold += gold;
            if let Some(t) = p.researching() {
                p.science += science;
                let need = tech::cost(p.techs);
                if p.science >= need {
                    p.science -= need;
                    p.techs += 1;
                    if owner == HUMAN {
                        notes.push(format!("Discovered {} ({})", t.name, t.unlock.describe()));
                    }
                }
            }
            if self.players[owner as usize].gold < 0 {
                self.players[owner as usize].gold = 0;
                let victim = self
                    .units
                    .iter()
                    .rposition(|u| u.owner == owner && !self.cities.iter().any(|c| c.pos == u.pos));
                if let Some(i) = victim {
                    let u = self.units.remove(i);
                    if owner == HUMAN {
                        notes.push(format!("Out of gold: your {} disbands", u.kind.name()));
                    }
                }
            }
        }

        self.turn += 1;
        for n in notes {
            self.note(n);
        }
        // Units that neither moved nor fought heal, faster in a friendly city.
        let cities: Vec<(Pos, u8)> = self.cities.iter().map(|c| (c.pos, c.owner)).collect();
        for u in &mut self.units {
            if u.moves_left == u.kind.moves() && !u.fought && u.hp < MAX_HP {
                let heal = if cities.contains(&(u.pos, u.owner)) {
                    3
                } else {
                    1
                };
                u.hp = (u.hp + heal).min(MAX_HP);
            }
            u.moves_left = u.kind.moves();
            u.skipped = false;
            u.fought = false;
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
        self.check_end();
    }

    /// A player with no cities and no Settlers is out.
    fn is_dead(&self, owner: u8) -> bool {
        !self.cities.iter().any(|c| c.owner == owner)
            && !self
                .units
                .iter()
                .any(|u| u.owner == owner && u.kind == UnitKind::Settler)
    }

    fn check_end(&mut self) {
        for owner in self.rivals().collect::<Vec<_>>() {
            if self.is_dead(owner) {
                self.players[owner as usize].eliminated = true;
                self.units.retain(|u| u.owner != owner);
                let name = self.players[owner as usize].name.clone();
                self.note(format!("{name} have been destroyed"));
            }
        }
        if self.is_dead(HUMAN) {
            self.outcome = Some(Outcome::Lost("You have no cities left.".into()));
            return;
        }
        // Conquest: hold every rival's original capital (or they are gone).
        let conquered = (1..self.players.len()).all(|o| {
            let p = &self.players[o];
            p.eliminated
                || p.capital
                    .is_some_and(|c| self.city_at(c).is_some_and(|c| c.owner == HUMAN))
        });
        if conquered {
            self.outcome = Some(Outcome::Won(
                "Conquest: every rival capital is yours.".into(),
            ));
            return;
        }
        if self.turn > MAX_TURNS {
            let scores = self.scores();
            let mine = scores[HUMAN as usize].total;
            let best = scores
                .iter()
                .filter(|s| s.owner != HUMAN && !self.players[s.owner as usize].eliminated)
                .map(|s| s.total)
                .max()
                .unwrap_or(0);
            self.outcome = Some(if mine > best {
                Outcome::Won(format!("Score victory: {mine} to {best}."))
            } else {
                Outcome::Lost(format!("Out of time: {mine} to {best}."))
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mapgen;

    const RIVAL: u8 = 1;

    /// One rival who has already founded its capital.
    fn game() -> Game {
        let mut g = Game::new(mapgen::generate(42, 60, 30), 1);
        let settler = g
            .units
            .iter()
            .find(|u| u.owner == RIVAL && u.kind == UnitKind::Settler)
            .unwrap()
            .id;
        g.apply_as(RIVAL, Command::FoundCity { unit: settler })
            .unwrap();
        g
    }

    fn first(g: &Game, kind: UnitKind) -> u32 {
        g.units
            .iter()
            .find(|u| u.kind == kind && u.owner == HUMAN)
            .unwrap()
            .id
    }

    fn found(g: &mut Game) -> u32 {
        g.apply(Command::FoundCity {
            unit: first(g, UnitKind::Settler),
        })
        .unwrap();
        g.cities.iter().find(|c| c.owner == HUMAN).unwrap().id
    }

    fn own_city(g: &Game) -> &City {
        g.cities.iter().find(|c| c.owner == HUMAN).unwrap()
    }

    fn rival_city(g: &Game) -> &City {
        g.cities.iter().find(|c| c.owner == RIVAL).unwrap()
    }

    /// A grassland tile next to `p` with nobody on it.
    fn open_neighbour(g: &Game, p: Pos) -> Pos {
        g.map
            .around(p, 1)
            .find(|&q| {
                q != p
                    && g.map.at(q).unwrap().terrain == Terrain::Grassland
                    && g.units_at(q).next().is_none()
                    && g.city_at(q).is_none()
            })
            .expect("an open neighbour")
    }

    fn step_to(g: &mut Game, unit: u32, to: Pos) -> Result<(), String> {
        let from = g.unit(unit).unwrap().pos;
        g.apply(Command::Step {
            unit,
            dx: to.x as i32 - from.x as i32,
            dy: to.y as i32 - from.y as i32,
        })
    }

    #[test]
    fn starts_with_units_and_a_distant_rival() {
        let g = game();
        let mine: Vec<_> = g.units.iter().filter(|u| u.owner == HUMAN).collect();
        assert_eq!(mine.len(), 3);
        let pos = mine[0].pos;
        assert_eq!(g.map.at(pos).unwrap().terrain, Terrain::Grassland);
        assert!(g.is_visible(pos) && g.is_explored(pos));
        let rival = rival_city(&g);
        assert!(rival.pos.dist(pos) > 10, "rival too close");
        assert!(!g.is_visible(rival.pos));
    }

    #[test]
    fn found_city_consumes_settler_and_blocks_close_cities() {
        let mut g = game();
        let settler = first(&g, UnitKind::Settler);
        found(&mut g);
        assert!(own_city(&g).capital);
        assert!(g.unit(settler).is_none());
        let warrior = first(&g, UnitKind::Warrior);
        assert!(g.apply(Command::FoundCity { unit: warrior }).is_err());

        let pos = own_city(&g).pos;
        let id = g.spawn(HUMAN, UnitKind::Settler, pos);
        let err = g.apply(Command::FoundCity { unit: id }).unwrap_err();
        assert!(err.contains("Too close"), "{err}");
    }

    #[test]
    fn steps_cost_moves_and_water_blocks() {
        let mut g = game();
        let scout = first(&g, UnitKind::Scout);
        let start = g.unit(scout).unwrap().pos;
        let land = open_neighbour(&g, start);
        step_to(&mut g, scout, land).unwrap();
        assert_eq!(g.unit(scout).unwrap().pos, land);
        assert_eq!(g.unit(scout).unwrap().moves_left, 2);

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
        let err = step_to(&mut g, scout, sea).unwrap_err();
        assert!(err.contains("water"), "{err}");
    }

    #[test]
    fn one_military_unit_per_tile_outside_cities() {
        let mut g = game();
        let warrior = first(&g, UnitKind::Warrior);
        let scout = first(&g, UnitKind::Scout);
        let next = open_neighbour(&g, g.unit(warrior).unwrap().pos);
        step_to(&mut g, warrior, next).unwrap();
        let err = step_to(&mut g, scout, next).unwrap_err();
        assert!(err.contains("one military"), "{err}");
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
    fn cities_grow_build_and_research() {
        let mut g = game();
        found(&mut g);
        let units_before = g.units.len();
        for _ in 0..40 {
            g.apply(Command::EndTurn).unwrap();
        }
        assert!(own_city(&g).size > 1, "city never grew");
        assert!(g.units.len() > units_before, "nothing was built");
        assert!(g.log.iter().any(|l| l.contains("built a Warrior")));
        assert!(g.human().techs >= 2, "techs: {}", g.human().techs);
        assert!(g.log.iter().any(|l| l.contains("Discovered Agriculture")));
    }

    #[test]
    fn build_options_grow_with_tech() {
        let mut g = game();
        let id = found(&mut g);
        let c = g.city(id).unwrap().clone();
        assert_eq!(g.build_options(&c).len(), 4);
        g.players[HUMAN as usize].techs = 2;
        let opts = g.build_options(&c);
        assert!(opts.contains(&Build::Unit(UnitKind::Worker)));
        assert!(opts.contains(&Build::Building(Building::Granary)));
        g.apply(Command::CycleProduction { city: id }).unwrap();
        assert_eq!(
            g.city(id).unwrap().producing,
            Build::Unit(UnitKind::Settler)
        );
    }

    #[test]
    fn buildings_complete_and_apply() {
        let mut g = game();
        let id = found(&mut g);
        g.players[HUMAN as usize].techs = 3;
        let food_before = g.city(id).unwrap().yields(&g.map).food;
        g.cities.iter_mut().find(|c| c.id == id).unwrap().producing =
            Build::Building(Building::Granary);
        g.players[HUMAN as usize].gold = 1000;
        g.apply(Command::Buy { city: id }).unwrap();
        g.apply(Command::EndTurn).unwrap();
        let c = g.city(id).unwrap();
        assert!(c.has(Building::Granary));
        assert!(c.yields(&g.map).food >= food_before + 2);
        assert!(
            !g.build_options(c)
                .contains(&Build::Building(Building::Granary))
        );
    }

    #[test]
    fn buying_needs_gold() {
        let mut g = game();
        let id = found(&mut g);
        g.players[HUMAN as usize].gold = 0;
        assert!(g.apply(Command::Buy { city: id }).is_err());
        g.players[HUMAN as usize].gold = 100;
        g.apply(Command::Buy { city: id }).unwrap();
        assert_eq!(g.human().gold, 100 - 30);
    }

    #[test]
    fn upkeep_and_bankruptcy_disband_units() {
        let mut g = game();
        found(&mut g);
        let pos = own_city(&g).pos;
        let away = open_neighbour(&g, pos);
        for _ in 0..6 {
            g.spawn(HUMAN, UnitKind::Scout, away);
        }
        assert!(g.upkeep(HUMAN) > 0);
        g.players[HUMAN as usize].gold = 0;
        let before = g.units.iter().filter(|u| u.owner == HUMAN).count();
        g.apply(Command::EndTurn).unwrap();
        let after = g.units.iter().filter(|u| u.owner == HUMAN).count();
        assert!(after < before + 1, "no unit disbanded");
        assert!(g.log.iter().any(|l| l.contains("disbands")));
    }

    #[test]
    fn worker_improves_tile_once() {
        let mut g = game();
        let pos = g.unit(first(&g, UnitKind::Warrior)).unwrap().pos;
        let w = g.spawn(HUMAN, UnitKind::Worker, pos);
        let before = g.map.at(pos).unwrap().yields();
        g.apply(Command::Improve { unit: w }).unwrap();
        assert_eq!(g.map.at(pos).unwrap().yields().food, before.food + 1);
        g.apply(Command::EndTurn).unwrap();
        assert!(g.apply(Command::Improve { unit: w }).is_err());
    }

    /// Put a human unit next to the rival city and return (unit, city pos).
    fn beside_rival(g: &mut Game, kind: UnitKind) -> (u32, Pos) {
        let rc = rival_city(g).pos;
        let spot = open_neighbour(g, rc);
        (g.spawn(HUMAN, kind, spot), rc)
    }

    #[test]
    fn attacking_damages_both_sides_and_ends_turn() {
        let mut g = game();
        let (sword, rc) = beside_rival(&mut g, UnitKind::Swordsman);
        step_to(&mut g, sword, rc).unwrap();
        let s = g.unit(sword).unwrap();
        assert_eq!(s.moves_left, 0);
        assert_ne!(s.pos, rc, "attacker must not enter a defended city");
        let defender = g.units.iter().find(|u| u.owner == RIVAL).unwrap();
        assert!(defender.hp < MAX_HP);
        assert!(
            g.log
                .iter()
                .any(|l| l.contains("hit") || l.contains("destroyed"))
        );
    }

    #[test]
    fn civilians_cannot_attack() {
        let mut g = game();
        let (settler, rc) = beside_rival(&mut g, UnitKind::Settler);
        assert!(step_to(&mut g, settler, rc).is_err());
    }

    #[test]
    fn undefended_city_is_captured() {
        let mut g = game();
        g.units.retain(|u| u.owner != RIVAL);
        let (warrior, rc) = beside_rival(&mut g, UnitKind::Warrior);
        step_to(&mut g, warrior, rc).unwrap();
        let c = g.city_at(rc).unwrap();
        assert_eq!(c.owner, HUMAN);
        assert!(g.log.iter().any(|l| l.contains("captured")));
    }

    #[test]
    fn repeated_attacks_eventually_win() {
        let mut g = game();
        let (sword, rc) = beside_rival(&mut g, UnitKind::Swordsman);
        for _ in 0..30 {
            if g.city_at(rc).unwrap().owner == HUMAN || g.unit(sword).is_none() {
                break;
            }
            g.unit_mut(sword).unwrap().hp = MAX_HP;
            let _ = step_to(&mut g, sword, rc);
            g.apply(Command::EndTurn).unwrap();
            // Keep the rival from rebuilding defenders for this test.
            g.cities.iter_mut().for_each(|c| c.prod = 0);
        }
        assert_eq!(g.city_at(rc).unwrap().owner, HUMAN);
    }

    #[test]
    fn defence_bonuses_stack() {
        let g = game();
        let defender = g.units.iter().find(|u| u.owner == RIVAL).unwrap();
        // Warrior (2) in a city: +50% => 3.
        assert!((g.defence(defender) - 3.0).abs() < 1e-9);
    }

    #[test]
    fn borders_and_meeting() {
        let mut g = game();
        let rc = rival_city(&g).pos;
        assert_eq!(g.owner_of(rc), Some(RIVAL));
        assert!(!g.players[RIVAL as usize].met);
        let near = open_neighbour(&g, rc);
        let scout = first(&g, UnitKind::Scout);
        g.unit_mut(scout).unwrap().pos = near;
        g.refresh_vision();
        assert!(g.players[RIVAL as usize].met);
        assert!(g.log.iter().any(|l| l.contains("You meet")));
    }

    #[test]
    fn goto_travels_over_turns_and_explores() {
        let mut g = game();
        let warrior = first(&g, UnitKind::Warrior);
        let start = g.unit(warrior).unwrap().pos;
        let explored_before = g.explored.iter().filter(|&&e| e).count();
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
        let last = g.units.iter().rfind(|u| u.owner == HUMAN).unwrap().id;
        assert_eq!(g.next_ready_unit(Some(last)), Some(a));
    }
}
