//! Rival players: a simple priority list per city and unit, no search.
//!
//! The AI issues the same [`Command`]s as the human. It sees the whole map
//! (no fog of war), which keeps it simple and makes up for weak tactics.

use super::building::Building;
use super::city::Build;
use super::game::{Command, Game};
use super::map::Pos;
use super::path::find_path;
use super::unit::{Unit, UnitKind};

/// Turn after which rivals go on the offensive regardless of army size.
const AGGRESSION_TURN: u32 = 40;
/// Most cities a rival tries to found before it stops making Settlers.
const MAX_CITIES: usize = 5;
/// How far a Settler looks for a city site.
const SETTLE_RANGE: u16 = 8;

pub fn take_turn(game: &mut Game, owner: u8) {
    choose_production(game, owner);
    maybe_buy(game, owner);
    let ids: Vec<u32> = game
        .units
        .iter()
        .filter(|u| u.owner == owner)
        .map(|u| u.id)
        .collect();
    let garrison = garrison_ids(game, owner);
    for id in ids {
        let Some(u) = game.unit(id).cloned() else {
            continue; // died earlier this turn
        };
        match u.kind {
            UnitKind::Settler => settle(game, &u),
            UnitKind::Worker => work(game, &u),
            _ if garrison.contains(&id) => {
                strike_adjacent(game, &u);
            }
            _ => fight(game, &u),
        }
    }
}

/// One military unit per city stays home.
fn garrison_ids(game: &Game, owner: u8) -> Vec<u32> {
    game.cities
        .iter()
        .filter(|c| c.owner == owner)
        .filter_map(|c| {
            game.units_at(c.pos)
                .filter(|u| u.owner == owner && u.kind.is_military())
                .map(|u| u.id)
                .min()
        })
        .collect()
}

fn best_military(options: &[Build]) -> Build {
    options
        .iter()
        .copied()
        .filter_map(|b| match b {
            Build::Unit(k) if k.is_military() && k != UnitKind::Scout => Some((k.strength(), b)),
            _ => None,
        })
        .max_by_key(|&(s, _)| s)
        .map(|(_, b)| b)
        .unwrap_or(Build::Unit(UnitKind::Warrior))
}

fn choose_production(game: &mut Game, owner: u8) {
    let cities: Vec<_> = game
        .cities
        .iter()
        .filter(|c| c.owner == owner)
        .cloned()
        .collect();
    let settlers = game
        .units
        .iter()
        .filter(|u| u.owner == owner && u.kind == UnitKind::Settler)
        .count();
    let workers = game
        .units
        .iter()
        .filter(|u| u.owner == owner && u.kind == UnitKind::Worker)
        .count();
    let army = game
        .units
        .iter()
        .filter(|u| u.owner == owner && u.kind.is_military())
        .count();
    let mut planned_settlers = settlers;
    for city in &cities {
        let options = game.build_options(city);
        let defended = game
            .units_at(city.pos)
            .any(|u| u.owner == owner && u.kind.is_military());
        let building = [
            Building::Granary,
            Building::Workshop,
            Building::Library,
            Building::Market,
            Building::Walls,
        ]
        .into_iter()
        .map(Build::Building)
        .find(|b| options.contains(b));

        let pick = if !defended {
            best_military(&options)
        } else if cities.len() + planned_settlers < MAX_CITIES
            && city.size >= 2
            && planned_settlers == 0
        {
            planned_settlers += 1;
            Build::Unit(UnitKind::Settler)
        } else if workers < cities.len() && options.contains(&Build::Unit(UnitKind::Worker)) {
            Build::Unit(UnitKind::Worker)
        } else if army < cities.len() * 2 {
            best_military(&options)
        } else if let Some(b) = building {
            b
        } else {
            best_military(&options)
        };
        // Don't throw away progress on a building for a minor preference.
        let keep = matches!(city.producing, Build::Building(_))
            && city.prod > 0
            && options.contains(&city.producing)
            && defended;
        if !keep && pick != city.producing {
            let _ = game.apply_as(
                owner,
                Command::SetProduction {
                    city: city.id,
                    build: pick,
                },
            );
        }
    }
}

fn maybe_buy(game: &mut Game, owner: u8) {
    let gold = game.players[owner as usize].gold;
    if gold < 60 {
        return;
    }
    let target = game
        .cities
        .iter()
        .filter(|c| c.owner == owner)
        .map(|c| (game.buy_cost(c), c.id))
        .filter(|&(cost, _)| cost > 0 && (cost as i32) <= gold - 20)
        .min();
    if let Some((_, city)) = target {
        let _ = game.apply_as(owner, Command::Buy { city });
    }
}

