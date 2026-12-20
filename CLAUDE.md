# CLAUDE.md — LightShow

`AGENTS.md` in this repo is the primary instruction file. Read it first;
this file only adds Claude Code notes specific to LightShow.

## What this repo is

Light Show is a puzzle game about real OSP fiber-optic engineering,
written in Rust with Bevy, targeting Android (Google Play and F-Droid),
Windows, and Linux. A squad of companions — one per access technology
(Séraphine for fiber, Ondine for coax, Linka for wireless, Lattice for
wired) — reacts to the player's splices. The advanced track (unlockable
specialists and a NOC console) is laid out in `ROADMAP.md`.

## Claude Code notes

- The Cargo workspace is `crates/osp_sim` (the simulation core), `game`
  (the Bevy app), and `tests`. The dev quick start and platform build
  routes are documented in `docs/BUILD.md`; the link-budget model and
  level progression are in `docs/GAME_DESIGN.md`.
- `flake.nix` provides the pinned dev shell and validation apps,
  including a gates app covering build, clippy, fmt, tests, and safety
  checks; see `docs/FLAKE.md`. `bacon.toml` is set up for watch-driven
  iteration, and `deny.toml` configures cargo-deny.
- This repo already carries agent configuration directories (`.claude`,
  `.agents`, `.opencode`) — check them before adding new agent-facing
  configuration, and do not duplicate what they already hold.
- Per `.ai/memory/current.md`, the tree is often dirty with unrelated
  work in flight: stage surgically, preserve unrelated paths, and
  review the staged set before any commit.
- Companion art has fixed specs recorded in project memory (base idle
  GIF dimensions, frame timing, transparency). Check there and in
  `docs/ART_STYLE.md` / `docs/ASSET_PIPELINE.md` before touching
  companion assets.
- Store publishing, signing, and submission scripts are human-gated
  by design (see the boundary note in `flake.nix`); the flake's apps
  deliberately exclude them. Do not wire them into automated runs.
