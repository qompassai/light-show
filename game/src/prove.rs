//! In-situ self-verification for Light Show, through the estate's
//! `schisma` crate (schisma DESIGN §6 games table; title embedding
//! commissioned 2026-12-19 under the evaluation's EMBED-WITH-CONDITIONS
//! verdict for this title).
//!
//! The whole module is compiled only under
//! `#[cfg(all(feature = "prove", any(debug_assertions, target_os =
//! "android")))]` (see `lib.rs`): desktop release builds never carry
//! it, and with the feature off the module — and the `schisma`
//! dependency — do not exist in the build at all, so the game builds
//! the byte-identical plugin set of the `rendercheck` / `bench` /
//! `footage` contract. Inside a carrying build the prover is inert
//! until invoked: schisma owns no thread and no timer, evaluation
//! happens only when something calls [`request_self_check`] (the
//! desktop `--prove` flag, or a settings/about "self-check" action),
//! and no check ever runs on the frame path — the only per-frame
//! work is the bounded sampler that keeps the last
//! [`FRAME_SAMPLE_WINDOW`] frame times and the state-transition log
//! the on-demand checks later read.
//!
//! Registered checks (exactly the evaluation's set; `render-errors`
//! is deliberately NOT registered — wgpu/Bevy expose no honest
//! renderer error counter to probe, and the evaluation excludes the
//! check rather than approximating one):
//!
//! * `assets-complete` — the asset manifest (a bounded recursive
//!   census of the build tree's asset directory, captured at
//!   compile time via `CARGO_MANIFEST_DIR`) vs the manifest entries
//!   present, non-empty, and readable under the asset root the game
//!   actually resolved through `asset_root`: loaded == total. A
//!   copy of the game whose assets were damaged in transport is
//!   exactly the discrepancy this names. On Android the build
//!   tree's directory does not exist at runtime (assets ship inside
//!   the APK), so the probe reports ERROR there — could not
//!   measure, never a fake pass; APK asset enumeration is publish-
//!   programme work.
//! * `state-machine-legal` — the current `GameState` is in the
//!   declared set ([`DECLARED_STATES`]) and every transition taken
//!   since startup is a declared edge ([`DECLARED_EDGES`], derived
//!   from the `TransitionRequest` / `NextState` writes in the state
//!   modules).
//! * `save-roundtrip` — a fixture `SaveData` is written and read
//!   back through `save::save` / `save::load` with
//!   `LIGHTSHOW_SAVE_DIR` pointed at a scratch directory under the
//!   proving data dir. The player's real save is never touched: the
//!   probe is the only writer, it writes only under the scratch dir,
//!   and the env override is restored before the probe returns.
//! * `frame-pacing` — p95 frame time over the sampled window vs the
//!   title's frame budget ([`FRAME_BUDGET_P95_MS`]), evaluated on
//!   demand only.
//!
//! Kill switches (either one disables proving entirely):
//! compile-time — build without `--features prove` (the module and
//! the dependency vanish); runtime — `LIGHTSHOW_PROVE=0` in the
//! environment (the plugin installs no resources and no systems, no
//! evaluation can be requested, no verdict is written).
//!
//! Release Android shape: the plugin is installed by `build_app`
//! whenever this module is compiled (the Android release build is
//! the `target_os = "android"` arm of the cfg gate), but evaluation
//! fires only from an explicit user action — a settings/about
//! self-check entry writing [`ProveRequest`] — and the verdict is
//! written under the app data dir. Never at startup, never on the
//! frame path. The settings-corner button itself is publish-
//! programme work (see the commission record); this module provides
//! the gated entry point ([`request_self_check`]) and the full
//! invocation path behind it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Instant;

use bevy::prelude::*;
use bevy::time::Real;
use schisma::{Check, Expect, JsonValue, Registry, Retention, Store};

use crate::save::{self, SaveData};
use crate::states::GameState;

/// The schisma host slug for this title.
pub const HOST: &str = "light-show";

/// Frame-time samples retained for the `frame-pacing` check: the
/// last N frames, sampled by the (bounded) per-frame sampler. At
/// 60 fps this is a 10-second window.
pub const FRAME_SAMPLE_WINDOW: usize = 600;
/// Minimum samples before `frame-pacing` will judge: below this the
/// probe reports ERROR (could not measure) instead of guessing.
pub const FRAME_SAMPLE_MIN: usize = 30;
/// The title's frame budget: p95 frame time over the sampled window
/// must be at or under this. 50 ms is a 20 fps floor — Light Show is
/// a turn-based puzzle, and below 20 fps the drag gesture and the
/// transition fade stop feeling connected to the player's hand.
pub const FRAME_BUDGET_P95_MS: f64 = 50.0;

