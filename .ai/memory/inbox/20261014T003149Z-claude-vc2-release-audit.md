---
origin_lane: qompassai
content_label: sfw
---

# vc2 (0.1.1) release audit facts — 2026-10-14 UTC

## bundletool shows configChanges as a compiled bitmask

`bundletool dump manifest` prints `android:configChanges="0x50007fff"`, not
the flag names. Decoded against the SDK's own flag table
(`/opt/android-sdk/platforms/android-36/data/res/values/attrs_manifest.xml`,
`<attr name="configChanges">`), 0x50007fff is exactly the 17 flags in both
hand-written manifests and game/Cargo.toml's
`[package.metadata.android.application.activity] config_changes`:
colorMode|density|fontScale|fontWeightAdjustment|keyboard|keyboardHidden|
layoutDirection|locale|mcc|mnc|navigation|orientation|screenLayout|
screenSize|smallestScreenSize|touchscreen|uiMode.
Expect 0x50007fff on future audits unless that set changes.

## Play track ids for ai.qompass.lightshow

`edits.tracks.list` returns production, beta, alpha, internal. Console
"Closed testing" = `alpha` (`beta` = open testing).
As of 2026-10-14: alpha empty; internal = 0.1.0 / vc1 / completed.

## vc2 unsigned AAB (from 06aacfc's parent 4681181)

- sha256 6b1d4c5e2a197819743566de82358608e1340caf31dde00587c9fc8df55e2eb3,
  234461323 bytes; versionCode 2 / 0.1.1, min 26 / target 36 / compile 36,
  resizeableActivity=true, 0 permissions.
- LOAD align 0x4000 on all 3 segments of arm64-v8a, armeabi-v7a, x86_64.

Validation: `bundletool dump manifest --bundle <aab>`;
`readelf -lW <so> | grep LOAD`.
