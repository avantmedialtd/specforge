# Tasks

## 1. Application service

- [x] 1.1 Add `FileFilter` (tolerant hand-written `Deserialize`, derived camelCase `Serialize`) and `AppSettings.default_file_filter` with `#[serde(default)]` in `crates/openspec-app/src/settings.rs`, plus `SettingsStore::default_file_filter` / `set_default_file_filter`, and tests for the default, the round trip, every wire name, an unknown value and its neighbours (`pr-review-workspace`: *A Default File Filter*)
- [x] 1.2 Add `EVENT_DEFAULT_FILE_FILTER_CHANGED` and `ServiceNotice::DefaultFileFilterChanged` with its `notice_envelope` arm and tests in `crates/openspec-app/src/events.rs`; export `FileFilter` from `lib.rs`
- [x] 1.3 Add `AppService::set_default_file_filter`, raising the notice only after a successful write, with tests in `crates/openspec-app/src/service.rs`; the read goes straight to `SettingsStore`, as the appearance's does
- [x] 1.4 Pin the wire values in `crates/openspec-app/tests/wire_shape.rs`

## 2. Shells

- [x] 2.1 Add the two commands to `crates/specforge/src/commands.rs`, `lib.rs`'s `generate_handler!` and `build.rs`'s `APP_COMMANDS`; grant both in `capabilities/main.json` and the read alone in `capabilities/pull-request.json`; add the read to `pull_request_window.rs`'s command list and its test; extend the notice list in `crates/specforge/src/events.rs`'s test
- [x] 2.2 Add the two arms to `crates/specforge-web/src/dispatch.rs` with tests that the read emits nothing and the write announces `default-file-filter-changed`

## 3. Frontend

- [x] 3.1 Mirror `FileFilter` and `EVENT_DEFAULT_FILE_FILTER_CHANGED` in `src/types.ts`; type `FILE_FILTERS` against it and add `normalizeFileFilter` in `src/pullRequestWorkspace.ts`
- [x] 3.2 Add `getDefaultFileFilter`, `setDefaultFileFilter` and `onDefaultFileFilterChanged` to `src/api.ts`, with `src/api.test.ts` coverage
- [x] 3.3 Add `src/hooks/useDefaultFileFilter.ts` (subscribe, then read; fence replies against newer notices; a failed read leaves All) with tests
- [x] 3.4 Read the default in `PullRequestView` and start `PullRequestFiles` on it, following it until the reader picks; Clear filters picks All (`pr-review-workspace`: *A Default File Filter*, *Review-Aware File Navigation*)
- [x] 3.5 Add the Default file filter row to `src/components/settings/IntegrationsGroup.tsx` after the loading switches, with tests (`settings-view`: *The Default File Filter Row*, *Settings Are Organised Into Groups*)
- [x] 3.6 Note the setting in `src/CLAUDE.md` and the notice in `crates/CLAUDE.md`

## 4. Verification

- [x] 4.1 `cargo test` (under `env -u BITBUCKET_API_TOKEN -u BITBUCKET_USERNAME -u GH_TOKEN -u GITHUB_TOKEN`), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`
- [x] 4.2 `bun test`, `bun run lint`, `bun run build`
- [x] 4.3 `cargo mutants --in-diff` against `origin/master` for the two gated crates
- [x] 4.4 Run the served app and walk the scenarios: choose Unreviewed in Settings, open a pull request (it starts on Unreviewed), pick another filter (it holds when the default changes), Clear filters (All), and a failed save on the row
