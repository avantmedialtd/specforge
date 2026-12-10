# Leave the Credential Store Unread While the Environment Supplies the Credential

## Why

On macOS the operating-system credential store is the keychain, and a keychain item trusts the exact binary that was allowed to read it. An unsigned rebuild is a new binary, so every development build that reads the stored GitHub or BitBucket credential stops on a keychain dialog. In the desktop app that read happens on the main thread, so the whole app, embedded web server included, freezes until the dialog is answered.

Exporting `GH_TOKEN` or the `BITBUCKET_USERNAME` + `BITBUCKET_API_TOKEN` pair should be the way out, since the environment already takes precedence over the store. It is not: every credential resolution reads the stored credential first and only then lets the environment win, and both configuration getters read the stored secret just to report whether the store holds one. The secret is fetched and thrown away, and the dialog appears anyway.

## What Changes

- Credential resolution reads the operating-system credential store, and the legacy plaintext field, only when the environment does not supply a complete credential. The precedence itself is unchanged.
- The GitHub and BitBucket configuration getters read no stored secret while the environment supplies the credential. The active source is `environment` and the stored source is decided from the settings metadata, so neither answer changes.
- Every resolution site goes through this: both pollers, the detail, file and image reads, and the review-action boundary.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `github-pull-requests`: adds *An Environment Token Leaves the Credential Store Unread*.
- `bitbucket-pull-requests`: adds *An Environment Pair Leaves the Credential Store Unread*.

## Impact

- `crates/openspec-app/src/github.rs`, `bitbucket.rs`: `resolve_credential` takes the stored credential as a closure, called only when the environment does not resolve.
- `crates/openspec-app/src/settings.rs`: both configuration views skip the stored read while the environment supplies the credential.
- `crates/openspec-app/src/pull_request_read.rs`, `service.rs`: call sites pass the closure.
- No wire, settings-file or frontend change. A development build run with the credential exported no longer touches the keychain.