/// Land path cost that avoids tiles where our own military already stands.
fn path_to(game: &Game, u: &Unit, target: Pos) -> Option<Vec<Pos>> {
    find_path(&game.map, u.pos, target, |p| {
        let blocked = p != target
            && game.city_at(p).is_none()
            && game
                .units_at(p)
                .any(|o| o.owner == u.owner && o.kind.is_military() && o.id != u.id);
        if blocked {
            return None;
        }
        game.map
            .at(p)
            .and_then(|t| t.terrain.move_cost())
            .map(u32::from)
    })
}

/// Take up to `max` steps along a path toward `target`. Returns false if
/// the unit could not move at all.
fn walk(game: &mut Game, id: u32, target: Pos, stop_before_enemy: bool) -> bool {
    let mut moved = false;
    for _ in 0..4 {
        let Some(u) = game.unit(id).cloned() else {
            break;
        };
        if u.moves_left == 0 || u.pos == target {
            break;
        }
        let Some(path) = path_to(game, &u, target) else {
            break;
        };
        let Some(&next) = path.first() else { break };
        let hostile = game.units_at(next).any(|o| o.owner != u.owner)
            || game.city_at(next).is_some_and(|c| c.owner != u.owner);
        if hostile && stop_before_enemy {
            break;
        }
        let (dx, dy) = (
            next.x as i32 - u.pos.x as i32,
            next.y as i32 - u.pos.y as i32,
        );
        if game
            .apply_as(u.owner, Command::Step { unit: id, dx, dy })
            .is_err()
        {
            break;
        }
        moved = true;
    }
    moved
}

fn site_score(game: &Game, p: Pos) -> i32 {
    game.map
        .around(p, 1)
        .filter_map(|q| game.map.at(q))
        .map(|t| {
            let y = t.yields();
            y.food as i32 * 2 + y.prod as i32 + y.gold as i32
        })
        .sum()
}

fn settle(game: &mut Game, u: &Unit) {
    let owner = u.owner;
    if game.found_error(owner, u.pos).is_none() && site_score(game, u.pos) >= 12 {
        let _ = game.apply_as(owner, Command::FoundCity { unit: u.id });
        return;
    }
    let site = game
        .map
        .around(u.pos, SETTLE_RANGE)
        .filter(|&p| game.found_error(owner, p).is_none())
        .filter(|&p| game.units_at(p).all(|o| o.owner == owner))
        .max_by_key(|&p| (site_score(game, p) * 2 - p.dist(u.pos) as i32 * 3, p));
    match site {
        Some(p) if p == u.pos => {
            let _ = game.apply_as(owner, Command::FoundCity { unit: u.id });
        }
        Some(p) => {
            if !walk(game, u.id, p, true) {
                // Stuck: settle here if allowed rather than wander forever.
                let _ = game.apply_as(owner, Command::FoundCity { unit: u.id });
            }
        }
        None => {
            let _ = game.apply_as(owner, Command::FoundCity { unit: u.id });
        }
    }
}

fn work(game: &mut Game, u: &Unit) {
    let owner = u.owner;
    let here = game.map.at(u.pos).is_some_and(|t| t.can_improve());
    if here && game.owner_of(u.pos) == Some(owner) {
        let _ = game.apply_as(owner, Command::Improve { unit: u.id });
        return;
    }
    let target = game
        .cities
        .iter()
        .filter(|c| c.owner == owner)
        .flat_map(|c| c.worked_tiles(&game.map))
        .filter(|&p| game.map.at(p).is_some_and(|t| t.can_improve()))
        .filter(|&p| game.units_at(p).all(|o| o.owner == owner))
        .min_by_key(|&p| (p.dist(u.pos), p));
    if let Some(p) = target {
        walk(game, u.id, p, true);
    }
}

/// Attack a neighbouring enemy if the odds look good.
fn strike_adjacent(game: &mut Game, u: &Unit) -> bool {
    let att = u.kind.strength() as f64 * u.hp as f64 / 10.0;
    let target = game
        .map
        .around(u.pos, 1)
        .filter(|&p| p != u.pos)
        .filter_map(|p| {
            game.units_at(p)
                .filter(|e| e.owner != u.owner)
                .map(|e| game.defence(e) * e.hp as f64 / 10.0)
                .reduce(f64::max)
                .map(|d| (p, d))
        })
        .filter(|&(_, d)| att >= d * 0.8)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((p, _)) = target {
        let (dx, dy) = (p.x as i32 - u.pos.x as i32, p.y as i32 - u.pos.y as i32);
        return game
            .apply_as(u.owner, Command::Step { unit: u.id, dx, dy })
            .is_ok();
    }
    false
}

