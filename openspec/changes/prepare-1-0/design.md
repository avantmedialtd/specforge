## Context

The checks below were made on 31 December 2026 against `master` at 69392e8, with `bun audit` and with the RustSec advisories published through OSV. Every update was tried and then reverted, so the lockfiles are still as they were.

**Fonts.** `src/assets/fonts/` holds 15 files from ten families. Each file keeps a copyright line in its name table, and all but Meslo a link to the OFL. None contains the licence text. Nine families are under the OFL and Meslo is under Apache 2.0. The website serves Geist and Geist Mono from `@fontsource`.

**Advisories, before and after a trial update:**

| Where | Before | After | Left over |
|---|---|---|---|
| App npm packages | 18 | 2 | `katex`, `parse5` |
| Website npm packages | 16 | 0 | none |
| Rust crates in `Cargo.lock` | 37 | 11 | `webpki-root-certs` (our pin), `chrono`, and the D-Bus crates |

## Goals / Non-Goals

**Goals:**

- Every bundled font's licence can be read inside the product that bundles it.
- No known advisory with a compatible fix remains when 1.0.0 is tagged.
- Every advisory that remains has a written reason.

**Non-Goals:**

- A notices file for every Rust crate and npm package in the downloads. Many of those licences, MIT included, also ask for their notice to be kept. That needs a generator and a check on each release, so it deserves its own change. Whether 1.0.0 waits for it is the owner's decision.
- A recurring advisory check in CI. A new advisory would fail unrelated work on the day it is published. It can be proposed separately, as a scheduled job.
- Major version upgrades, and replacing `chrono`.
- Defining what 1.0 promises about command-line options or settings files.

## Decisions

### One licence file, shown in Settings

`src/assets/fonts/LICENCES.txt` sits beside the fonts. It lists each family with its files and copyright notice, then gives each licence's text once. The Appearance group ends with a **Font licences** row whose control opens the text in place. The file is loaded with a lazy `?raw` import, so it is part of the bundle that the desktop app and `specforge-serve` both embed, and costs nothing until opened.

Meslo's entry also states that SpecForge changed the files (subset, converted to `woff2`), as Apache 2.0 asks, and carries the Bitstream Vera and DejaVu notices it inherits.

*Rejected: a text file beside each download.* It would touch the DMG, `.deb`, AppImage, Windows installer, archives and npm packages separately, and the web UI would still show nothing.

*Rejected: the macOS About panel.* It exists on one platform and has no room for the text.

### A test ties the file to the fonts

A test lists `src/assets/fonts/*.woff2` and fails if a file is not named in `LICENCES.txt`. Adding a theme with a new font then cannot skip the licence.

*Rejected: generating the file from the fonts' name tables.* They do not contain the licence text.

### Update within the declared ranges

`cargo update`, and `bun audit fix` in both package roots. This keeps every major version, and the existing holds on `katex` and `notify`.

*Rejected: updating only the crates with advisories.* Tauri's own crates require each other at matching versions, so a partial update gives a combination nobody else runs.

*Rejected: `bun audit fix --latest`.* It would move `katex` to 0.18, which renames its CSS classes and silently breaks every formula.

### Two things move together with the lockfile

- **Root certificates:** `crates/openspec-app/Cargo.toml` pins `webpki-root-certs = "=1.0.9"` to match the `webpki-roots` version `ureq` locks. The update moves `webpki-roots` to 1.0.12, so the pin moves to the same version.
- **Tauri:** the trial moved the `tauri` crate from 2.11 to 2.13. The `@tauri-apps/*` npm packages and CLI move to the matching minor versions, because a Tauri build refuses a mismatch.

### Remaining advisories are accepted, with reasons

| Package | Advisory | Why it stays |
|---|---|---|
| `katex` 0.16 | Low: existing prototype pollution can bypass trust | `rehype-katex` and `mermaid` require 0.16. It needs another flaw to have polluted the prototype first. |
| `parse5` 7 | High: denial of service | Not shipped. Browser builds use the platform's own HTML parser, and a production bundle contains no `parse5` code. |
| `chrono` | Unmaintained | No vulnerability is reported. Replacing it is separate work. |
| `zbus_names`, `zvariant`, `zvariant_derive` 5 | Unmaintained | Used only on Linux, by Tauri plugins. They follow when Tauri does. |
| `zbus` 4.4, `zvariant` 4.2 and their helpers | Denial of service, unmaintained | Lockfile entries only: `cargo tree --target all` finds nothing that compiles them. |

`rustls` also deprecated its `ring` backend, for lacking post-quantum key exchange. That is not an advisory. SpecForge gets `ring` from `ureq`, which is pinned to a reviewed version, so it changes when that pin does. Only the tests name `ring` directly, in one helper.

The audits were repeated after the updates, with `bun audit` and `cargo audit`.

## Risks / Trade-offs

- **[Tauri's minor update changes window, tray or notification behaviour]** → Walk the native shell on macOS by hand, and keep the updates in their own commit so they can be reverted alone.
- **[No pull-request job compiles the Windows code]** → Run `cargo check` and `clippy` for `x86_64-pc-windows-msvc` locally before merging.
- **[The Linux build needs newer system libraries, as `glib` moves from 0.18 to 0.22]** → The Tauri smoke job builds on Linux. If its image lacks a library, hold that update and record why.
- **[The new tray library draws the macOS menu-bar icon at 22pt instead of 18pt]** → Pad the glyph inside its canvas, so it stays the size it was.
- **[On Windows, turning on launch at login from an elevated SpecForge now registers it for every user, and only an elevated run can turn it off]** → Accepted. The new `auto-launch` does this, the Tauri plugin offers no setting for it, and SpecForge does not normally run elevated.
- **[A diagram or formula renders differently]** → Compare the Storybook stories for Mermaid and maths before and after.
- **[A very large lockfile diff hides something]** → Review the list of added crates, not just the versions.

## Migration Plan

Two commits, licences first, then updates, so either can be reverted alone. Nothing migrates on users' machines.

**After merging, before `/release`.** These steps need `master`, because the `release-signing` environment accepts only `master` and `v*` tags. They are not tasks of this change:

1. Run the signing rehearsal on `master` and check its artifacts.
2. Download its disk image in a browser, install the app and open it as a new user would, on a Mac or account without a running SpecForge.
3. The owner renews the Apple Developer membership, which expires around 30 January 2027, and backs up the certificate and the API key.

## Open Questions

- Should 1.0.0 wait for the notices of the Rust crates and npm packages? This change does not assume so.
