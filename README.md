# 4XTTY

A small 4X strategy game (explore, expand, exploit, exterminate) that runs in your terminal, drawn with ASCII symbols and simplified rules.

Status: Phase 2 (units, cities, turn loop): a solo sandbox where you explore, found cities and build units. See [docs/PLAN.md](docs/PLAN.md) for the stack, architecture, MVP scope and roadmap.

## Run

Designed to live in a tmux tab you check between other tasks. Installs and runs entirely in user space: no root or sudo needed.

Requires [Rust](https://rustup.rs) (stable, installed per-user by rustup).

```sh
cargo install --git https://github.com/rishabhbajpailab/4XTTY   # installs to ~/.cargo/bin
4xtty
```

Or from a clone: `cargo run --release`.

| Key | Action |
| --- | --- |
| `h` `j` `k` `l` / arrows, `y` `u` `b` `n` | move the selected unit (or the cursor) |
| `f` | found a city with a Settler |
| `g` | goto: move the cursor to a tile, then `Enter` |
| `s` / space | skip this unit for the turn |
| `Tab` | next unit |
| `x` | look mode (free cursor; `Enter` selects a unit) |
| `p` | change what the city under the cursor builds |
| `e` / `Enter` | end turn |
| `?` | all keys |
| `q` | quit |

Flags: `--seed N` replays the same world, `--ascii` uses plain ASCII glyphs.

## Develop

```sh
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
```
