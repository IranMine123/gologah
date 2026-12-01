# Gologah advanced capabilities design

## Intent

Grow Gologah from a hardware checker into a reliable local gaming performance workspace. Help a player understand likely game performance, compare sourced benchmark observations, inspect trends over time, refresh requirement data, and select the GPU relevant to a game. The app remains usable offline after data has been collected.

## Goals

- Store benchmark observations and monitoring samples locally in SQLite, with explicit provenance, capture date, configuration, and confidence.
- Provide FPS ranges only when matching sourced data supports them, and explain the assumptions and uncertainty.
- Retain monitoring data across restarts and export selected ranges as CSV and charts.
- Cache Steam lookup results, refresh cached records, and expose stale, missing, and unmatched requirement data.
- Represent multiple GPUs and let users select the adapter used for an estimate or game profile.
- Add unit and integration coverage for persistence, calculations, parsing, import/export, and supported hardware selection behavior.
- Keep Rust code readable and free of inline documentation comments as requested.

## Non-goals

- No hosted service or automatic upload of hardware, benchmark, or monitoring data.
- No promise of exact FPS or universal prediction quality.
- No kernel drivers, overclocking controls, or automatic game-setting changes.
- No assertion that a GPU is assigned to a specific process unless the platform can provide that evidence.

## Current state and constraints

- The active Cargo binary is `src/app/main.rs`; library features live in `src/lib.rs` and UI pages under `src/app/pages/`.
- `Sampler` in `src/monitor.rs` samples system-wide CPU, GPU, memory, disk, and CPU temperature once per second. It currently does not persist samples.
- GPU discovery uses `sysinfo::Gpus`; `SystemInfo::primary_gpu` chooses the best known adapter by score, then discrete status and VRAM. `Sampler` reports the busiest observable adapter.
- Steam search/detail calls in `src/steam.rs` create a request agent per operation and do not cache results. Requirement data is extracted from publisher-provided HTML.
- Game requirements and hardware scores are embedded JSON. Unknown or partially matched requirements can be surfaced.
- User settings are JSON under the per-user configuration directory. The repository has unit tests in source modules, but the current environment does not have `cargo` on PATH. `gh` is authenticated.
- Rune UI state and background work are coordinated in `src/app/main.rs`, with feature pages in `src/app/pages/`. Avoid moving persistence work onto the UI thread.

## Approaches

1. **Local-first SQLite, selected.** SQLite stores monitoring history, Steam cache, benchmark observations, and metadata. Users can import and export benchmark bundles for community exchange. This keeps private telemetry on-device, supports offline use, and provides a verifiable route for real benchmark observations without operating a server.
2. **Shared hosted benchmark service.** A remote API aggregates user submissions and enables global comparison. It adds server operations, authentication or abuse controls, privacy policy, and ongoing hosting work that the current repository does not contain.

## Decisions

- Database location follows the existing per-user application data convention. Schema migrations are versioned and transactional.
- SQLite is the local source of truth for time-series samples, cached Steam details, benchmark submissions, and app metadata. Existing JSON settings stay in place unless a specific relational need emerges.
- Benchmark records include component model, component score or observed game FPS, benchmark/game identifier, resolution, quality preset, capture timestamp, source, source URL or import bundle identifier, driver/runtime where known, and optional notes. The first release starts from versioned user imports rather than inventing a bundled dataset. Imports are validated, deduplicated, and never silently treated as verified.
- Confidence is represented with a documented, deterministic score derived from sample count, source quality, hardware/config match, and data recency. The UI shows the contributing reasons. Missing evidence yields low confidence or no estimate.
- FPS prediction is a range based on matching imported game-specific observations and transparent selection of comparable configurations. Resolution, preset, upscaling technology, and GPU selection are inputs. Generic component scores do not produce FPS. Unsupported combinations show insufficient data instead of a fabricated number.
- Monitoring persistence has a bounded retention policy, user-visible configuration, and controls to start/stop recording, delete history, and export a time range. Recording starts only when the user starts a session. CSV uses stable column names and timestamps. Reports include charts rendered from selected stored samples.
- Steam detail responses are cached with fetched/updated timestamps and a refresh action. Cache freshness is visible. Parsing preserves original requirement text, mapped fields, and unknown lines so missing requirements are actionable.
- GPU inventory stores stable adapter identity where available, model/vendor, integrated/discrete classification, and available telemetry. Users can choose an adapter per game/profile and an app-wide default. Automatic selection is labeled as an estimate when process-to-adapter mapping is unavailable.
- UI changes add focused controls on Games, Monitor, Steam, and Settings pages while keeping existing navigation and Persian/English localization.

