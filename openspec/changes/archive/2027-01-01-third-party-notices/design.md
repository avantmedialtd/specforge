# Design

## Context

The downloads are a desktop app per platform, `specforge-serve` and `specforge-tui`. The app and the server share one frontend bundle; all three share `openspec-app`. The released 0.30.1 AppImage already carries the copyright files of the Ubuntu libraries it bundles, under `usr/share/doc`.

## Goals / Non-Goals

**Goals:** every download carries its notices, readable offline; a dependency change cannot make them wrong silently.

**Non-Goals:** an exact list per download, a software bill of materials, or legal advice. The build's own tools do not ship and are not listed.

## Decisions

1. **Generated and committed, not built.** Builds need no extra step, the text is reviewed in the pull request that changes it, and CI compares it with the lock files. `cargo-about` was considered: it covers crates only, so npm and the embedded code would still need this script.
2. **One file for every download.** It names some code a given download does not contain, and says so. Six lists would be exact and harder to keep right.
3. **Shipped means the normal dependency tree** for the release targets, and everything reachable from `dependencies`. A test holds that production source imports only those packages, so a bundled `devDependency` cannot escape the list. Build scripts and procedural macros run during the build and are left out; cargo resolves their dependencies for the building machine, so listing them also made the file differ between macOS and Linux.
4. **MIT is chosen where offered**, so the Apache text is left out for such a package when it has an MIT file.
5. **Native code is reviewed by hand.** `libdbus-sys` is labelled MIT and compiles in dbus, which is AFL-2.1 or GPL. SpecForge uses it under AFL-2.1. The same review found the WebView2 loader. A new crate with native code fails the check until someone says what it is.
6. **Notices are read from three places**: licence files in any folder of a package, the headers of its source files, and the packages other npm packages copy into their own files. A review before merging found all three missing: Mermaid carries a dozen packages it does not declare, ring and regex-syntax keep licences in subfolders, and some BSD and MIT notices stand only in a source header. Copied packages are found by the paths bundlers leave in comments and source maps, so a minified copy without either would be missed. Every other copyright line in shipped source is listed at the end of the file, which a second review asked for. Code ported from elsewhere under a credit that states no copyright has to be found by reading; that review found it in cytoscape, muda, resvg, roxmltree, tauri and zmij.
7. **MPL-2.0 is accepted.** It covers its own files only; the notices link to their source, which SpecForge does not modify.
8. **An About group**, on both hosts. Code licences do not belong under Appearance, and people look for them under About.

## Risks / Trade-offs

- A Dependabot-style bump fails CI until the file is regenerated → the failure prints the command.
- The standard library's notice is a snapshot, written from the toolchain's own copyright file → it changes rarely; review it on a major toolchain change.
- The AppImage's own runtime and the Windows installer's stub are added by their packaging tools and are not listed.
