---
origin_lane: qompassai
content_label: sfw
date: 2026-11-08
source_task: Bianca 3D pilot build (D-1117 as admitted), report ~/workspace/lightshow-3d-assets-20261108/PILOT-REPORT.md
---

# Bloch candidate — format conformance is not measurement conformance (Bianca pilot)

1. **An Owner-admitted keeper GIF can be un-ingestible, and nothing in
   either pipeline checks for it before admission.** lumen-factory
   ingest measures proportions from frame 0 of the proportions-source
   sprite; its chin detection (`find_chin`, identity.rs) requires the
   alpha center-run through the face column to narrow below
   JAW_NARROW_FRACTION (0.6) of the widest run so far inside the top
   40% of the figure. Bianca's admitted base GIF (sha256 6d4c9e6b…)
   passes every mechanical gate the idle pipeline runs (144×288, 12
   frames, 200 ms, transparent; 1 component/frame; 0 matte residue)
   and matches the fleet format exactly — but its measured center-run
   profile rises 23→120 px and holds 117–120 (≥0.98 of max) through
   the whole search window: her hime hair mass flanks the face at
   head width past the chin, so no narrowing exists and ingest
   refuses fail-closed ("no jaw narrowing below the face; cannot
   segment the head", rc=1, no record written). The trait that
   decides ingestibility is hair-mass geometry, not format:
   Séraphine's mature sprite narrows 52→28 and Linka's base GIF
   narrows ~75→42 (0.57). Cure for future commissions: a
   pre-admission measurement check (the center-run profile on
   frame 0 — seconds, deterministic) belongs in the idle-GIF gate
   list for any girl whose proportions source will be the base GIF,
   so an un-ingestible keeper is caught before the Owner's eye is
   spent on it.

2. **The refusal is designed, not a defect — do not "fix" it in a
   pilot lane.** tests/identity_project_adversarial.rs
   (`sprite_without_jaw_narrowing_fails_closed`) names this exact
   shape "the chibi long-hair case" and forbids falling back to
   counting the hair mass as head. A chin fallback (e.g. the
   portrait path's skin-component segmentation applied to sprites)
   reverses a tested contract decision and belongs to the lumen
   programme, same class as the mature-only-ingest question the
   D-1102 census flagged and left. The standing unblock is the
   designed one: ingest measures proportions from the mature sprite
   when present (identity.rs, `proportions_source: sprite_mature`),
   so an admitted mature GIF for Bianca routes the pilot exactly as
   Séraphine's build went.

3. **Friction: primo-ssh round trips ran 40–120 s all evening**
   (multiplex socket contention: "Session open refused by peer /
   ControlSocket already exists"), backgrounding most commands. Not
   blocking, recorded as observed; batching remote work into a
   single scp'd driver script kept the pilot to a handful of trips.
