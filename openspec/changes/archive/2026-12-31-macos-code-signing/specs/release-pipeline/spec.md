## ADDED Requirements

### Requirement: macOS Artifacts Signed From A Named Release

The repository SHALL name the first signed release in one committed constant, which may be unset. A release SHALL be a signed release when the constant is set and the release's version is not lower than it. For a signed release, the pipeline SHALL sign every macOS artifact it publishes with a Developer ID Application certificate. For any other release it SHALL use no signing credential.

#### Scenario: A signed release

- **WHEN** a tag at or after the named version triggers the pipeline
- **THEN** the app, the disk image, and each `specforge-tui` and `specforge-serve` binary published on the GitHub Release or npm carry a valid Developer ID signature with a secure timestamp
- **AND** every executable among them uses the hardened runtime

#### Scenario: Signing is not switched on

- **WHEN** the constant is unset
- **THEN** the pipeline publishes unsigned macOS artifacts and reads no signing secret

### Requirement: macOS Artifacts Notarized

For a signed release, the pipeline SHALL have Apple notarize the app, the disk image and the command-line binaries. It SHALL staple the tickets to the app and the disk image and SHALL validate both. Command-line binaries cannot carry a stapled ticket and SHALL be notarized without one.

#### Scenario: Notarization is rejected

- **WHEN** Apple does not accept a submission
- **THEN** the job fails, prints Apple's log, and nothing is published

#### Scenario: The ticket is missing after stapling

- **WHEN** the app or the disk image does not validate after stapling
- **THEN** the job fails and nothing is published

### Requirement: A Signed Release Never Falls Back To Unsigned

For a signed release, the pipeline SHALL check that every signing secret is present before any platform build starts. Any missing secret or failed signing step SHALL fail the release before the GitHub Release or any npm package is published.

#### Scenario: A secret is missing

- **WHEN** a signed release starts and a signing secret is not set
- **THEN** the pipeline fails before the platform builds and names the missing secret

### Requirement: Signing Credentials Are Kept From Build Code

Signing credentials SHALL be available only to jobs that do not install packages, compile code or run third-party actions.

#### Scenario: The macOS build job

- **WHEN** the job that compiles the macOS binaries runs
- **THEN** no signing secret is present in its environment

### Requirement: Signing Can Be Rehearsed

The repository SHALL provide a manually started workflow that builds, signs and notarizes the macOS artifacts through the same steps a release uses, and publishes nothing.

#### Scenario: Rehearsing with new credentials

- **WHEN** the rehearsal workflow is started
- **THEN** it succeeds only if every artifact is signed, notarized and validated
- **AND** it creates no GitHub Release and no npm publication

### Requirement: Windows And Linux Artifacts Unsigned

The pipeline SHALL produce Windows and Linux artifacts without code signing.

#### Scenario: No signing applied outside macOS

- **WHEN** the pipeline produces a Windows or Linux artifact
- **THEN** no signing tool is invoked against it

### Requirement: Release Notes State macOS Signing Status

The release notes SHALL state whether the release's macOS artifacts are signed and notarized. For an unsigned release they SHALL document clearing the quarantine flag for the `specforge-tui` and `specforge-serve` archives. For a signed release they SHALL say that those binaries are run from a terminal and that the first launch may need a network connection.

#### Scenario: Notes for an unsigned release

- **WHEN** notes are published for a release that is not signed
- **THEN** they document `xattr -dr com.apple.quarantine` for each macOS command-line archive

#### Scenario: Notes for a signed release

- **WHEN** notes are published for a signed release
- **THEN** they say the macOS artifacts are signed and notarized and ask for no quarantine step

## MODIFIED Requirements

### Requirement: Windows Portable Executable Emitted Alongside Installer

The pipeline SHALL produce a single-file portable Windows executable as a release asset, in addition to the NSIS setup `.exe`. The portable executable is the raw cross-compiled application binary (`specforge.exe`), not an installer: it requires no installation step and is a single file, not a folder. It SHALL be built from the same `cargo-xwin` cross-compile that produces the NSIS bundle — no separate build invocation or `tauri.conf.json` change is introduced to produce it.

#### Scenario: Portable executable appears on the release

- **WHEN** the pipeline completes successfully for a tag
- **THEN** the GitHub Release for that tag contains a portable Windows `.exe` in addition to the NSIS setup `.exe`

#### Scenario: Portable executable is a single self-contained file

- **WHEN** the portable Windows `.exe` is downloaded and run on a machine with the Edge WebView2 runtime present
- **THEN** the application launches directly with no installation step, from a single file with no accompanying folder of resources

#### Scenario: Portable executable filename is versioned and distinguishable from the installer

- **WHEN** the tag `v0.2.0` triggers the pipeline
- **THEN** the portable asset's filename includes both `0.2.0` and a `portable` marker (e.g. `SpecForge_0.2.0_x64-portable.exe`), so it is not confused with `SpecForge_0.2.0_x64-setup.exe`

#### Scenario: Portable executable is unsigned

- **WHEN** the pipeline produces the portable Windows `.exe`
- **THEN** no Authenticode signing step is applied to it, consistent with the *Windows And Linux Artifacts Unsigned* requirement

### Requirement: macOS Per-Architecture Serve Slices Retained

The macOS build job already compiles the `x86_64-apple-darwin` and `aarch64-apple-darwin` `specforge-serve` binaries separately before merging them into the universal binary. The pipeline SHALL retain both single-architecture binaries as job artifacts, so that downstream publication can consume them without recompiling. For a signed release, the retained binaries that reach npm SHALL be the signed ones. Retaining them SHALL NOT replace or alter the universal archive published as a release asset.

#### Scenario: Both darwin slices are available downstream

- **WHEN** the macOS build job completes, followed by the signing job for a signed release
- **THEN** the single-architecture `x86_64` and `arm64` `specforge-serve` binaries are both available to downstream jobs as artifacts

#### Scenario: Universal release asset is unchanged

- **WHEN** the pipeline completes successfully for a tag
- **THEN** the macOS `specforge-serve` release asset remains the universal archive, containing a binary with both architecture slices

#### Scenario: No additional macOS compilation is introduced

- **WHEN** the macOS job produces the retained slices
- **THEN** they are the binaries the job already built for the universal merge, with no additional compilation step

## REMOVED Requirements

### Requirement: Unsigned Artifacts

**Reason**: macOS artifacts are signed from a named release onwards.
**Migration**: *macOS Artifacts Signed From A Named Release* and *Windows And Linux Artifacts Unsigned*.

### Requirement: TUI Binaries Unsigned

**Reason**: The macOS binary is signed from a named release onwards.
**Migration**: *macOS Artifacts Signed From A Named Release* and *Windows And Linux Artifacts Unsigned*.

### Requirement: Serve Binaries Unsigned

**Reason**: The macOS binary is signed from a named release onwards.
**Migration**: *macOS Artifacts Signed From A Named Release* and *Windows And Linux Artifacts Unsigned*.

### Requirement: TUI macOS Gatekeeper Quarantine Documented

**Reason**: Only unsigned releases need the workaround.
**Migration**: *Release Notes State macOS Signing Status*.

### Requirement: Serve macOS Gatekeeper Quarantine Documented

**Reason**: Only unsigned releases need the workaround.
**Migration**: *Release Notes State macOS Signing Status*.
