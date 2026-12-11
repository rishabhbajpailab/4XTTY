# 4XTTY

A small 4X strategy game (explore, expand, exploit, exterminate) that runs in your terminal, drawn with ASCII symbols and simplified rules.

Status: Phase 4 (AI rivals): a full game against 1 to 3 AI civs that can be won or lost. Save/load and polish come next.

Win by holding every rival's original capital, or by having the top score after turn 150. You lose if you have no cities and no Settlers left. See [docs/PLAN.md](docs/PLAN.md) for the stack, architecture, MVP scope and roadmap.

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
| `i` | Worker: build a farm or mine on its tile |
| move into an enemy | attack; move into an undefended city to capture it |
| `p` | change what the city under the cursor builds |
| `B` | buy the city's current build with gold |
| `t` | tech track |
| `v` | scores |
| `e` / `Enter` | end turn |
| `?` | all keys |
| `q` | quit |

Flags: `--seed N` replays the same world, `--rivals N` sets 1 to 3 AI rivals (default 2), `--ascii` uses plain ASCII glyphs.

## Develop

```sh
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
```