/// Entry bound for one asset census (the shipped tree holds ~730).
const ASSET_CENSUS_MAX_ENTRIES: usize = 10_000;
/// Depth bound for one asset census, below the asset root.
const ASSET_CENSUS_MAX_DEPTH: usize = 8;
/// Missing-asset names listed in one check's evidence.
const MISSING_EVIDENCE_MAX: usize = 8;
/// Upper bound on frames a `--prove` run waits for its evaluation
/// before exiting anyway (a wedged run must not hang the machine).
const PROVE_FRAMES_MAX: u32 = 100_000;
/// Frame on which a `--prove` run leaves the menu for the companion
/// select, so the state-machine check sees a real transition (the
/// render-check driver's direct-`NextState` precedent).
const PROVE_ENTER_PICKER_FRAME: u32 = 30;
/// Frame on which a `--prove` run returns to the menu.
const PROVE_ENTER_MENU_FRAME: u32 = 60;
/// Earliest frame a `--prove` run may evaluate: after both scripted
/// transitions and past [`FRAME_SAMPLE_MIN`] samples.
const PROVE_EVALUATE_FRAME: u32 = 90;

/// Every declared `GameState` (the `states/` module layout made
/// enumerable: one plugin module per state family over this enum).
pub const DECLARED_STATES: &[GameState] = &[
    GameState::MainMenu,
    GameState::CompanionSelect,
    GameState::LevelSelect,
    GameState::Playing,
    GameState::OutageActive,
    GameState::Results,
    GameState::Credits,
    GameState::Warehouse,
];

/// Every declared transition edge, derived from the production
/// `TransitionRequest` / `NextState` writes in the state modules
/// (menu, companion_select, level_select, playing, outage, quiz,
/// results, credits, warehouse, waifu::reactions) at embedding time.
/// The dev drivers (`bench`, `footage`, `rendercheck`, and this
/// module's own `--prove` walk) write only edges already in this
/// set. A transition taken outside this set is exactly the drift
/// the `state-machine-legal` check exists to name.
pub const DECLARED_EDGES: &[(GameState, GameState)] = &[
    (GameState::MainMenu, GameState::CompanionSelect),
    (GameState::MainMenu, GameState::Warehouse),
    (GameState::MainMenu, GameState::Credits),
    (GameState::Credits, GameState::MainMenu),
    (GameState::CompanionSelect, GameState::LevelSelect),
    (GameState::CompanionSelect, GameState::Playing),
    (GameState::CompanionSelect, GameState::MainMenu),
    (GameState::LevelSelect, GameState::Playing),
    (GameState::LevelSelect, GameState::CompanionSelect),
    (GameState::Playing, GameState::OutageActive),
    (GameState::Playing, GameState::Results),
    (GameState::OutageActive, GameState::Results),
    (GameState::Results, GameState::CompanionSelect),
    (GameState::Results, GameState::Playing),
    (GameState::Results, GameState::MainMenu),
    (GameState::Warehouse, GameState::MainMenu),
];

/// Whether proving is enabled at runtime: `LIGHTSHOW_PROVE=0` is
/// the kill switch; anything else, including unset, proves (the
/// tranche-2 maker-switch semantics).
pub fn proving_enabled() -> bool {
    enabled_for(std::env::var("LIGHTSHOW_PROVE").ok().as_deref())
}

/// The kill-switch decision over an env value, split out so tests
/// can judge it without mutating the process env the game tests
/// share.
fn enabled_for(value: Option<&str>) -> bool {
    value.map(|v| v != "0").unwrap_or(true)
}

/// The directory proving writes under (verdict records, probe log,
/// and the save-roundtrip scratch dir). Desktop: the XDG data dir
/// for the host (`~/.local/share/light-show/proving`). Android: the
/// package's internal files dir, the same root `save::save_path`
/// uses, so the verdict lands in app-private storage a support
/// walk can reach.
pub fn default_data_dir() -> Option<PathBuf> {
    #[cfg(target_os = "android")]
    {
        return Some(PathBuf::from("/data/data/ai.qompass.lightshow/files").join("proving"));
    }
    #[cfg(not(target_os = "android"))]
    {
        schisma::xdg_data_dir(HOST).ok().map(|d| d.join("proving"))
    }
}

