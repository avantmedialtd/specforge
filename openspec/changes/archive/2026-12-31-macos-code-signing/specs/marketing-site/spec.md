## ADDED Requirements

### Requirement: Signing Copy Follows The Advertised Release

Every statement the site makes about macOS signing SHALL be derived from the advertised version and the constant that names the first signed release. The site SHALL NOT describe macOS downloads as signed while it advertises an unsigned release. Windows downloads SHALL be described as unsigned in either case.

#### Scenario: The advertised release is unsigned

- **WHEN** the advertised version is lower than the first signed release, or none is named
- **THEN** the site says macOS downloads are unsigned and documents the workarounds

#### Scenario: The advertised release is signed

- **WHEN** the advertised version is not lower than the first signed release
- **THEN** the site says macOS downloads are signed and notarized
- **AND** `/docs/troubleshooting` still documents the workarounds for earlier releases

## MODIFIED Requirements

### Requirement: Troubleshooting covers every unsigned-build path

`/docs/troubleshooting` SHALL cover each way an unsigned build is blocked: macOS Gatekeeper (System Settings ▸ Privacy & Security, or right-click ▸ Open before macOS 15), Windows SmartScreen (More info → Run anyway), WebView2 for the portable `.exe`, the Linux `.deb` and `.AppImage`, and `xattr -dr com.apple.quarantine` for the standalone terminal-UI and `specforge-serve` binaries. Once the advertised release is signed, the macOS paths SHALL be presented as applying to earlier releases.

#### Scenario: Each blocked path has a documented remedy

- **WHEN** `/docs/troubleshooting` renders
- **THEN** it SHALL document a remedy for each unsigned-build path above