## Data model outline

- `benchmark_observations`: game FPS records with provenance and configuration fields.
- `component_benchmark_observations`: CPU/GPU scores with benchmark suite, unit, date, and provenance.
- `monitor_sessions` and `monitor_samples`: timestamped samples grouped into sessions, with per-GPU metrics and the existing CPU/RAM/disk/temperature fields.
- `steam_cache`: app ID, payload/schema version, raw requirement text, parsed fields, fetched time, and last refresh outcome.
- `game_profiles`: game ID/name, selected GPU identity, resolution, preset, upscaler, and optional benchmark links.
- `app_metadata`: schema version and migration state.

## User experience

- Games page: set the FPS profile resolution, quality, and upscaler in Settings; see a game-specific low/typical/high range, source, date, confidence, and a short explanation.
- Benchmark data in Settings: compare imported CPU/GPU component scores, inspect provenance, import/export a versioned JSON bundle, and flag unsupported records.
- Monitor page: choose recording behavior and retention, browse sessions and historical charts, export CSV, and delete selected history.
- Steam page: show cache age and refresh state, retain original requirements, and list unknown or unmapped requirement lines.
- Settings: configure database/retention actions and import/export controls, with a clear local-data status.

## Branch and pull request strategy

Use a base branch from the current `main` and split work into reviewable PRs with explicit dependencies:

1. `feature/local-data-store`: SQLite dependency, migrations, repositories, initialization, and tests.
2. `feature/monitor-history`: persisted monitoring sessions, retention, charts, CSV export, and tests.
3. `feature/steam-cache`: cache, refresh UX, mapping diagnostics, and tests.
4. `feature/benchmark-fps`: benchmark import/export, confidence model, FPS range engine, UI, and tests.
5. `feature/gpu-selection`: richer adapter identity/selection and integration into monitor and game profiles, with platform-aware tests.

The dependency order may be adjusted after implementation planning. Each PR should build on the preceding merged branch or target its parent feature branch until the stack is ready to merge.

## Acceptance criteria

- The app creates and migrates its local database without losing data after restart.
- A monitor session can be recorded, queried, visualized, exported to CSV, and deleted according to the retention setting.
- Steam results are served from cache when appropriate, can be refreshed, and expose fetched time plus unmapped requirement text.
- Benchmark imports validate schema and provenance. FPS outputs show a bounded range, source, date, confidence, and reasons, or explicitly report insufficient data.
- Users can select from detected GPU adapters and selections are persisted by game/profile. Unsupported process-level attribution is clearly indicated.
- Automated tests cover migrations, repository operations, retention, CSV escaping, cache refresh behavior, benchmark validation/deduplication, confidence and FPS range calculations, and GPU selection.
- Each branch passes formatting, tests, and linting. Pull requests describe scope, test evidence, and known platform limitations.

## Builder choices

- Select a maintained Rust SQLite library and migration mechanism compatible with the project's edition and desktop targets.
- Select an offline charting approach compatible with Rune and the standalone HTML report.
- Keep imports and exports versioned and deterministic.
- Preserve existing app behavior while adding unavailable-data states for unsupported metrics.

## User decisions

- Benchmark collection starts with user imports that retain source provenance. Missing game data is reported as insufficient.
- Monitoring sessions start manually.
- FPS estimates require game-specific FPS observations. Generic CPU/GPU scores are not converted into FPS.