/// Parsed `--prove` flags. `run: false` means "normal game run".
#[derive(Default)]
pub struct ProveArgs {
    pub run: bool,
}

impl ProveArgs {
    /// Reads `--prove` from the process arguments. Unknown flags are
    /// ignored (the same policy as `RenderCheckArgs::from_args`).
    pub fn from_args() -> Self {
        Self {
            run: std::env::args().skip(1).any(|a| a == "--prove"),
        }
    }
}

/// The explicit invocation entry point: a settings/about self-check
/// action (or the `--prove` driver) sets this, and the evaluator
/// system performs one evaluation and clears it. This is the whole
/// invocation path — nothing else in the game evaluates.
pub fn request_self_check(request: &mut ProveRequest) {
    request.requested = true;
}

/// Set by [`request_self_check`]; consumed by the evaluator system.
#[derive(Resource, Default)]
pub struct ProveRequest {
    pub requested: bool,
}

/// Static configuration the evaluator needs, fixed at plugin build.
#[derive(Resource)]
struct ProveConfig {
    asset_root: PathBuf,
    data_dir: PathBuf,
    exit_after_evaluation: bool,
}

/// Live proving state: the bounded frame sampler, the transition
/// log, and the most recent evaluation (kept so a settings surface
/// can show the last verdict without re-evaluating).
#[derive(Resource, Default)]
pub struct ProveLive {
    frame_samples_ms: Vec<f64>,
    transitions: Vec<(GameState, GameState)>,
    last_state: Option<GameState>,
    /// Frames seen by the `--prove` driver.
    driver_frame: u32,
    /// The most recent evaluation, once one has run.
    pub last_evaluation: Option<schisma::Evaluation>,
}

/// The proving plugin. Installed by `build_app` whenever this
/// module is compiled, but it only arms when an invocation path
/// exists: on desktop that is the `--prove` flag (without it the
/// plugin installs nothing, keeping the flag-off plugin set
/// byte-identical in the rendercheck contract's sense); on Android
/// it is always armed, because the settings/about self-check entry
/// is its invocation path. With `LIGHTSHOW_PROVE=0` it installs
/// nothing at all (no resources, no systems) on every platform,
/// which is what makes the env switch a complete disable rather
/// than a muted one.
pub struct ProvePlugin {
    pub asset_root: PathBuf,
    pub data_dir: PathBuf,
    /// An invocation path exists (see the type docs).
    pub armed: bool,
    /// `--prove` runs exit once their evaluation completes.
    pub exit_after_evaluation: bool,
}

impl Plugin for ProvePlugin {
    fn build(&self, app: &mut App) {
        if !proving_enabled() || !self.armed {
            return;
        }
        app.insert_resource(ProveConfig {
            asset_root: self.asset_root.clone(),
            data_dir: self.data_dir.clone(),
            exit_after_evaluation: self.exit_after_evaluation,
        })
        .init_resource::<ProveLive>()
        .init_resource::<ProveRequest>()
        .add_systems(
            Update,
            (sample_prove_live, run_requested_evaluation).chain(),
        );
    }
}

/// Per-frame sampler: records the frame time (bounded ring) and any
/// state transition taken. This is observation prep for the
/// on-demand checks — it evaluates nothing and writes nothing.
fn sample_prove_live(
    time: Res<Time<Real>>,
    state: Res<State<GameState>>,
    mut live: ResMut<ProveLive>,
) {
    let delta_ms = time.delta().as_secs_f64() * 1000.0;
    if delta_ms > 0.0 {
        live.frame_samples_ms.push(delta_ms);
        if live.frame_samples_ms.len() > FRAME_SAMPLE_WINDOW {
            let excess = live.frame_samples_ms.len() - FRAME_SAMPLE_WINDOW;
            live.frame_samples_ms.drain(..excess);
        }
    }
    let current = *state.get();
    match live.last_state {
        None => live.last_state = Some(current),
        Some(previous) if previous != current => {
            live.transitions.push((previous, current));
            live.last_state = Some(current);
        }
        _ => {}
    }
}

