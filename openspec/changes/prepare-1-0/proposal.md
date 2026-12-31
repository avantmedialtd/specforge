# Prepare for 1.0: Font Licences and Dependency Updates

## Why

Signing is ready for 1.0.0, but a readiness check on 31 December 2026 found two gaps. SpecForge bundles ten font families whose licences (SIL OFL 1.1 and Apache 2.0) ask for their text to travel with the fonts, and it ships only a code comment naming them. Its locked dependencies also carry published security advisories, most of them fixed by updates within the version ranges already declared.

## What Changes

- **Font licences:** one text file holds every bundled font's copyright notice and full licence. The Settings view shows it in the Appearance group, so it reaches the desktop app and the web UI alike. The website publishes the notice for the Geist fonts it serves.
- **JavaScript packages:** update the app's and the website's locked packages. A trial cleared 16 of the app's 18 findings and all 16 of the website's without a major version change.
- **Rust crates:** update `Cargo.lock` within the declared ranges, and move the exact `webpki-root-certs` pin along with `webpki-roots`. The Tauri npm packages move with the Tauri crates.
- **What stays:** the few findings an update cannot clear are listed in `design.md`, each with the reason it is accepted.

```mermaid
flowchart LR
  F[Font licence text] --> S[Settings: Appearance]
  S --> D[Desktop app]
  S --> W[Web UI and npm]
  G[Geist notice] --> P[Website]
  U[Dependency updates] --> R[Signing rehearsal]
  D --> R
  W --> R
  R --> O[Open the notarized app by hand]
  O --> V[1.0.0]
```

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `visual-identity`: every bundled typeface ships with its copyright notice and licence text.
- `settings-view`: the Appearance group shows the font licences.
- `marketing-site`: the site publishes the licence of the fonts it serves.

## Impact

- **Fonts:** new `src/assets/fonts/LICENCES.txt` and a test beside it; `src/fonts.css` comment; `src/components/settings/AppearanceGroup.tsx`, its test, and `src/styles/base.css`.
- **Website:** new `site/public/licences/fonts.txt`, linked from the footer. Merging to `master` publishes it.
- **Dependencies:** `package.json`, `bun.lock`, `site/package.json`, `site/bun.lock`, `Cargo.lock`, `crates/openspec-app/Cargo.toml`.
- **Unchanged:** no IPC command, event or setting is added. `katex` stays on 0.16 and `notify` on 6. The terminal UI bundles no fonts. The fonts themselves, the release workflows and the signing scripts are not touched.
- **Not covered:** licence notices for the Rust crates and npm packages compiled into the downloads; see `design.md`.
