# Pull-Request Refresh Intervals in Settings

## Why

Each pull-request integration already refreshes on its own persisted interval (`github.refreshSecs`, `bitbucket.refreshSecs`, 120 seconds by default), but the only way to change one is to edit the settings file by hand. The two providers have different costs: a GitHub refresh is one GraphQL query, a BitBucket refresh is two requests plus one per workspace against a 1,000-an-hour limit. A reader may want one refreshed often and the other rarely.

## What Changes

- Each pull-request card in Settings → Integrations gains a "Refresh interval (seconds)" field while its integration is on, on the desktop and in the browser skin. Each card edits its own provider's interval; neither touches the other's.
- Two commands, `set_github_refresh_secs` and `set_bitbucket_refresh_secs`, on both transports. They accept 60 to 86,400 seconds and refuse anything else without writing, so a stored value is never one the poller would silently raise.
- The pollers are unchanged: they read the setting on every tick, so a new interval applies to the wait already under way. The 60-second floor still protects a hand-edited file.

The quota integrations (Claude, ChatGPT) and the terminal frontend are out of scope.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `github-pull-requests`: the refresh interval becomes a setting a frontend can write, within a stated range.
- `bitbucket-pull-requests`: the same, for BitBucket's own interval.
- `settings-view`: each pull-request card offers its provider's refresh interval while on.

## Impact

- `crates/openspec-app/src/settings.rs`: the accepted range and the two setters.
- `crates/specforge` (`commands.rs`, `lib.rs`, `build.rs`, `capabilities/main.json`) and `crates/specforge-web/src/dispatch.rs`: the two commands.
- `src/api.ts`, `src/settingsFields.ts`, `src/components/settings/IntegrationsGroup.tsx`: the wrappers, the parser and the row.