/// The evaluator: runs only when [`ProveRequest`] is set. Builds
/// the registry from live state, evaluates once, writes the verdict
/// record under the data dir, and keeps the evaluation in
/// [`ProveLive`] for inspection. Observe-mode: a FAIL verdict is
/// reported, never acted on — play is never blocked.
fn run_requested_evaluation(
    config: Res<ProveConfig>,
    mut request: ResMut<ProveRequest>,
    mut live: ResMut<ProveLive>,
    state: Res<State<GameState>>,
    mut exit: MessageWriter<AppExit>,
) {
    if !request.requested {
        return;
    }
    request.requested = false;
    let inputs = ProveInputs {
        manifest_root: PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/assets")),
        asset_root: config.asset_root.clone(),
        scratch_dir: config.data_dir.join("scratch-save"),
        current_state: *state.get(),
        transitions: live.transitions.clone(),
        frame_samples_ms: live.frame_samples_ms.clone(),
    };
    match run_evaluation(&inputs, &config.data_dir) {
        Ok(outcome) => {
            eprintln!(
                "[light-show] prove: verdict {} ({}/{}/{} pass/fail/error) in {} ms — {}",
                outcome.evaluation.verdict(),
                outcome.evaluation.counts().0,
                outcome.evaluation.counts().1,
                outcome.evaluation.counts().2,
                outcome.duration_ms,
                outcome.verdict_record.display(),
            );
            println!("{}", schisma::report::render_text(&outcome.evaluation));
            let exit_after = config.exit_after_evaluation;
            live.last_evaluation = Some(outcome.evaluation);
            if exit_after {
                exit.write(AppExit::Success);
            }
        }
        Err(e) => {
            eprintln!("[light-show] prove: evaluation could not run: {e}");
            if config.exit_after_evaluation {
                exit.write(AppExit::Success);
            }
        }
    }
}

/// Installs the `--prove` driver: walks menu → companion select →
/// menu on the render-check schedule, requests one evaluation once
/// the walk and the frame-sample minimum are in place, and (via the
/// plugin's `exit_after_evaluation`) exits when it completes. Call
/// only for a real `--prove` run; normal runs must not call this.
pub fn add_prove_driver(app: &mut App) {
    app.add_systems(Update, prove_driver);
}

/// The `--prove` driver system.
fn prove_driver(
    mut live: ResMut<ProveLive>,
    mut request: ResMut<ProveRequest>,
    mut next_state: ResMut<NextState<GameState>>,
    mut exit: MessageWriter<AppExit>,
) {
    live.driver_frame += 1;
    if live.driver_frame == PROVE_ENTER_PICKER_FRAME {
        next_state.set(GameState::CompanionSelect);
    }
    if live.driver_frame == PROVE_ENTER_MENU_FRAME {
        next_state.set(GameState::MainMenu);
    }
    if live.driver_frame >= PROVE_EVALUATE_FRAME
        && live.frame_samples_ms.len() >= FRAME_SAMPLE_MIN
        && live.last_evaluation.is_none()
        && !request.requested
    {
        request_self_check(&mut request);
    }
    if live.driver_frame >= PROVE_FRAMES_MAX {
        exit.write(AppExit::Success);
    }
}

/// One evaluation run's outcome: the schisma evaluation plus the
/// bookkeeping the caller reports.
pub struct ProveOutcome {
    /// The evaluated checks, in registration order.
    pub evaluation: schisma::Evaluation,
    /// Wall time of the whole run (registry build + evaluation +
    /// verdict write), milliseconds.
    pub duration_ms: u128,
    /// Path of the JSON verdict record (`schisma/verdict/1`).
    pub verdict_record: PathBuf,
}

/// Everything the four checks observe, snapshot as plain data so
/// the registry can be built (and unit-tested) without a Bevy app.
pub struct ProveInputs {
    /// The build tree's asset directory: the manifest source.
    pub manifest_root: PathBuf,
    /// The resolved asset root (through `asset_root`).
    pub asset_root: PathBuf,
    /// Scratch directory for the save roundtrip — never the real
    /// save directory.
    pub scratch_dir: PathBuf,
    /// The game's current state at evaluation time.
    pub current_state: GameState,
    /// Transitions taken since startup, in order.
    pub transitions: Vec<(GameState, GameState)>,
    /// Frame-time samples (ms), oldest first.
    pub frame_samples_ms: Vec<f64>,
}

