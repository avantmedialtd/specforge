# Choose the Default File Filter

## Why

Every pull request's Files tab opens on the All filter, so a reviewer who works through what is left to review re-picks Unreviewed on every pull request, and again in every window. The filter they want is a preference about how they review, not about any one pull request, so it should be set once.

## What Changes

- A new application setting, **Default file filter**: All, Unreviewed, Changed since review, Has discussion or Skipped. It defaults to All, so nothing changes until a reader picks another.
- Settings → Integrations shows it as a choice after the two automatic loading switches and before "Skip in review", while either pull-request provider is on, persisting on change like the other choices there.
- A pull request's Files navigator starts on the default filter. It follows the default, including a change made in Settings while the view is open, until the reader picks a filter in that view; from then on the reader's pick holds for that view. Clear filters picks All.
- A progress-dependent default (Unreviewed, Changed since review, Skipped) while progress is unknown falls back to All exactly as a reader's own pick does today, and applies once progress is known. The default never moves the selected file.
- The setting is stored once, shared by the desktop app and the browser skin, and announced to every window and tab when it changes.

```mermaid
flowchart LR
    S[Settings → Integrations<br/>Default file filter] -->|set_default_file_filter| A[AppService<br/>settings.json]
    A -->|default-file-filter-changed| V[Every pull-request view<br/>main, window, browser tab]
    A -->|get_default_file_filter| V
    V --> F{Reader picked<br/>a filter here?}
    F -->|no| D[Files list uses the default]
    F -->|yes| R[Files list keeps the reader's pick]
```

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `pr-review-workspace`: adds *A Default File Filter* (the stored default, how the Files navigator starts on it and when a reader's own pick takes over), and lets *Review-Aware File Navigation* read that one setting.
- `settings-view`: Integrations gains the Default file filter choice, placed after the loading switches and before the skip patterns, on both rich hosts.

## Impact

- `crates/openspec-app`: `FileFilter` in `settings.rs` (tolerant read, as `DocumentWidth`) with the store's getter and setter, `AppService::set_default_file_filter`, the `default-file-filter-changed` service notice in `events.rs`, wire-shape tests.
- `crates/specforge`: the two commands, `generate_handler!`, `build.rs`'s `APP_COMMANDS`, `main.json` (get and set) and `pull-request.json` (get only), and the pull-request window's command list.
- `crates/specforge-web`: two `dispatch.rs` arms; the notice reaches the SSE stream through the existing notice arm.
- `src/`: the type and event in `types.ts`, the wrappers in `api.ts`, a `useDefaultFileFilter` hook, the Files navigator in `PullRequestView.tsx`, and a row in `IntegrationsGroup.tsx`.
- Not changed: the filters themselves and what each matches, the selection rules (the saved place still decides the first file), the terminal frontend (it has no pull-request view), commit detail's diff host, and every provider read. The search query is not part of the default, and nothing about a view's pick is persisted.
