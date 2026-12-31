# Design

## Context

The Mac holds a valid Apple Development certificate for team `9GZEWFDWZ3` (Avant Media LTD), expiring 2027-01-30. No Developer ID certificate exists and the repository has no signing secrets. Tauri CLI is 2.11.4.

## Decisions

### D1. One committed switch for public signing

`FIRST_SIGNED_RELEASE: string | null` lives beside `RELEASE_VERSION` in `site/src/site-config.ts`. A release is signed when the constant is set and the release's version is not lower than it. The workflow, the site and the release command all decide from it.

- `null`: releases build exactly as today, and nothing claims to be signed.
- Set: signing is mandatory. A missing secret, a failed notarization or a failed staple fails the release. There is no fallback to unsigned output.

Rejected: requiring the secrets at once, which would block every release (Windows, Linux and npm included) until the certificate exists. Rejected: signing whenever secrets happen to be present, which could publish an unsigned release under copy that says it is signed.

The version comparison uses a function over `string`. Comparing the literal-typed constant directly stops compiling when `/release` changes it.

### D2. Signing runs in its own job

`build-macos` compiles without credentials. In signed mode it hands its output to `sign-macos.yml`, a reusable workflow that holds the certificate and runs no package manager, compiler or third-party action. Setting the secrets on `tauri build` would expose them to every npm script, Vite plugin and Rust build script. This protects the key; it does not stop a compromised dependency from being signed.

The logic is in `scripts/macos-sign.sh`, shared by releases and `signing-rehearsal.yml`. The rehearsal exists because the release workflow may only run on a `v*` tag, and `check-site-version` rejects prerelease tags.

### D3. What is notarized

The app is notarized and stapled, then packed into a disk image that is itself signed, notarized and stapled. Tauri 2.11.4 does not notarize the image and ignores a failed staple, so the script does both and validates them. Bare binaries cannot be stapled: they are notarized in a zip, and Gatekeeper looks the ticket up online. Thin `specforge-serve` slices are signed for npm as well as the universal file. Every bare binary gets an explicit identifier.

### D4. No entitlements

A search of `crates/` found nothing that needs one under the hardened runtime. Local builds use the hardened runtime too, so a restriction shows up on the maintainer's Mac first.

### D5. The local installer

`scripts/install-local.ts` follows `worktree-slot.ts`: exported pure functions with tests, and a thin I/O shell.

1. **Preflight.** Main checkout, `master`, clean, equal to `origin/master`; exactly one valid Apple Development identity for the team; enough free disk. Warn when the certificate has under 30 days left.
2. **Skip** when every path changed since the installed commit is known not to be part of the app. An unknown path means build.
3. **Build** with `tauri build --bundles app` and inline `--config`. The version is the latest final tag, and the commit is written to `Info.plist`, so the signature covers it. Inherited `APPLE_*` variables are removed: notarization credentials would make Tauri submit a development build to Apple.
4. **Verify** signature, team, identifier and runtime flag while the old app still runs.
5. **Stop** only the installed app and the main checkout's dev app, matched by exact executable path. Ask them to quit, then send SIGTERM, never SIGKILL. An app from any other worktree is never touched.
6. **Swap** by rename on the same volume, keeping the old copy until the new one verifies in place. Any failure restores it.
7. **Relaunch** only if an app was running, with the environment a Dock launch would have, so a missing `PATH` entry or credential shows up now rather than at the next login.

`--build-only` stops after step 4 and runs in any checkout. `--print` reports the plan and changes nothing.

An install failure never undoes a merge. It is reported.

### D6. Tailscale discovery without a shell

A Dock launch has `PATH=/usr/bin:/bin:/usr/sbin:/sbin`. Discovery then finds no `tailscale`, and requests through `tailscale serve` are refused while localhost works. On macOS, discovery falls back to the known install locations when `PATH` has none.

## Risks

- **Unsent review comments are lost** when the running app is replaced. Accepted for now; saved drafts would be a separate change.
- **First signed launch may show keychain dialogs**, up to one per stored credential. Until answered, the app is running but its web server is silent. The installer reports "installed", "running" and "web UI answering" separately.
- **Credentials exported in a shell** do not reach a Dock-launched app, which uses the ones saved in Settings.
- **Renewing the certificate** may bring the keychain dialog back once.
- **Public signing is unproven** until the certificate exists. The rehearsal must pass before `FIRST_SIGNED_RELEASE` is set.
- **The site deploys before the release finishes building**, so a release that fails to sign leaves the site ahead of it. This window already exists for download links.