fn fight(game: &mut Game, u: &Unit) {
    let owner = u.owner;
    if strike_adjacent(game, u) {
        return;
    }
    // Hurt units rest until mostly healed.
    if u.hp < 6 {
        return;
    }
    let cities = game.cities.iter().filter(|c| c.owner == owner).count();
    let army = game
        .units
        .iter()
        .filter(|o| o.owner == owner && o.kind.is_military())
        .count();
    let aggressive = game.turn >= AGGRESSION_TURN || army >= cities * 2 + 3;
    if !aggressive || u.kind == UnitKind::Scout {
        // Stay near home: move into the least defended own city.
        let home = game
            .cities
            .iter()
            .filter(|c| c.owner == owner)
            .min_by_key(|c| {
                let d = game
                    .units_at(c.pos)
                    .filter(|o| o.owner == owner && o.kind.is_military())
                    .count();
                (d, c.pos.dist(u.pos), c.id)
            })
            .map(|c| c.pos);
        if let Some(home) = home
            && home.dist(u.pos) > 1
        {
            walk(game, u.id, home, true);
        }
        return;
    }
    let target = game
        .cities
        .iter()
        .filter(|c| c.owner != owner)
        .min_by_key(|c| (c.pos.dist(u.pos), c.id))
        .map(|c| c.pos);
    if let Some(t) = target {
        // March until adjacent, then attack or walk in if it is empty.
        if t.dist(u.pos) > 1 {
            walk(game, u.id, t, true);
        }
        if let Some(u) = game.unit(u.id).cloned()
            && u.moves_left > 0
            && t.dist(u.pos) == 1
        {
            if game.units_at(t).any(|o| o.owner != owner) {
                strike_adjacent(game, &u);
            } else {
                walk(game, u.id, t, false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::game::{HUMAN, Outcome};
    use crate::mapgen;

    fn game(seed: u64, rivals: usize) -> Game {
        Game::new(mapgen::generate(seed, 60, 30), rivals)
    }

    #[test]
    fn rivals_found_cities_early() {
        let mut g = game(42, 2);
        g.apply(Command::EndTurn).unwrap();
        g.apply(Command::EndTurn).unwrap();
        for owner in 1..=2 {
            assert!(
                g.cities.iter().any(|c| c.owner == owner),
                "rival {owner} has no city"
            );
        }
    }

    #[test]
    fn rivals_expand_and_research_over_time() {
        let mut g = game(7, 2);
        for _ in 0..60 {
            g.apply(Command::EndTurn).unwrap();
            if g.outcome.is_some() {
                break;
            }
        }
        let rival_cities = g.cities.iter().filter(|c| c.owner != HUMAN).count();
        assert!(rival_cities >= 3, "rivals only have {rival_cities} cities");
        assert!(g.players[1].techs >= 2);
    }

    #[test]
    fn idle_human_eventually_loses_or_game_ends() {
        // A human who never acts loses their settler-less start or runs out
        // the clock; either way the game must reach an outcome.
        for seed in [1, 2, 3] {
            let mut g = game(seed, 3);
            for _ in 0..200 {
                if g.outcome.is_some() {
                    break;
                }
                g.apply(Command::EndTurn).unwrap();
            }
            assert!(
                matches!(g.outcome, Some(Outcome::Lost(_))),
                "seed {seed}: {:?}",
                g.outcome
            );
        }
    }

    #[test]
    fn ai_turns_are_deterministic() {
        let run = || {
            let mut g = game(11, 2);
            for _ in 0..30 {
                g.apply(Command::EndTurn).unwrap();
            }
            (g.units.len(), g.cities.len(), g.players[1].gold)
        };
        assert_eq!(run(), run());
    }
}

#[cfg(test)]
mod sim {
    use super::*;
    use crate::core::game::HUMAN;
    use crate::mapgen;

    /// Run with: cargo test sim_report -- --ignored --nocapture
    #[test]
    #[ignore]
    fn sim_report() {
        for seed in [1u64, 2, 3, 42] {
            let mut g = Game::new(mapgen::generate(seed, 60, 30), 2);
            let s = g
                .units
                .iter()
                .find(|u| u.owner == HUMAN && u.kind == UnitKind::Settler)
                .unwrap()
                .id;
            g.apply(Command::FoundCity { unit: s }).unwrap();
            for t in 1..=150 {
                if g.outcome.is_some() {
                    break;
                }
                g.apply(Command::EndTurn).unwrap();
                if t % 25 == 0 {
                    let row: Vec<String> = (0..g.players.len() as u8)
                        .map(|o| {
                            let c = g.cities.iter().filter(|c| c.owner == o).count();
                            let u = g.units.iter().filter(|u| u.owner == o).count();
                            format!(
                                "p{o}: {c}c {u}u {}t ${}",
                                g.players[o as usize].techs, g.players[o as usize].gold
                            )
                        })
                        .collect();
                    println!("seed {seed} T{}: {}", g.turn, row.join(" | "));
                }
            }
            println!(
                "seed {seed} outcome {:?}; captures: {}",
                g.outcome,
                g.log.iter().filter(|l| l.contains("captured")).count()
            );
        }
    }
}
