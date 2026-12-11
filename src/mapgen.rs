//! Seeded world generation: value-noise elevation and moisture.

use crate::core::map::{Map, Resource, Terrain, Tile};
use crate::core::rng::{hash2, mix64};

pub const DEFAULT_WIDTH: u16 = 60;
pub const DEFAULT_HEIGHT: u16 = 30;

/// Share of tiles that end up as water.
const WATER_SHARE: f64 = 0.38;
/// Share of land tiles that become hills.
const HILL_SHARE: f64 = 0.15;
/// Moisture above which flat land becomes forest.
const FOREST_MOISTURE: f64 = 0.58;
/// Chance that a land tile carries a resource.
const RESOURCE_CHANCE: f64 = 0.04;

fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

/// Smoothly interpolated lattice noise in `[0, 1)`.
fn value_noise(x: f64, y: f64, seed: u64) -> f64 {
    let (x0, y0) = (x.floor(), y.floor());
    let (tx, ty) = (smooth(x - x0), smooth(y - y0));
    let (ix, iy) = (x0 as i64, y0 as i64);
    let a = hash2(ix, iy, seed);
    let b = hash2(ix + 1, iy, seed);
    let c = hash2(ix, iy + 1, seed);
    let d = hash2(ix + 1, iy + 1, seed);
    let top = a + (b - a) * tx;
    let bottom = c + (d - c) * tx;
    top + (bottom - top) * ty
}

/// Fractal noise: four octaves of value noise.
fn fbm(x: f64, y: f64, seed: u64) -> f64 {
    let (mut sum, mut amp, mut freq, mut norm) = (0.0, 1.0, 1.0, 0.0);
    for octave in 0..4u64 {
        sum += amp * value_noise(x * freq, y * freq, mix64(seed + octave));
        norm += amp;
        amp *= 0.5;
        freq *= 2.0;
    }
    sum / norm
}

/// Value at the given share of a sorted copy of `values`.
fn quantile(values: &[f64], share: f64) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let i = ((sorted.len() as f64 * share) as usize).min(sorted.len() - 1);
    sorted[i]
}

pub fn generate(seed: u64, width: u16, height: u16) -> Map {
    let (w, h) = (width as usize, height as usize);
    let elev_seed = mix64(seed);
    let moist_seed = mix64(seed ^ 0x006D_6F69_7374);
    let res_seed = mix64(seed ^ 0x0072_6573_6F75);
    let rough_seed = mix64(seed ^ 0x0072_6F75_6768);

    // Elevation, pushed down near the edges so the world is ringed by sea.
    let elevation: Vec<f64> = (0..w * h)
        .map(|i| {
            let (x, y) = ((i % w) as f64, (i / w) as f64);
            let n = fbm(x / 12.0, y / 8.0, elev_seed);
            let dx = (x / (w as f64 - 1.0)) * 2.0 - 1.0;
            let dy = (y / (h as f64 - 1.0)) * 2.0 - 1.0;
            let edge = dx.abs().max(dy.abs());
            n - 0.45 * edge.powi(3)
        })
        .collect();

    let sea = quantile(&elevation, WATER_SHARE);
    // Hills come from high ground broken up by a rougher noise field, so they
    // form ridges and scattered clumps rather than one central blob.
    let ruggedness: Vec<f64> = elevation
        .iter()
        .enumerate()
        .map(|(i, &e)| {
            let (x, y) = ((i % w) as f64, (i / w) as f64);
            e + 0.5 * (fbm(x / 3.0, y / 2.0, rough_seed) - 0.5)
        })
        .collect();
    let land: Vec<f64> = elevation
        .iter()
        .zip(&ruggedness)
        .filter(|&(&e, _)| e > sea)
        .map(|(_, &r)| r)
        .collect();
    let hill = if land.is_empty() {
        f64::INFINITY
    } else {
        quantile(&land, 1.0 - HILL_SHARE)
    };

    let tiles = elevation
        .iter()
        .enumerate()
        .map(|(i, &e)| {
            let (x, y) = ((i % w) as i64, (i / w) as i64);
            let terrain = if e <= sea {
                Terrain::Water
            } else if ruggedness[i] >= hill {
                Terrain::Hills
            } else if fbm(x as f64 / 6.0, y as f64 / 4.0, moist_seed) > FOREST_MOISTURE {
                Terrain::Forest
            } else {
                Terrain::Grassland
            };
            let roll = hash2(x, y, res_seed);
            let resource =
                (terrain != Terrain::Water && roll < RESOURCE_CHANCE).then(|| match terrain {
                    Terrain::Hills => Resource::Iron,
                    Terrain::Forest if roll < RESOURCE_CHANCE / 2.0 => Resource::Gems,
                    _ => Resource::Wheat,
                });
            Tile {
                terrain,
                resource,
                improved: false,
            }
        })
        .collect();

    Map::new(width, height, seed, tiles)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(map: &Map, t: Terrain) -> usize {
        map.tiles().iter().filter(|x| x.terrain == t).count()
    }

    #[test]
    fn same_seed_same_world() {
        let a = generate(7, DEFAULT_WIDTH, DEFAULT_HEIGHT);
        let b = generate(7, DEFAULT_WIDTH, DEFAULT_HEIGHT);
        assert_eq!(a.tiles(), b.tiles());
    }

    #[test]
    fn different_seeds_differ() {
        let a = generate(1, DEFAULT_WIDTH, DEFAULT_HEIGHT);
        let b = generate(2, DEFAULT_WIDTH, DEFAULT_HEIGHT);
        assert_ne!(a.tiles(), b.tiles());
    }

    #[test]
    fn terrain_mix_is_sane_across_seeds() {
        for seed in 0..20 {
            let map = generate(seed, DEFAULT_WIDTH, DEFAULT_HEIGHT);
            let total = map.tiles().len() as f64;
            let water = count(&map, Terrain::Water) as f64 / total;
            assert!((0.33..0.45).contains(&water), "seed {seed}: water {water}");
            assert!(count(&map, Terrain::Hills) > 0, "seed {seed}: no hills");
            assert!(count(&map, Terrain::Grassland) > 0, "seed {seed}: no grass");
            assert!(map.tiles().iter().any(|t| t.resource.is_some()));
        }
    }

    #[test]
    fn border_is_mostly_water() {
        let map = generate(3, DEFAULT_WIDTH, DEFAULT_HEIGHT);
        let border: Vec<_> = (0..map.width)
            .flat_map(|x| [(x, 0), (x, map.height - 1)])
            .collect();
        let wet = border
            .iter()
            .filter(|&&(x, y)| map.get(x, y).unwrap().terrain == Terrain::Water)
            .count();
        assert!(wet * 10 >= border.len() * 8, "only {wet}/{}", border.len());
    }
}