/// Build the registry for one evaluation and run it, writing the
/// verdict record (JSON + Markdown twin) under `data_dir` through
/// the schisma store. Detail evidence (the transition log, the
/// frame-pacing numbers) is recorded to the probe log alongside.
///
/// # Errors
/// A message when the registry cannot be built or the verdict
/// cannot be written. Individual check failures are FAIL/ERROR
/// outcomes inside the evaluation, not errors of this call.
pub fn run_evaluation(inputs: &ProveInputs, data_dir: &Path) -> Result<ProveOutcome, String> {
    let started = Instant::now();
    let registry = build_registry(inputs)?;
    let mut store = Store::open(data_dir, Retention::default())
        .map_err(|e| format!("cannot open proving store at {}: {e}", data_dir.display()))?;
    let mut detail = std::collections::BTreeMap::new();
    detail.insert(
        "manifestRoot".to_string(),
        JsonValue::Str(inputs.manifest_root.display().to_string()),
    );
    detail.insert(
        "assetRoot".to_string(),
        JsonValue::Str(inputs.asset_root.display().to_string()),
    );
    detail.insert(
        "currentState".to_string(),
        JsonValue::Str(format!("{:?}", inputs.current_state)),
    );
    detail.insert(
        "transitions".to_string(),
        JsonValue::Arr(
            inputs
                .transitions
                .iter()
                .map(|(from, to)| JsonValue::Str(format!("{from:?}->{to:?}")))
                .collect(),
        ),
    );
    if let Some(p95) = percentile_95(&inputs.frame_samples_ms) {
        detail.insert(
            "frameP95Ms".to_string(),
            JsonValue::Num((p95 * 100.0).round() / 100.0),
        );
        detail.insert(
            "frameSamples".to_string(),
            JsonValue::Num(inputs.frame_samples_ms.len() as f64),
        );
    }
    let _ = store.record(HOST, "evaluation-inputs", JsonValue::Obj(detail));
    let evaluation = registry.evaluate();
    let (verdict_record, _md) = store
        .write_verdict(&evaluation)
        .map_err(|e| format!("cannot write verdict record: {e}"))?;
    Ok(ProveOutcome {
        evaluation,
        duration_ms: started.elapsed().as_millis(),
        verdict_record,
    })
}

