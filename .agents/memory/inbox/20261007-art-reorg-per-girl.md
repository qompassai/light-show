---
origin_lane: qompassai
content_label: sfw
---

# Art trees reorganized to per-girl layout — 2026-10-07 (a4d0d9e + c0fec1e)

Owner ruling: one folder per girl holding all her art. Both art trees moved from class-first to girl-first: `art/<girl>/{expressions,faces,companions}` in `assets/art/` and `game/assets/art/` (528 files inventoried; 518 moved via git mv, filenames unchanged, zero content changes — post-move sha256 multiset identical to the pre-move baseline). The 10 non-girl files stay in place: warehouse_backdrop{,_1.._5}.jpg, hero_header.jpg, companions/app_icon_group.jpg, expressions/KEEPER_CHAIN.md + media-generation-last-upload-handles.json. Rollback tag: pre-art-reorg-20261007 (== 21499dc, pushed).

Repoints (c0fec1e): Companion::portrait_path() and warehouse host portraits build art/<girl>/companions/...; pill.rs face_asset_path emits art/<girl>/faces/... and probe_faces now enumerates art/<girl>/faces/ (same availability semantics); reactions.rs face-swap filter matches "/faces/" (portraits live under /companions/, so it selects exactly face paths); README + progress README + ART_STYLE/ASSET_PIPELINE/CREDITS + all 10 character docs repointed (idle/profile lines now name the GIFs that actually exist — phantom {girl}_animated.gif forms fixed); tools/gen_companion_art.py reads/writes per-girl companions dirs. Full suite 794 passed / 0 failed (same total as pre-reorg tree). Plan + move map + baseline manifest: ~/workspace/light-show-finish/art-reorg/ (PLAN.md, MOVEMAP.tsv, baseline-manifest.sha256).

Watch-outs: Bianca's shirt-text repairs (staged separately) land at the NEW paths (assets/art/bianca/... and game/assets/art/bianca/...). The .ai/memory/handoff.md and todo-tracking.md still describe the old layout in their historical entries — they are dated records, deliberately not rewritten. The sandbox art-dir-audit copy had its line-33 younger-takes claim corrected (the _portrait_mature files are the younger canonical takes); the audit doc is not in this repo.
