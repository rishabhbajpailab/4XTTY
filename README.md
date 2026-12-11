# 4XTTY

A small 4X strategy game (explore, expand, exploit, exterminate) that runs in your terminal, drawn with ASCII symbols and simplified rules.

Status: Phase 0 (skeleton). See [docs/PLAN.md](docs/PLAN.md) for the stack, architecture, MVP scope and roadmap.

## Run

Designed to live in a tmux tab you check between other tasks. Installs and runs entirely in user space: no root or sudo needed.

Requires [Rust](https://rustup.rs) (stable, installed per-user by rustup).

```sh
cargo install --git https://github.com/rishabhbajpailab/4XTTY   # installs to ~/.cargo/bin
4xtty
```

Or from a clone: `cargo run --release`. Press `q` to quit.

## Develop

```sh
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
```
