## ADDED Requirements

### Requirement: Third-Party Notices Ship With Every Download

Every SpecForge download SHALL contain the licence notices of the third-party software compiled into it: each Rust crate and npm package it ships, and code that arrives inside another package or the toolchain. For each, the notices SHALL give its name, its licence, a link to its source and the licence text. They MAY name software that a particular download does not contain, and SHALL say so.

#### Scenario: Finding the notice of a package

- **WHEN** the user reads the notices of any download
- **THEN** they find each package compiled into it, with its licence, a link to its source and the licence text

#### Scenario: Reading them in a graphical frontend

- **WHEN** the user opens Settings in the desktop app or the browser skin
- **THEN** the notices are available there (see the *The About Group Shows the Licences* requirement in the `settings-view` capability)

### Requirement: Command-Line Binaries Print the Notices

`specforge-serve` and `specforge-tui` SHALL print the notices to standard output and exit successfully when run with `--licences`, without reading or writing any SpecForge configuration.

#### Scenario: Printing the notices

- **WHEN** the user runs `specforge-serve --licences` or `specforge-tui --licences`
- **THEN** the notices are printed and the process exits with status 0
- **AND** no server starts, no terminal interface opens and no configuration is touched

#### Scenario: Reading only the start

- **WHEN** the output of `--licences` is piped to a program that stops reading early
- **THEN** the process exits without an error message

### Requirement: Third-Party Notices Match the Dependencies

Continuous integration SHALL fail when the committed notices differ from what the locked dependencies call for. It SHALL also fail when a shipped package has a licence that has not been accepted, publishes no licence text and has none supplied, contains native code whose origin has not been recorded, or contains a copy of an npm package that has not been listed.

#### Scenario: A dependency is updated without its notices

- **WHEN** a pull request changes a shipped dependency's version and not the notices
- **THEN** the check fails and names the command that updates them

#### Scenario: A new licence arrives

- **WHEN** a pull request adds a dependency under a licence that has not been accepted
- **THEN** the check fails and names the package and its licence

#### Scenario: A package carries a copy of another

- **WHEN** an npm package that ships contains a copy of a package the notices do not list
- **THEN** the check fails and names the copied package
