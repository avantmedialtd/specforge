# Design

## Context

The Files navigator's filter is component state in `PullRequestFiles` (`src/components/PullRequestView.tsx`), seeded with `"all"`. `PullRequestFiles` mounts lazily, on the first visit to the Files tab (`workspace.filesMounted`), so anything it reads on mount lands after the tab is already on screen. The pull-request preferences that already exist, the two automatic loading switches, are application settings in `openspec-app` (`PrContentLoading`), read by every pull-request view through `get_pr_content_loading` and announced by the `pr-content-loading-changed` service notice. The reading width shows how an enum setting tolerates a value it does not know (`DocumentWidth`).

## Goals / Non-Goals

**Goals:**

- One stored default, read by every pull-request view on both hosts, editable in Settings → Integrations.
- A view never loses the reader's own pick to the default, and a view nobody touched never lags behind it.
- No flash of a different filter on the Files tab in the common case.

**Non-Goals:**

- Remembering the last filter a reader picked, per pull request or globally. The setting is chosen in Settings, not learned from the view.
- A default search query, or defaults for the thread filter on Overview.
- Changing the first selected file to suit the filter. The saved place still decides it (`pr-review-workspace`: *Single-File Review Presentation*).
- The terminal frontend, which has no pull-request view.

## Decisions

### D1. An application setting in `openspec-app`, not per-surface view state

`FileFilter` joins `AppSettings` as `default_file_filter`, with the getter and setter on `SettingsStore`, the announcing setter on `AppService` (reads go straight to the store, as the appearance's do), and the commands `get_default_file_filter` / `set_default_file_filter(filter)` on both transports.

Rejected: a `localStorage` key like `specforge.diffLayout`. The diff layout is a toggle made in the view and stays per surface on purpose. This is a reviewing preference chosen in Settings. Settings rows save through the service on both hosts, and a browser-only key would make the desktop and every served tab disagree about a choice the reader made once.

### D2. A tolerant enum read, as `DocumentWidth`

`FileFilter` derives `Serialize` with `rename_all = "camelCase"` (`all`, `unreviewed`, `changed`, `discussion`, `skipped`) and hand-writes `Deserialize`: any value it does not recognise, a string or not, reads as `All`.

Rejected: a derived strict `Deserialize`. A strict enum meeting an unknown value fails the whole settings parse, which moves `settings.json` aside and resets every other setting. As with the reading width, the unknown value is lost on the next write; losing a preference is acceptable, losing the neighbouring settings is not.

### D3. A service notice, not a direct emit

`set_default_file_filter` raises `ServiceNotice::DefaultFileFilterChanged(filter)`, named `default-file-filter-changed`, carrying the bare filter. `spawn_notice_forwarder` and the SSE notice arm already carry every notice to every window and tab, so neither transport gains code of its own.

Rejected: a direct `app.emit` from the Tauri command, as `set_document_width` does. That reaches only desktop windows, so a change made in a browser tab would never reach the desktop, and each transport would have to emit for itself.

### D4. Read once at the view, passed to Files

`PullRequestView` calls `useDefaultFileFilter()` and hands `defaultFilter` to `PullRequestFiles`. The view mounts with the pull request, before its detail is read, so the local settings read has almost always landed by the time Files first renders.

Rejected: reading inside `PullRequestFiles`. It mounts on the first Files visit, so every first visit would render All and then switch.

```mermaid
sequenceDiagram
    participant V as PullRequestView
    participant S as AppService
    participant F as PullRequestFiles
    V->>S: listen default-file-filter-changed, then get_default_file_filter
    S-->>V: unreviewed
    Note over V: detail read lands later
    V->>F: mount with defaultFilter = unreviewed
    S-->>V: notice: skipped
    V->>F: defaultFilter = skipped (followed only while picked is null)
```

### D5. The view follows the default until the reader picks

`PullRequestFiles` holds `picked: FileFilter | null`, starting at `null`. The filter in use is `picked ?? defaultFilter`. Changing the select, or Clear filters (which picks `"all"`), sets `picked`. The existing fallback for unknown progress stays where it is, applied to the filter in use.

$$filter_{view} = \begin{cases} picked & \text{if the reader picked in this view} \\ default & \text{otherwise} \end{cases}$$

Rejected: copying the default into state on mount. A view would then lag behind a default chosen while it is open, and the read that lands just after mount would need an effect that races the reader's first pick. Rejected too: resetting a view's pick when the default changes, which would take away a filter the reader chose in the middle of reviewing.

### D6. No first-paint mirror

Until the read lands, or if it fails, the default is All. Nothing is mirrored into `localStorage`.

Rejected: a mirror like the reading width's. That one exists because the width shapes the very first frame of every document. Here the read nearly always lands before the detail does (D4), and the worst case is one frame of All, which is what every reader sees today.

### D7. Settings: a native select between the loading switches and the skip patterns

`DefaultFileFilterRow` in `IntegrationsGroup.tsx` renders a `<select>` styled as `settings-text-input`, shown while either provider is on. It persists on change. While a write is in flight the select shows the pick being saved; on failure it returns to the stored value and the row reports the failure.

Rejected: a radio-button row (`settings-choice`). Five choices with labels as long as "Changed since review" wrap badly at the narrow Settings width, and the Files tab itself offers the same list as a select.

## Risks / Trade-offs

- **The pull-request window's command list.** The window's capability grants only the commands it calls, so a missing `allow-get-default-file-filter` in `pull-request.json` would make every detached view fall back to All silently. Mitigation: `pull_request_window.rs`'s test that pins the window's commands gains the read and asserts the write stays main-only.
- **A missing web arm fails only at run time.** Mitigation: `dispatch.rs` tests for both commands, including that the write raises the notice on the stream.
- **Unreviewed hides the selected file.** With the default Unreviewed, a saved place on a viewed file opens on a file the tree does not list. Mitigation: none needed; the navigator already identifies a current file outside the filter, and Next moves to the first unreviewed file.
- **An unknown stored value is overwritten.** Mitigation: accepted as in D2, and pinned by a test so it stays a decision.
