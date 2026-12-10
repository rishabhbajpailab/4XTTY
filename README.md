# 4XTTY

A small 4X strategy game (explore, expand, exploit, exterminate) that runs in your terminal, drawn with ASCII symbols and simplified rules.

Status: Phase 0 (skeleton). See [docs/PLAN.md](docs/PLAN.md) for the stack, architecture, MVP scope and roadmap.

## Run

Requires [Rust](https://rustup.rs) (stable).

```sh
cargo run --release
```

Press `q` or `Esc` to quit.

## Develop

```sh
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
```
