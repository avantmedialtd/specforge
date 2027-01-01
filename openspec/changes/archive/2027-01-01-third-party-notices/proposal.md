# Third-Party Notices in Every Download

## Why

SpecForge compiles in about 410 Rust crates and 250 npm packages. Nearly all of their licences ask for the copyright notice to travel with each copy, and no download carries them. This is the last licence gap found while preparing 1.0.0; the fonts were settled in `prepare-1-0`.

## What Changes

- **One notices file:** a script gathers the licence text of every crate and npm package that ships, plus code no package list names: the Rust standard library, musl, dbus, packages copied into other packages, the Lucide icons and Microsoft's WebView2 loader. The file is committed.
- **Settings:** a new **About** group holds two rows, *Third-party licences* and *Font licences*. The font row moves there from Appearance. Its text now names the KaTeX mathematics fonts too, which `prepare-1-0` missed.
- **Command line:** `specforge-serve --licences` and `specforge-tui --licences` print the notices.
- **CI:** the lint job fails when the file is out of date, when a dependency brings a licence nobody has accepted, when a package publishes no licence text, or when a crate carries native code nobody has looked at.

```mermaid
flowchart LR
  L[Cargo.lock and bun.lock] --> G[bun run licences]
  T[Texts copied from upstream] --> G
  G --> N[THIRD-PARTY.txt]
  N --> S[Settings: About]
  N --> F[--licences]
  L --> K{CI check}
  N --> K
```

## Capabilities

### New Capabilities

_None._

### Modified Capabilities

- `product-identity`: every download carries the notices of the code it contains.
- `settings-view`: a seventh group, About, shows the licences.

## Impact

- New: `scripts/third-party-notices.ts` with its supplied texts, `src/assets/licences/THIRD-PARTY.txt`, `src/components/settings/AboutGroup.tsx`, `openspec-app`'s `notices` module.
- Each binary grows by about 0.6 MB; the web UI fetches the text only when asked.
- After a dependency change, run `bun run licences` and commit the result.
- The website's settings guide names the new group, so merging publishes the site.
