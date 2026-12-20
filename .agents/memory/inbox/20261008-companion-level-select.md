---
origin_lane: qompassai
content_label: sfw
---

# Companion level select (2026-10-08)

Flow change (Owner's directive): picking a companion on the picker now opens a per-companion LEVEL SELECT screen (`GameState::LevelSelect`, `game/src/states/level_select.rs`) listing all ten of her levels in track order; choosing one launches it. Before, a card press set `CurrentLevelIndex` to the track start and entered `Playing` directly — later levels were reachable only via Results → Continue.

- The launch contract moved with the flow: `level_select::handle_level_buttons` sets `CurrentLevelIndex`, clears `CurrentScenarioId` (a Field School detour now ends at the launch, not at the pick), and requests `Playing`. `handle_select_buttons` only sets `SelectedCompanion` and requests `LevelSelect`; a trackless companion still stays on the picker with a click.
- No lock rule exists in the game — completion never gated level access — so every row is enterable; the save only annotates. Rows show `CLEARED` + Astra badge names (`SaveData::badges_for` / `astra::badge_names`), the header shows her portrait (`Companion::portrait_path`), name, tagline, and "N of 10 levels cleared". Back button and Escape return to the picker.
- Tests: playthrough harness walks the new screen inside `start_track`; new playthrough tests cover list contents, mid-track launch, back navigation, and save-progress display; unit tests cover the entry derivation (empty / partial / full / other-track saves) and the launch/back/Escape handlers. Suite: 806 passed / 0 failed (baseline 795/0 keyless at 17bac5f; +11 net new tests).
- Render check gained a `levels` target (menu → picker → level select, direct state entry like the picker target; the press path is covered by the playthrough harness). Capture verified the screen against Owner's real save (w1l1 CLEARED, "1 of 10 levels cleared"). Note: the dev binary on primo resolves assets from the stale `~/.local/share/light-show/assets/` snapshot, which lacks the post-reorg portrait path — the portrait load is attempted at the correct repo path and renders wherever assets are current (same snapshot gap as title_artwork_landscape.png).
- Docs updated: `docs/GAME_DESIGN.md` flow (new Level select step; "two-level track" → "ten-level track"), `docs/book/src/guide/controls.md` (the "no level select UI" note), `docs/book/src/guide/playing.md` (loop line). The book's broader menu description still predates the current menu in places — flagged, not rewritten.
