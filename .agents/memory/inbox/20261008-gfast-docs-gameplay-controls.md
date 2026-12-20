---
origin_lane: qompassai
content_label: sfw
---

# gfast.md: gameplay clip + controls section; per-level companion line removed (2026-10-08)

Owner's two asks on docs/levels/gfast.md, landed together:

1. **Companion dedup.** Every level section's ID line repeated `· **Companion:** Ondine (G.fast / coax plant)` even though the title + intro already establish Ondine as the track companion. Removed that segment from all 10 ID lines (c1l1–c1l10); ID lines now read `- **Level ID:** \`c1lX\` · **World (data):** N`. Title/intro/objective prose mentions untouched. NOTE for a future Owner call: the same per-level pattern exists in the other track docs — ethernet.md (10), fiber.md (10), field-craft.md (10), nec-study.md (10), noc-triage.md (10), provisioning.md (10), wireless.md (10), field-school.md (3) — not changed, his instruction named Ondine's doc.

2. **Gameplay & controls section** (new collapsible block after the Navigation line). Media is NEWLY CAPTURED, not reused: the only prior c1l1 clip (game/assets/footage/c1l1/c1l1.mp4, 2026-10-05) predates the Astra identification gate and the G.fast wording ruling, so it no longer represents the level. Capture method = the repo's own harness: fresh debug build of the current tree (17bac5f), `light-show --footage c1l1` (game/src/footage.rs) under Xvfb :99 at 1280×720, ffmpeg x11grab at 30 fps, Vulkan on the RTX 4070 (VK_ICD_FILENAMES pinned to /usr/share/vulkan/icd.d/nvidia_icd.json; render-backend log confirms the NVIDIA adapter). The harness places the +5 dB amplifier (edge 1→2, slot 0) through the same PlacedChoices + rebuild_live_graph transition the pill-tap input handler performs. Frames were inspected before editing: pre-placement ledger reads `Continuity FAIL · Carrier Level PENDING · Service (CNR) PENDING`, post-placement `IN WINDOW · CNR OK · Continuity PASS · Carrier Level PASS · Service (CNR) PASS`, Identity still PENDING (the harness does not work the Cable ID console — the doc says so). Edit: trimmed 3s→30s of the raw capture, no speed changes, no overlays. Outputs: docs/media/gfast-c1l1-gameplay.mp4 (27.0 s, 1280×720, H.264, 548,069 B, video-only) + docs/media/gfast-c1l1-gameplay-preview.gif (640×360, 12 fps, 1,070,603 B), embedded with the README trailer pattern (GIF links to MP4).

   Audio note: the capture ran headless before the light-show-volume-watcher fix reached this session; the clip itself is video-only (x11grab, single h264 stream — nothing to set volume on), and no volume was raised anywhere. Any future capture follows the watcher procedure (verify wpctl channelVolumes [0.125, 0.125] before recording).

   Controls text is grounded in code, not assumption: game/src/board.rs (track_pointer feeds mouse cursor OR first active touch into one PointerWorld; handle_pointer_input treats MouseButton::Left and Touches identically; drag node→node connects the first-listed choice via entry().or_insert(0), so re-dragging a connected run keeps its component; pill tap inserts/overwrites immediately; NODE_HIT_RADIUS 50 vs NODE_RADIUS 26 with the finger-friendly comment), game/src/states/identification.rs (consoles are Bevy UI Buttons / Interaction::Pressed), game/src/lib.rs initial_window_resolution (Android 720×1280 then device surface; desktop 1280×720 resizable), game/src/responsive.rs (re-fit + board_framing), game/src/states/mod.rs (GameState has no pause variant), and Ondine's tutorial_briefing_gestures bank line in game/src/waifu/dialogue.rs (the doc quotes it).

Suite after the change: 795 passed / 0 failed (keyless, 21 binaries) — baseline held.
