## Context

`github::resolve_credential(env, stored)` and `bitbucket::resolve_credential(env, stored)` take the stored credential by value, so every caller evaluates `SettingsStore::{github,bitbucket}_stored_credential()`, which reads the operating-system credential store, before the resolver can choose the environment. `SettingsStore::{github,bitbucket}_config_view_with` read the stored credential too, only to decide whether its source is `secure`.

## Decisions

### D1. The resolver takes a closure

`resolve_credential(env, stored: impl FnOnce() -> Option<_>)`. The environment branch returns without calling `stored`; otherwise `stored()` is the answer, as before. Passing a closure keeps the rule in one place and testable with an injected environment and a counting closure, and every call site changes mechanically from `settings.x_stored_credential()` to `|| settings.x_stored_credential()`.

Rejected: a `SettingsStore` method that resolves the environment itself. The environment is injected into the resolvers precisely so tests never mutate the process environment; moving it into the store would undo that.

### D2. The configuration views decide the environment first

Each view computes `environment_available` before anything else and reads the stored credential only when it is false. With the environment active, `active_source` is `environment` whatever the store holds, and `stored_source` already comes from `active_secure_entry` / `active_secure_entries` and the legacy fields, so skipping the read changes neither answer.

### D3. Writes are untouched

Saving or clearing a token still reads the retired secure values to roll back safely. Those reads happen only when the user acts in native Settings, so they are not the unattended dialog this change is about.

## Risks / Trade-offs

- A stored secure entry that has become unreadable is no longer noticed while the environment overrides it. Nothing reported that before either: the view's `secure_available` only mattered when the environment was inactive.
