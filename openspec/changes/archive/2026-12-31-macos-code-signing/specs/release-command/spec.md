## ADDED Requirements

### Requirement: Notes Footer Documents Downloads And Signing Status

The synthesized notes SHALL include a Downloads footer documenting the macOS, Windows, and Linux artifacts, the npm channel for the standalone web server, and their install caveats. The footer SHALL state the macOS signing status of the release being cut, decided from the constant that names the first signed release. The notes SHALL include a Full-Changelog link.

#### Scenario: Unsigned macOS release

- **WHEN** the command synthesizes notes for a release that will not be signed
- **THEN** the footer documents opening the app through System Settings ▸ Privacy & Security, or right-click ▸ Open before macOS 15
- **AND** it documents clearing the quarantine attribute for the command-line archives

#### Scenario: Signed macOS release

- **WHEN** the command synthesizes notes for a release that will be signed
- **THEN** the footer says the macOS downloads are signed and notarized and documents no workaround

#### Scenario: Windows WebView2 prerequisite is documented

- **WHEN** the command synthesizes a release's notes
- **THEN** the footer states that the portable Windows build requires the system WebView2 runtime and that the installer is the alternative

#### Scenario: npm channel is documented for the web server

- **WHEN** the command synthesizes a release's notes
- **THEN** the footer documents installing the standalone web server from npm and names the published package

#### Scenario: npm install is stated to need no quarantine step

- **WHEN** the footer documents the npm channel
- **THEN** it states that an npm install needs no quarantine-clearing step

#### Scenario: Full-Changelog link is generated

- **WHEN** the command synthesizes notes for a release following a previous tag
- **THEN** the notes include a compare link from the previous tag to the new tag

## REMOVED Requirements

### Requirement: Notes Footer Documents Downloads And Caveats

**Reason**: It required the footer to call every macOS build unsigned.
**Migration**: *Notes Footer Documents Downloads And Signing Status*.
