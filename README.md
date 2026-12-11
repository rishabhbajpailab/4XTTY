# 4XTTY

A small 4X strategy game (explore, expand, exploit, exterminate) that runs in your terminal, drawn with ASCII symbols and simplified rules.

Status: Phase 3 (economy, tech, combat): explore, expand, build up and conquer a passive rival. AI rivals and win conditions come next. See [docs/PLAN.md](docs/PLAN.md) for the stack, architecture, MVP scope and roadmap.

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
