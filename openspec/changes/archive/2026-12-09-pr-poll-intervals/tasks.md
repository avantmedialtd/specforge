## 1. Service

- [x] 1.1 Add `PULL_REQUEST_REFRESH_SECS` and the `set_github_refresh_secs` / `set_bitbucket_refresh_secs` setters to `SettingsStore`, refusing a value outside the range unwritten, with tests on both ends of the range and on the two providers' independence.

## 2. Transports

- [x] 2.1 Add the two Tauri commands and register them in `lib.rs`, `build.rs`'s `APP_COMMANDS` and `capabilities/main.json`.
- [x] 2.2 Add the two `/api/invoke` arms in `dispatch.rs`, with a test.

## 3. Settings view

- [x] 3.1 Add the `api.ts` wrappers and `parseRefreshSeconds` in `settingsFields.ts`, tested.
- [x] 3.2 Add the refresh-interval row to the GitHub and BitBucket cards on both hosts, with component tests.

## 4. Verification

- [x] 4.1 Run the frontend tests, lint and build, and the Rust tests, clippy and fmt.
- [x] 4.2 Check both fields in the served web UI: each stores its own interval and an out-of-range value is refused on the field.
