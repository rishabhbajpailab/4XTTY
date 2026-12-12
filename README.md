# 4XTTY

A small 4X strategy game (explore, expand, exploit, exterminate) that runs in your terminal, drawn with ASCII symbols and simplified rules.

Status: v0.1 feature-complete: a full game against 1 to 3 AI civs that saves after every action and resumes where you left off.

Win by holding every rival's original capital, or by having the top score after turn 150. You lose if you have no cities and no Settlers left. See [docs/PLAN.md](docs/PLAN.md) for the stack, architecture, MVP scope and roadmap.

## Run

Designed to live in a tmux tab you check between other tasks. Installs and runs entirely in user space: no root or sudo needed.

**From a release** (no Rust needed): download the archive for your platform from [Releases](https://github.com/rishabhbajpailab/4XTTY/releases), then:

```sh
tar xzf 4xtty-*.tar.gz
mkdir -p ~/.local/bin && mv 4xtty-*/4xtty ~/.local/bin/   # make sure ~/.local/bin is on your PATH
4xtty
```

**From source**, with [Rust](https://rustup.rs) (stable, installed per-user by rustup):

```sh
cargo install --git https://github.com/rishabhbajpailab/4XTTY   # installs to ~/.cargo/bin
4xtty
```

Running `4xtty` again continues your last game. It saves after every action to `~/.local/share/4xtty/save.json` (`$XDG_DATA_HOME` is honoured; `~/Library/Application Support/4xtty` on macOS, `%APPDATA%\4xtty` on Windows), so you can close the tmux pane at any time. `--new` starts over.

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
| `m` | message log |
| `N` | new game |
| `e` / `Enter` | end turn |
| `?` | all keys |
| `q` | quit |

Flags: `--new` starts a new game, `--seed N` starts a new game on a given world, `--rivals N` sets 1 to 3 AI rivals (default 2), `--ascii` uses plain ASCII glyphs, `--no-color` (or `NO_COLOR=1`) turns colours off, `--save PATH` uses another save file. `4xtty --help` lists them.

## Release

Push a tag such as `v0.1.0` and the Release workflow attaches static binaries for Linux (x86_64, arm64, musl), macOS (arm64, x86_64) and Windows to a GitHub release.

## Develop

```sh
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
```
