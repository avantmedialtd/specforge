## MODIFIED Requirements

### Requirement: Standalone Serve Binary Emitted For Each Platform

The pipeline SHALL produce a standalone `specforge-serve` command-line executable for macOS (universal), Linux (x64 and arm64), and Windows (x64) as release assets, in addition to the GUI bundles. Each serve binary SHALL be built with the plain Rust toolchain — `cargo` natively, a musl cross-compile for the Linux targets, `cargo-xwin` for the Windows cross-compile — NOT through Tauri bundling, and SHALL be built within the existing per-platform build job, reusing that job's runner, toolchain, and cache.

#### Scenario: Serve binary appears on the release for every platform

- **WHEN** the pipeline completes successfully for a tag
- **THEN** the GitHub Release for that tag contains a standalone `specforge-serve` asset for macOS, one for Linux `x64`, one for Linux `arm64`, and one for Windows, alongside the GUI bundles

#### Scenario: Serve binaries are built without Tauri bundling

- **WHEN** a build job produces its `specforge-serve` binary
- **THEN** the binary is produced by a direct `cargo`/`cargo-xwin` build of the `specforge-web` package's `specforge-serve` binary target, not by `tauri build` and not as a Tauri `externalBin` sidecar inside the GUI bundle

#### Scenario: No new runner is introduced for the serve binary

- **WHEN** the pipeline builds the serve binaries
- **THEN** each is built inside the platform's existing build job (the Linux, Windows, and macOS jobs that already produce the GUI bundles), with no additional job or runner added
- **AND** both Linux targets are cross-compiled inside the existing Linux job rather than on a separate runner

#### Scenario: macOS serve binary is universal

- **WHEN** the macOS build job produces its `specforge-serve` binary
- **THEN** the binary, inspected with `lipo -info`, contains both `arm64` and `x86_64` architectures

#### Scenario: Windows serve binary is cross-compiled on a Linux runner

- **WHEN** the pipeline produces the Windows `specforge-serve.exe`
- **THEN** it is cross-compiled on a runner labelled `ubuntu-latest` via `cargo-xwin` targeting `x86_64-pc-windows-msvc`, not on a `windows-latest` runner

### Requirement: Serve Binaries Packaged As Compressed Archives

Each standalone `specforge-serve` binary SHALL be distributed as a compressed archive — `.tar.gz` for macOS and Linux, `.zip` for Windows — rather than as a raw binary, so the executable permission bit is preserved on extraction. Each archive SHALL contain the single `specforge-serve` executable. The upload of each archive SHALL fail the build job if the archive is absent (i.e. retain `if-no-files-found: error`), so a missing serve artifact blocks release publication rather than shipping silently.

#### Scenario: Unix archives are tarballs, Windows is a zip

- **WHEN** the pipeline completes successfully for a tag
- **THEN** the macOS and Linux `specforge-serve` assets are `.tar.gz` archives and the Windows `specforge-serve` asset is a `.zip` archive

#### Scenario: Extracted unix binary keeps its executable bit

- **WHEN** the macOS or Linux `.tar.gz` is extracted on a unix machine
- **THEN** the contained `specforge-serve` is executable directly (its mode bit is set) without a manual `chmod +x`

#### Scenario: Archive filename is versioned and identifies platform and arch

- **WHEN** the tag `v0.2.0` triggers the pipeline
- **THEN** each serve archive's filename includes `0.2.0`, the `specforge-serve` name, and a platform/arch marker (e.g. `specforge-serve_0.2.0_macos-universal.tar.gz`, `specforge-serve_0.2.0_linux-x64.tar.gz`, `specforge-serve_0.2.0_linux-arm64.tar.gz`, `specforge-serve_0.2.0_windows-x64.zip`), so it is distinguishable from the GUI bundles and from the other platforms and architectures

#### Scenario: Missing serve archive blocks the release

- **WHEN** a build job's serve build or packaging produces no archive
- **THEN** that job's upload step fails (`if-no-files-found: error`) and, because the publish job depends on all build jobs, no GitHub Release is published for the tag

### Requirement: macOS Artifacts Signed From A Named Release

The repository SHALL name the first signed release in one committed constant, which may be unset. A release SHALL be a signed release when the constant is set and the release's version is not lower than it. For a signed release, the pipeline SHALL sign every macOS artifact it publishes with a Developer ID Application certificate. For any other release it SHALL use no signing credential.

#### Scenario: A signed release

- **WHEN** a tag at or after the named version triggers the pipeline
- **THEN** the app, the disk image, and each `specforge-serve` binary published on the GitHub Release or npm carry a valid Developer ID signature with a secure timestamp
- **AND** every executable among them uses the hardened runtime

#### Scenario: Signing is not switched on

- **WHEN** the constant is unset
- **THEN** the pipeline publishes unsigned macOS artifacts and reads no signing secret

### Requirement: Release Notes State macOS Signing Status

The release notes SHALL state whether the release's macOS artifacts are signed and notarized. For an unsigned release they SHALL document clearing the quarantine flag for the `specforge-serve` archive. For a signed release they SHALL say that that binary is run from a terminal and that the first launch may need a network connection.

#### Scenario: Notes for an unsigned release

- **WHEN** notes are published for a release that is not signed
- **THEN** they document `xattr -dr com.apple.quarantine` for each macOS command-line archive

#### Scenario: Notes for a signed release

- **WHEN** notes are published for a signed release
- **THEN** they say the macOS artifacts are signed and notarized and ask for no quarantine step

## REMOVED Requirements

### Requirement: Standalone TUI Binary Emitted For Each Platform

**Reason**: The terminal UI is no longer built or published.

**Migration**: Archives attached to earlier releases stay downloadable.

### Requirement: TUI Binaries Packaged As Compressed Archives

**Reason**: The terminal UI is no longer built or published.

**Migration**: None. The serve archives keep their own packaging requirement.

### Requirement: TUI Binary Version Matches Tag

**Reason**: The terminal UI is no longer built or published.

**Migration**: None. The serve binary keeps its own version requirement.
