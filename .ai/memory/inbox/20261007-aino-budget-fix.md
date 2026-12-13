---
origin_lane: qompassai
content_label: sfw
---

# aino6 / aino10 unpassable budgets — fixed 2026-10-07 (9d37ba4)
Both levels launched tx +3.0 dBm into a -27..-8 dBm window with only two fixed spans placeable (Rx +2.30 / +2.16, always TOO HOT). No Attenuator component exists in osp_sim and board placement is one component per node pair (stacking impossible). Fix = design (d): splitter choices 1:4/1:8/1:16 added on edge 1->2 of both levels. aino6: only 1:16 wins (-11.05); the 1:8 reading -7.95 (0.05 dB over the ceiling) is a DELIBERATE instructive near-miss, do not "fix" it. aino10: 1:8 (-8.02, zero headroom) and 1:16 (-11.12) both win. Regression test aino6_aino10_choice_combinations_replay_their_board_readings in game/src/level.rs replays every option through the shipped engine. The +3 launch stays: under the splitter design it is correct PON practice (hot launch, split eats it). Full record: ~/workspace/light-show-finish/aino-budget-fix-record.md (sandbox).
