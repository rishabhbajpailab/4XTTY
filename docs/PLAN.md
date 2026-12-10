# 4XTTY plan: stack, architecture and MVP

Living version with comments: [Claude Doc](https://claude.ai/artifact/BuD89LFB44ZTSW91iSHiwv). Agreed 2026-12-10.

## Decisions

- **Language:** Rust with [ratatui](https://ratatui.rs) + crossterm.
- **Players:** single-player against 1 to 3 AI rivals (hotseat is a later option).
- **Map:** square grid, about 60 x 30 tiles.
- **Scope:** the MVP below, unchanged.

## Tech stack

Rust gives a fast single static binary that runs in any modern terminal on macOS, Linux and Windows, and its type system keeps a growing rule set honest.

| Option | Strengths | Weaknesses |
| --- | --- | --- |
| **Rust + ratatui + crossterm (chosen)** | Fast AI and map gen; one binary; serde makes save/load trivial; enums model units and terrain cleanly | Slower to iterate early on |
| Go + bubbletea | Simple language; one binary; Elm-style loop | Scrolling tile map needs more hand work |
| Python + textual | Fastest prototype | Slow AI turns; hard to package |

Supporting crates: `rand` + `rand_chacha` (seeded maps), `noise` (terrain), `serde` + `ron` (saves and balance data), `pathfinding` (A*), `clap` (CLI flags such as `--seed`). CI runs fmt, clippy and tests.

## Architecture

The game core is pure logic with no terminal code. The UI and the AI both drive it through the same `Command` type, so rules are testable, the AI uses every rule the player uses, and another frontend (or hotseat) is a small change later.

```
 Terminal UI (ratatui)            AI players (1-3)
   | Commands   ^ State+Events      | Commands  ^ State
   v            |                   v           |
 +------------------- Game core ---------------------+
 | Rules engine  ->  GameState   <-  Turn manager    |
 +---------------------------------------------------+
        ^                ^ v                ^
  Map generator      Save / load      Balance data
```

- **Rules engine:** `apply(Command)` validates it, changes the state and returns `Event`s for the log and UI.
- **GameState:** map, players, cities, units, tech, turn number, RNG seed; one serde-serializable struct.
- **Turn manager:** runs each player in order, then growth, production, research and win checks.
- **Map:** a flat `Vec<Tile>` indexed by (x, y), generated from a seed so any game can be replayed.
- **AI:** a priority list per unit and city (settle, defend, attack weaker neighbours, else build or explore), not tree search.
- **Rendering:** a viewport over the map, side panels (tile info, city/unit details, log), modal screens (city, tech, help).
- **Crates:** one crate with `core`, `ai`, `ui` and `mapgen` modules; split into a workspace only if compile times hurt.

## MVP scope and simplified rules

One game of about 150 turns, 30 to 60 minutes, keyboard only.

| Glyph | Meaning | Yields (food / prod / gold) | Move cost |
| --- | --- | --- | --- |
| `.` | Grassland | 2 / 0 / 0 | 1 |
| `^` | Hills | 0 / 2 / 0 | 2 |
| `♣` (or `T`) | Forest | 1 / 1 / 0 | 2 |
| `~` | Water | 1 / 0 / 1 | impassable to land units |
| `*` | Resource on any tile | +1 to one yield | as tile |
| `@` `O` | City (size shown beside it) | | |
| `S` `w` `s` `W` `A` `X` `H` | Settler, Worker, Scout, Warrior, Archer, Swordsman, Horseman | | |

Colour marks the owner. Fog of war hides unexplored tiles and dims seen-but-not-visible ones.

- **Explore:** Scouts move 3 tiles, other units 1 to 2. Vision radius 2.
- **Expand:** Settlers found cities at least 4 tiles from another city. A city works its tile plus the 8 around it, radius 2 at size 5.
- **Exploit:** food (growth), production (build queue), gold (upkeep, rush-buy). Science comes from city size.
- **Exterminate:** strength + 10 HP; damage = 3 x attacker / defender strength ±1, +50% defence on hills, forest or city. One military unit per tile.

Content: 7 units (Settler, Worker, Scout, Warrior, Archer; Swordsman and Horseman from tech), 5 buildings (Granary, Workshop, Market, Walls, Library), a 10-step linear tech track, 1 to 3 priority-list AI rivals. Win by conquest or score at turn 150; lose with no cities. Save/load any time plus autosave every 10 turns.

## Phases

Each phase ends with something runnable.

0. **Skeleton:** Cargo project, ratatui shell with event loop and clean terminal restore on panic, CI, README. Gate: `cargo run` shows a framed screen and quits on `q`.
1. **Map and camera:** terrain, seeded noise map gen, scrolling viewport, cursor, tile panel, minimap. Gate: explore a world by seed.
2. **Units, cities, turn loop:** movement + A*, fog of war, founding cities, yields, growth, production, end turn, log. Gate: solo sandbox.
3. **Economy, tech, combat:** gold/upkeep, buildings, tech, combat, capture, borders. Gate: all four X's vs a passive opponent.
4. **AI rivals:** priority-list AI, win/lose, score screen. Gate: full game can be won or lost.
5. **Save, polish, release:** save/load, help and keybinding overlay, balance, colour/no-colour, release binaries. Gate: v0.1 others can play.

## Later, and risks

Later: hex grid, diplomacy, naval units, branching tech, wonders, culture victory, mouse support, hotseat, online play.

| Risk | Mitigation |
| --- | --- |
| Scope creep toward real Civ | New mechanics must justify their cost against the MVP list |
| Terminal differences | ASCII fallback glyphs and `--no-color`; test on Windows Terminal and macOS Terminal |
| AI too weak or slow | Priority-list AI tuned by playtests; seeded games make bad turns reproducible |
| Save files breaking | Version field in every save; refuse old saves cleanly |
| Balance | All numbers in one RON data file |
