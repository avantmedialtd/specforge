# local-release-install Specification

## Purpose

Defines the developer-only `bun run install:local` command (`scripts/install-local.ts`), which builds the shipped `master` in release mode on the maintainer\'s Mac, signs it with the team\'s Apple Development certificate, replaces `/Applications/SpecForge.app` with it and relaunches it, and its place in the "ship it" flow. Signing and publishing public downloads belongs to `release-pipeline`.

## Requirements

### Requirement: Local Release Install Command

The project SHALL provide a developer command, `bun run install:local`, that builds the desktop app in release mode on macOS, signs it, and installs it as `/Applications/SpecForge.app`. It SHALL leave the tracked files of the checkout unmodified. On any other platform it SHALL stop with a message and change nothing.

#### Scenario: Installing the current master

- **WHEN** the command runs in the main checkout on a clean `master` equal to `origin/master`
- **THEN** `/Applications/SpecForge.app` is a release build of that commit
- **AND** `git status` reports no change made by the command

#### Scenario: Previewing the plan

- **WHEN** the command runs with `--print`
- **THEN** it reports what it would build, stop, replace and relaunch
- **AND** it builds, stops and replaces nothing

#### Scenario: Building without installing

- **WHEN** the command runs with `--build-only` in any checkout
- **THEN** it builds, signs and verifies the app and reports where it is
- **AND** it stops no app and does not touch `/Applications`

### Requirement: Only Shipped Work Is Installed

The command SHALL refuse to install unless it runs in the main checkout, on the default branch, with no uncommitted change, at the commit `origin/master` names. A refusal SHALL name the condition that failed.

#### Scenario: Uncommitted work

- **WHEN** the main checkout has an uncommitted change
- **THEN** the command stops before building and says so

#### Scenario: Run from another worktree

- **WHEN** the command runs in a linked worktree without `--build-only`
- **THEN** it stops before building and names the main checkout

### Requirement: Stable Local Signature

The installed app SHALL be signed with the hardened runtime by an Apple Development certificate of team `9GZEWFDWZ3`, so that successive builds present one identity to macOS. The command SHALL NOT submit a local build for notarization, whatever credentials its environment holds. It SHALL stop when no valid certificate of that team is available, and SHALL warn when the one it uses expires within 30 days.

#### Scenario: Two successive builds

- **WHEN** two different commits are installed with the same certificate
- **THEN** both apps have the same designated requirement

#### Scenario: Certificate missing or expired

- **WHEN** the keychain holds no valid Apple Development certificate for the team
- **THEN** the command stops before building and says which certificate is needed

### Requirement: Replacement Is Verified And Reversible

The command SHALL verify the new app's signature, team, identifier and hardened runtime before it stops any running app, and SHALL verify it again in place. If replacing or verifying fails, the previous app SHALL be restored.

#### Scenario: The build does not verify

- **WHEN** the built app fails verification
- **THEN** the running app is not stopped and the installed app is unchanged

#### Scenario: The swap fails

- **WHEN** the new app cannot be put in place or does not verify there
- **THEN** the previous app is back at `/Applications/SpecForge.app`
- **AND** the command fails

### Requirement: Only The Replaced Apps Are Stopped

Before replacing the app, the command SHALL stop the installed app and the dev app run from the main checkout, identified by exact executable path. It SHALL ask each to quit, then terminate it if it does not, and SHALL NOT kill it forcibly. If an app does not stop, the command SHALL fail without replacing anything. It SHALL NOT stop an app run from any other worktree, and SHALL refuse to stop a process it is itself running under.

#### Scenario: Another worktree's dev app is running

- **WHEN** a dev app from another worktree is running during an install
- **THEN** it is still running afterwards

#### Scenario: The main checkout's dev app is running

- **WHEN** `tauri dev` is running from the main checkout during an install
- **THEN** its app, dev server and watcher have stopped before the app is replaced

### Requirement: Relaunch Matches An Ordinary Launch

When the command stopped an app, it SHALL start the installed app afterwards, with the environment of an app started from the Dock rather than the caller's. It SHALL report separately whether the app was installed, whether it is running, and, when the web UI is enabled, whether it answers. It SHALL mention a possible keychain dialog when it does not answer.

#### Scenario: An app was running

- **WHEN** the install replaces a running app
- **THEN** the new app is started without the caller's shell variables

#### Scenario: Nothing was running

- **WHEN** no app was running
- **THEN** the app is installed and not started

### Requirement: Unneeded Installs Are Skipped

The installed app SHALL carry the commit it was built from. The command SHALL skip the build when every path changed since that commit is known not to be part of the app, and SHALL build when that cannot be determined. `--force` SHALL build regardless.

#### Scenario: Only the website changed

- **WHEN** the commits since the installed one touch only `site/`
- **THEN** the command reports that the installed app is current and stops

#### Scenario: Unknown path changed

- **WHEN** a changed path is not known to be outside the app
- **THEN** the command builds and installs

### Requirement: Shipping Installs The Shipped Build

The project's agent guidance SHALL make this command a step of the "ship it" flow, after the work is merged and the main checkout is updated. A failed install SHALL be reported and SHALL NOT undo the merge.

#### Scenario: Work is shipped

- **WHEN** the maintainer says "ship it" and the work has merged
- **THEN** the agent runs the command from the main checkout and reports its outcome