/// Build the four-check registry over `inputs`.
///
/// # Errors
/// A message when a check id is rejected or registration fails —
/// a configuration error at build time, never a mid-run surprise.
pub fn build_registry(inputs: &ProveInputs) -> Result<Registry, String> {
    let mut registry = Registry::new(HOST).map_err(|e| e.to_string())?;

    // assets-complete: the manifest is censused from the build
    // tree now; the probe verifies every entry under the resolved
    // asset root at evaluation time.
    let manifest = census_assets(&inputs.manifest_root);
    let asset_root = inputs.asset_root.clone();
    registry
        .register(
            Check::new(
                "assets-complete",
                "every asset in the build-time manifest census is present, \
                 non-empty, and readable under the resolved asset root",
                Expect::Equals(JsonValue::Str(match &manifest {
                    Ok(m) => assets_summary(m.files.len(), m.files.len(), &[]),
                    Err(_) => "<census failed>".to_string(),
                })),
                move || {
                    let manifest = manifest
                        .as_ref()
                        .map_err(|e| schisma::Error::Invalid(e.clone()))?;
                    let (loaded, missing) = verify_assets(manifest, &asset_root);
                    Ok(JsonValue::Str(assets_summary(
                        loaded,
                        manifest.files.len(),
                        &missing,
                    )))
                },
            )
            .map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;

    // state-machine-legal.
    let current = inputs.current_state;
    let transitions = inputs.transitions.clone();
    registry
        .register(
            Check::new(
                "state-machine-legal",
                "current state is in the declared GameState set and every \
                 transition taken is a declared edge",
                Expect::IsTrue,
                move || Ok(JsonValue::Bool(state_machine_legal(current, &transitions))),
            )
            .map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;

    // save-roundtrip (scratch dir only).
    let scratch_dir = inputs.scratch_dir.clone();
    registry
        .register(
            Check::new(
                "save-roundtrip",
                "a fixture save written to the scratch dir through save::save \
                 reads back through save::load byte-identical",
                Expect::IsTrue,
                move || Ok(JsonValue::Bool(save_roundtrip(&scratch_dir))),
            )
            .map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;

    // frame-pacing (on-demand form: judged here, at invocation,
    // over the already-sampled window — never per frame).
    let samples = inputs.frame_samples_ms.clone();
    registry
        .register(
            Check::new(
                "frame-pacing",
                "p95 frame time over the sampled window is within the \
                 title's frame budget",
                Expect::InRange {
                    min: 0.0,
                    max: FRAME_BUDGET_P95_MS,
                },
                move || match percentile_95(&samples) {
                    Some(p95) if samples.len() >= FRAME_SAMPLE_MIN => Ok(JsonValue::Num(p95)),
                    _ => Err(schisma::Error::Invalid(format!(
                        "only {} frame samples (need {FRAME_SAMPLE_MIN})",
                        samples.len()
                    ))),
                },
            )
            .map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;

    Ok(registry)
}

/// The `assets-complete` evidence string: `loaded/total`, with the
/// first missing names appended on any shortfall.
fn assets_summary(loaded: usize, total: usize, missing: &[String]) -> String {
    if missing.is_empty() {
        format!("{loaded}/{total} present and readable")
    } else {
        format!(
            "{loaded}/{total} present and readable; missing or unreadable: {}",
            missing.join(", ")
        )
    }
}

/// A bounded recursive census of an asset root: relative file
/// paths, sorted, directories descended to [`ASSET_CENSUS_MAX_DEPTH`].
pub struct AssetManifest {
    /// The root the census was taken from.
    pub root: PathBuf,
    /// Relative file paths under `root`, sorted.
    pub files: Vec<PathBuf>,
}

/// Census `root`.
///
/// # Errors
/// A message when the root cannot be read or a bound is exceeded.
pub fn census_assets(root: &Path) -> Result<AssetManifest, String> {
    let mut files = Vec::new();
    let mut stack: Vec<(PathBuf, usize)> = vec![(root.to_path_buf(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        if depth > ASSET_CENSUS_MAX_DEPTH {
            return Err(format!(
                "asset census exceeds depth {ASSET_CENSUS_MAX_DEPTH} at {}",
                dir.display()
            ));
        }
        let entries = std::fs::read_dir(&dir)
            .map_err(|e| format!("cannot read asset dir {}: {e}", dir.display()))?;
        for entry in entries {
            let entry = entry.map_err(|e| format!("asset census entry: {e}"))?;
            let path = entry.path();
            let kind = entry
                .file_type()
                .map_err(|e| format!("asset census file type: {e}"))?;
            if kind.is_dir() {
                stack.push((path, depth + 1));
            } else if kind.is_file() {
                files.push(
                    path.strip_prefix(root)
                        .map_err(|_| "census path outside root".to_string())?
                        .to_path_buf(),
                );
                if files.len() > ASSET_CENSUS_MAX_ENTRIES {
                    return Err(format!(
                        "asset census exceeds {ASSET_CENSUS_MAX_ENTRIES} entries"
                    ));
                }
            }
        }
    }
    files.sort();
    Ok(AssetManifest {
        root: root.to_path_buf(),
        files,
    })
}

/// Re-verify a manifest against a runtime asset root: returns
/// (loaded, missing-or-unreadable names, capped at
/// [`MISSING_EVIDENCE_MAX`]). An entry loads when it exists under
/// `asset_root`, is a non-empty file, and opens for reading.
fn verify_assets(manifest: &AssetManifest, asset_root: &Path) -> (usize, Vec<String>) {
    let mut loaded = 0usize;
    let mut missing: Vec<String> = Vec::new();
    for rel in &manifest.files {
        let path = asset_root.join(rel);
        let ok = std::fs::metadata(&path)
            .map(|md| md.is_file() && md.len() > 0)
            .unwrap_or(false)
            && std::fs::File::open(&path).is_ok();
        if ok {
            loaded += 1;
        } else if missing.len() < MISSING_EVIDENCE_MAX {
            missing.push(rel.display().to_string());
        }
    }
    (loaded, missing)
}

/// The `state-machine-legal` predicate over a snapshot.
pub fn state_machine_legal(current: GameState, transitions: &[(GameState, GameState)]) -> bool {
    DECLARED_STATES.contains(&current)
        && transitions.iter().all(|edge| DECLARED_EDGES.contains(edge))
}

/// Restores `LIGHTSHOW_SAVE_DIR` on drop, so the roundtrip probe
/// can never leak its scratch override into the game's real saves.
struct SaveDirRestore(Option<std::ffi::OsString>);

impl SaveDirRestore {
    fn point_at(dir: &Path) -> Self {
        let previous = std::env::var_os("LIGHTSHOW_SAVE_DIR");
        std::env::set_var("LIGHTSHOW_SAVE_DIR", dir);
        Self(previous)
    }
}

impl Drop for SaveDirRestore {
    fn drop(&mut self) {
        match &self.0 {
            Some(value) => std::env::set_var("LIGHTSHOW_SAVE_DIR", value),
            None => std::env::remove_var("LIGHTSHOW_SAVE_DIR"),
        }
    }
}

/// The `save-roundtrip` probe: writes a fixture save into
/// `scratch_dir` through the game's own `save` / `load` pair and
/// compares the roundtripped data against the fixture. Writes only
/// under `scratch_dir`; the scratch save is removed afterwards.
fn save_roundtrip(scratch_dir: &Path) -> bool {
    if std::fs::create_dir_all(scratch_dir).is_err() {
        return false;
    }
    let _restore = SaveDirRestore::point_at(scratch_dir);
    let mut fixture = SaveData::default();
    fixture.complete_level("prove-roundtrip");
    fixture.cores = 7;
    let expected = serde_json::to_string(&fixture).unwrap_or_default();
    let written = save::save(&fixture).is_ok();
    let loaded = save::load();
    let roundtripped = serde_json::to_string(&loaded).unwrap_or_default();
    let _ = std::fs::remove_file(scratch_dir.join(save::SAVE_FILENAME));
    written && roundtripped == expected
}

/// p95 of a sample set (nearest-rank), or `None` when empty.
pub fn percentile_95(samples: &[f64]) -> Option<f64> {
    if samples.is_empty() {
        return None;
    }
    let mut sorted: Vec<f64> = samples.iter().copied().filter(|v| v.is_finite()).collect();
    if sorted.is_empty() {
        return None;
    }
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let rank = ((sorted.len() as f64) * 0.95).ceil() as usize;
    let idx = rank.saturating_sub(1).min(sorted.len() - 1);
    Some(sorted[idx])
}

/// The declared state/edge tables as name sets, for census-style
/// assertions (and for the settings surface to display).
pub fn declared_state_names() -> BTreeSet<&'static str> {
    DECLARED_STATES
        .iter()
        .map(|s| match s {
            GameState::MainMenu => "MainMenu",
            GameState::CompanionSelect => "CompanionSelect",
            GameState::LevelSelect => "LevelSelect",
            GameState::Playing => "Playing",
            GameState::OutageActive => "OutageActive",
            GameState::Results => "Results",
            GameState::Credits => "Credits",
            GameState::Warehouse => "Warehouse",
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_inputs(root: &Path) -> ProveInputs {
        ProveInputs {
            manifest_root: root.to_path_buf(),
            asset_root: root.to_path_buf(),
            scratch_dir: root.join("scratch"),
            current_state: GameState::MainMenu,
            transitions: vec![
                (GameState::MainMenu, GameState::CompanionSelect),
                (GameState::CompanionSelect, GameState::MainMenu),
            ],
            frame_samples_ms: vec![16.7; 120],
        }
    }

    fn write_asset(root: &Path, rel: &str, bytes: &[u8]) {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn kill_switch_env_semantics() {
        assert!(enabled_for(None));
        assert!(enabled_for(Some("1")));
        assert!(enabled_for(Some("")));
        assert!(!enabled_for(Some("0")));
    }

    #[test]
    fn declared_tables_cover_the_whole_state_set() {
        // Every GameState variant is declared, and every declared
        // edge joins two declared states.
        assert_eq!(DECLARED_STATES.len(), declared_state_names().len());
        for (from, to) in DECLARED_EDGES {
            assert!(DECLARED_STATES.contains(from), "edge from {from:?}");
            assert!(DECLARED_STATES.contains(to), "edge to {to:?}");
        }
    }

    #[test]
    fn state_machine_rejects_undeclared_edges() {
        assert!(state_machine_legal(
            GameState::Playing,
            &[(GameState::LevelSelect, GameState::Playing)]
        ));
        assert!(!state_machine_legal(
            GameState::MainMenu,
            &[(GameState::MainMenu, GameState::Results)]
        ));
    }

    #[test]
    fn percentile_95_nearest_rank() {
        assert_eq!(percentile_95(&[]), None);
        assert_eq!(percentile_95(&[10.0]), Some(10.0));
        let samples: Vec<f64> = (1..=100).map(|n| n as f64).collect();
        assert_eq!(percentile_95(&samples), Some(95.0));
    }

    #[test]
    fn all_four_checks_pass_on_a_healthy_fixture() {
        let _guard = crate::save::tests::ENV_LOCK.lock().unwrap();
        let dir =
            std::env::temp_dir().join(format!("light-show-prove-pass-{}", std::process::id()));
        let root = dir.join("assets");
        write_asset(&root, "fonts/main.ttf", b"font-bytes");
        write_asset(&root, "sprites/dot.png", b"png-bytes");
        let outcome = run_evaluation(&fixture_inputs(&root), &dir.join("data")).unwrap();
        assert_eq!(outcome.evaluation.verdict(), "PASS");
        assert_eq!(outcome.evaluation.counts(), (4, 0, 0));
        assert!(outcome.verdict_record.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn removed_manifest_asset_fails_assets_complete() {
        let _guard = crate::save::tests::ENV_LOCK.lock().unwrap();
        let dir =
            std::env::temp_dir().join(format!("light-show-prove-falsifier-{}", std::process::id()));
        // The build tree (manifest source) is complete; the runtime
        // asset root — the transported copy — is missing one file.
        let manifest_root = dir.join("build-assets");
        write_asset(&manifest_root, "fonts/main.ttf", b"font-bytes");
        write_asset(&manifest_root, "sprites/dot.png", b"png-bytes");
        let asset_root = dir.join("runtime-assets");
        write_asset(&asset_root, "fonts/main.ttf", b"font-bytes");
        let mut inputs = fixture_inputs(&asset_root);
        inputs.manifest_root = manifest_root;
        let registry = build_registry(&inputs).unwrap();
        let evaluation = registry.evaluate();
        assert_eq!(evaluation.verdict(), "FAIL");
        let failed: Vec<&str> = evaluation.out_of_family().map(|r| r.id.as_str()).collect();
        assert_eq!(failed, ["assets-complete"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_scratch_save_fails_save_roundtrip() {
        // The probe writes its own fixture, so corruption is aimed
        // at the mechanism: a scratch dir whose save path is a
        // directory cannot roundtrip, and the check must FAIL
        // (not ERROR, not PASS).
        let _guard = crate::save::tests::ENV_LOCK.lock().unwrap();
        let dir =
            std::env::temp_dir().join(format!("light-show-prove-corrupt-{}", std::process::id()));
        let root = dir.join("assets");
        write_asset(&root, "fonts/main.ttf", b"font-bytes");
        let mut inputs = fixture_inputs(&root);
        inputs.scratch_dir = dir.join("scratch");
        std::fs::create_dir_all(inputs.scratch_dir.join(save::SAVE_FILENAME)).unwrap();
        let registry = build_registry(&inputs).unwrap();
        let evaluation = registry.evaluate();
        let result = evaluation
            .results
            .iter()
            .find(|r| r.id == "save-roundtrip")
            .unwrap();
        assert_eq!(result.outcome, schisma::Outcome::Fail);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn frame_pacing_errors_without_enough_samples() {
        let _guard = crate::save::tests::ENV_LOCK.lock().unwrap();
        let dir =
            std::env::temp_dir().join(format!("light-show-prove-frames-{}", std::process::id()));
        let root = dir.join("assets");
        write_asset(&root, "fonts/main.ttf", b"font-bytes");
        let mut inputs = fixture_inputs(&root);
        inputs.frame_samples_ms = vec![16.7; 3];
        let registry = build_registry(&inputs).unwrap();
        let evaluation = registry.evaluate();
        let result = evaluation
            .results
            .iter()
            .find(|r| r.id == "frame-pacing")
            .unwrap();
        assert_eq!(result.outcome, schisma::Outcome::Error);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_roundtrip_leaves_the_real_save_dir_alone() {
        // Point the "real" save at a sentinel dir, run the probe
        // against a different scratch dir, and confirm the sentinel
        // dir gained no save file and the env was restored.
        let _guard = crate::save::tests::ENV_LOCK.lock().unwrap();
        let dir =
            std::env::temp_dir().join(format!("light-show-prove-sentinel-{}", std::process::id()));
        let sentinel = dir.join("real");
        let scratch = dir.join("scratch");
        std::fs::create_dir_all(&sentinel).unwrap();
        let _restore = SaveDirRestore::point_at(&sentinel);
        assert!(save_roundtrip(&scratch));
        assert!(!sentinel.join(save::SAVE_FILENAME).exists());
        assert_eq!(
            std::env::var("LIGHTSHOW_SAVE_DIR").unwrap(),
            sentinel.display().to_string()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
