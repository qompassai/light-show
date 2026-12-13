---
origin_lane: qompassai
content_label: sfw
date: 2026-11-08
source_task: Bianca canonical idle candidate (D-1117), deliverables ~/workspace/bianca-idle-gif-20261108/
---

# Bloch candidate — two strip-assembly lessons from Bianca's first idle

1. **Empty-channel splitting fails on wide-hair designs; pitch-guided
   valley splitting is the robust route.** Bianca's hair masses nearly
   fill each panel cell: the two 6-figure halves carried only ~15–30
   fully-empty alpha columns in total, and a single 1-px hair strand
   bridged one gap, so the skill's content-group split (cut in empty
   channels between groups) merged figures (5 groups found for 12
   figures). Cure used and gate-verified: smooth the column alpha-mass
   profile and cut at its minima within ±28% of the expected pitch
   positions, then drop detached specks under 2% of the largest
   component in each crop. Result: 12 figures, exactly 1 component
   per assembled frame, zero magenta residue. Evidence:
   `work/assemble.py` in the deliverable tree (function `figures`).

2. **The estate magenta-matte script is not runnable in the sandbox
   VM** — `~/workspace/light-show/magenta-matte/magenta_matte.py`
   imports cv2, which the sandbox Python lacks (ModuleNotFoundError,
   2026-11-08). The same chrominance key (YCbCr chroma distance to
   #FF00FF, smoothstep soft alpha, border flood-fill, despill) was
   re-implemented in numpy/scipy for this task and produced 0 magenta
   residue pixels across all 12 frames. Either the matte script needs
   a declared environment, or a numpy fallback belongs in it — a
   dispatch that assumes it runs in the sandbox will stall at import.
