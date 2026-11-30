## ADDED Requirements

### Requirement: The Layout Group Holds the Reading Width and Commit History

The Layout group SHALL present exactly two settings, together:

- the reading width with its sample (see the *Reading Width Is a Selectable Preference* requirement in the `document-width` capability);
- the Commit history switch (see the *Commit History Can Be Turned Off* requirement in the `commit-graph` capability), which alone decides whether the rail exists (see the *Rail Exists Only While Commit History Is On* requirement in the `spec-browser` capability).

The Layout group SHALL offer no choice of where pull requests appear, for either provider, whether its integration is on or off. Pull requests are rows of the workspace tree (see the *Pull-Request Rows in the Workspace Tree* requirement in the `spec-browser` capability), and nothing about where they appear is a setting. Nothing SHALL stand in for the panel-position choices an earlier version offered: no note, no disabled control and no link. Turning a pull-request integration on or off SHALL NOT change what the Layout group shows.

#### Scenario: The layout settings are presented together

- **WHEN** the user opens the Layout group
- **THEN** the reading width with its sample and the Commit history switch are shown in that group
- **AND** no other setting is shown there

#### Scenario: No panel position is offered

- **WHEN** the BitBucket and GitHub pull-request integrations are both on and the user opens the Layout group
- **THEN** no panel-position choice is shown, and nothing stands in for one
- **AND** no panel-position choice is shown in the Integrations group either

#### Scenario: Integrations do not change the Layout group

- **WHEN** the user turns the GitHub pull-request integration off and on again
- **THEN** the Layout group shows the same two settings throughout

### Requirement: Opt-In Integration Cards Collapse While Off

Each opt-in integration in the Integrations group SHALL render as a card whose content depends on whether it is on and on the current host. The integrations are GitHub pull requests, BitBucket pull requests, Claude usage and ChatGPT usage.

While an integration is off, its card SHALL present only:

- its name;
- a description stating what turning it on reads and where it sends requests;
- its switch; and
- in native Settings only, a non-secret stored-credential state and clear action when one exists. An active environment credential SHALL NOT hide an underlying secure or legacy entry from this stored state, and clearing that entry SHALL NOT claim to clear the environment.

It SHALL NOT present credential fields or setup instructions while off. Clearing a stored provider credential in native Settings SHALL NOT turn the integration on. The browser skin SHALL present no credential state or clear action.

While a provider integration is on, its native card SHALL additionally present:

- empty credential fields with their explicit save action;
- the non-secret active source (`environment`, `secure`, `legacy` or `none`) and stored source (`secure`, `legacy` or `none`);
- the setup and review-scope instructions its capability requires (see the *Credentials Are Stored Write-Only* requirement in the `bitbucket-pull-requests` capability and the *The GitHub Token Is Stored Write-Only* requirement in the `github-pull-requests` capability); and
- for a legacy source, an explicit prompt to re-save securely before review actions become available.

The native setup instructions SHALL be expanded while no credential is available. Once a secure or environment credential is available, they SHALL be collapsed and remain available on request. The browser card SHALL instead omit all credential controls and SHALL state that credentials are managed in the desktop app when no active credential can power the integration.

A pull-request integration's card SHALL state no placement and SHALL offer no way to the Layout group, whether the integration is on or off: its pull requests are rows of the workspace tree (see the *Pull-Request Rows in the Workspace Tree* requirement in the `spec-browser` capability), and nothing about where they appear is a setting.

The Claude and ChatGPT usage opt-ins take no credential in Settings. Their cards SHALL present only their name, description and switch, whether on or off.

#### Scenario: An integration that is off is a single row

- **WHEN** the GitHub pull-request integration is off and no token is stored
- **THEN** its card shows its name, its description and its switch
- **AND** no token field or setup instructions are shown

#### Scenario: Turning an integration on reveals its credentials

- **WHEN** the user turns the BitBucket pull-request integration on in native Settings while no credential is available
- **THEN** its card shows empty username and token fields with a save action
- **AND** the setup instructions are shown expanded

#### Scenario: Turning an integration on in the browser reveals no credential control

- **WHEN** the user turns the BitBucket pull-request integration on in the browser skin
- **THEN** its card shows no username field, token field, save action or clear action
- **AND** it states that credentials are managed in the desktop app when one is needed

#### Scenario: Instructions fold away once a credential is stored

- **WHEN** the GitHub pull-request integration is on in native Settings and a secure token is stored
- **THEN** its setup instructions are collapsed
- **AND** the user can expand them

#### Scenario: A stored token can be removed while off

- **WHEN** the GitHub pull-request integration is off in native Settings and a secure or legacy token is stored
- **THEN** its card states the non-secret storage source and offers to remove it
- **AND** removing it clears stored secure and legacy values without turning the integration on

#### Scenario: Environment and stored sources are shown separately

- **WHEN** an environment credential is active while a secure or legacy credential is also stored
- **THEN** native Settings identifies the environment as active and the stored source separately
- **AND** its clear action removes only the stored credential and leaves the environment source active

#### Scenario: A legacy credential asks to be re-saved

- **WHEN** an enabled native provider card reports a legacy credential source
- **THEN** it explains that reads continue but reviews require an explicit secure re-save
- **AND** it does not display the legacy value

#### Scenario: An enabled pull-request card states no placement

- **WHEN** the GitHub pull-request integration is on
- **THEN** its card names no slot and no position
- **AND** it offers no way to the Layout group

## MODIFIED Requirements

### Requirement: Settings Are Organised Into Groups

The Settings view of the desktop application and of the browser skin SHALL present its settings in six groups, offered in this order: **Workspaces**, **Appearance**, **Layout**, **Integrations**, **Identity** and **Desktop app**. It SHALL show exactly one group at a time, under a heading naming that group, and SHALL NOT present settings from several groups as one continuous column.

Each setting SHALL belong to exactly one group:

| Group | Settings |
|---|---|
| Workspaces | the registered-workspaces list with its per-workspace controls, the add-workspace control, and, where offered, the WSL poll interval |
| Appearance | the theme, the scheme, and their sample (see the *The Appearance Group Offers Theme and Scheme* requirement) |
| Layout | the reading width with its sample, and the Commit history switch |
| Integrations | the GitHub and BitBucket pull-request features, their desktop-only credential editors, the two automatic PR loading preferences (see the *Pull-Request Loading Preferences* requirement in the `pr-content-loading` capability), the review skip patterns (see the *Review Skip Patterns* requirement in the `pull-request-viewer` capability), and the Claude and ChatGPT usage-quota opt-ins |
| Identity | the display name, the identities folded onto the developer, and the detected git identities |
| Desktop app | launch at login, notifications, and the embedded web server with its Tailscale options |

While either PR provider is enabled, Integrations SHALL show **Automatically show images** and **Automatically load large diffs** after the provider cards and before “Skip in review”. The image row SHALL explain that it covers changed-file comparisons and supported images in descriptions/comments; that embedded-image hosts can observe read timing and the IP of the machine running SpecForge; that embedded-image requests carry no credentials while changed-file previews use the configured provider API; and that protected/unsupported embedded images remain links. The large-diff row SHALL explain near-viewport withheld-file loading, possible provider API requests and unchanged preview/rate limits. Both rows SHALL use the existing switch, immediate persistence and row-local failure behaviour. With both providers off, their rows SHALL be omitted without clearing their saved choices.

The Workspaces group SHALL be the default group. A host-inapplicable control within a group SHALL be omitted under *Groups With Nothing to Offer Are Omitted*; provider credential editors therefore remain in Integrations on desktop and appear in no browser group. The Appearance group and both PR loading preferences SHALL apply in both hosts.

The terminal frontend's Settings screen is not this view. It is specified by the *Terminal Settings Screen* requirement in the `terminal-ui` capability and is unaffected by this capability.

#### Scenario: Settings shows one group at a time

- **WHEN** the user opens the Settings view
- **THEN** exactly one group is shown, under a heading naming it
- **AND** no setting belonging to another group is rendered

#### Scenario: Each setting appears in exactly one group

- **WHEN** the user visits every group of the Settings view on the desktop in turn
- **THEN** each setting is presented in the group the table above assigns it
- **AND** in no other group

#### Scenario: Groups are offered in a fixed order

- **WHEN** the group navigation renders in the desktop application
- **THEN** it offers Workspaces, Appearance, Layout, Integrations, Identity and Desktop app, in that order

#### Scenario: The review skip patterns sit with the pull-request integrations

- **WHEN** the GitHub pull-request integration is on and the user opens the Integrations group
- **THEN** the "Skip in review" row is shown after the pull-request cards and loading preferences
- **AND** it is shown in no other group

#### Scenario: Credential editors stay in the same group but only on desktop

- **WHEN** the Integrations group is compared between native desktop and browser skin
- **THEN** provider credential editors occur only in the native Integrations group
- **AND** they are not moved to another browser group

#### Scenario: Appearance is offered in the browser skin

- **WHEN** the group navigation renders in the browser skin
- **THEN** it offers the Appearance group
- **AND** the theme and scheme controls in it are operable

#### Scenario: Loading switches sit together on both rich hosts

- **WHEN** either PR provider is enabled and Integrations is opened on desktop or browser
- **THEN** both loading switches appear after the provider cards and before review skip patterns
- **AND** no new Settings group or per-provider duplicate is offered

#### Scenario: Image loading discloses its external request

- **WHEN** the image preference is presented in a served browser client
- **THEN** its description identifies embedded-host timing/IP exposure and credentialless requests
- **AND** it makes clear that the IP belongs to the machine running SpecForge rather than necessarily the browser device

#### Scenario: Hidden controls retain saved preferences

- **WHEN** both providers are disabled after a loading preference was enabled
- **THEN** the loading rows disappear without clearing that preference
- **AND** re-enabling either provider shows its stored choice

### Requirement: Settings Rows

Every setting SHALL render as a **settings row**, except the registered-workspace rows, which keep the list-row grammar they share with the tree (see the *Uniform Row Grammar Across List Surfaces* requirement in the `visual-identity` capability). A settings row SHALL place the setting's title, and where the setting needs one a short description, at its leading edge, and the setting's control at its trailing edge. When the row is too narrow to hold both side by side, the control SHALL move below the text, and neither SHALL be truncated.

Every on/off setting SHALL be operated by the settings switch (see the *Settings Switch Control* requirement in the `visual-identity` capability), and this includes each registered-workspace row's enable toggle. No on/off setting SHALL render as a bare checkbox followed by a label. In a settings row, the title SHALL be the accessible name of its control, and activating the title SHALL flip an on/off setting just as activating its switch does. A registered-workspace row has no such title: its switch SHALL keep an accessible name that names the workspace and, where one applies, its shared scope (see the *Settings View* requirement in the `workspace-registry` capability). A choice among a fixed set of values, such as the reading width or the scheme, SHALL render as a row of mutually exclusive options exposed as a radio group.

The shown group's content SHALL be bounded to a readable width: on a Settings view wider than the bound, the content SHALL occupy at most $$720$$ CSS pixels of the view's inline size, and rows and their descriptions SHALL NOT stretch beyond it.

#### Scenario: An on/off setting renders as a switch row

- **WHEN** the Desktop app group renders the notifications setting
- **THEN** its row shows the title and a description at the leading edge and a settings switch at the trailing edge
- **AND** activating the title flips the switch

#### Scenario: A narrow row stacks its control below the text

- **WHEN** a settings row is rendered narrower than its text and its control need side by side
- **THEN** the control renders below the text
- **AND** neither the title nor the control is truncated

#### Scenario: Content stays readable on a wide view

- **WHEN** the Settings view is 1600 CSS pixels wide
- **THEN** the shown group's content occupies at most 720 CSS pixels of it

#### Scenario: The workspace enable toggle is the same switch

- **WHEN** a registered-workspace row is rendered in the Workspaces group
- **THEN** its enable toggle is a settings switch

### Requirement: The Settings File Is Saved Atomically and in Order

Every write of the settings file SHALL be atomic. The new contents SHALL be written to a uniquely named temporary file in the settings file's directory, flushed to disk, and renamed over the settings file, so that a crash, a failed write or a concurrent writer can never leave a truncated or partly written settings file. A write that fails SHALL leave the previous settings file intact and SHALL leave no temporary file behind. The failure SHALL be returned to the caller and reported as the *Settings Persist by One Rule* requirement describes. It SHALL NOT be swallowed.

Except when the instance's startup load already forbids every save under *A Damaged Settings File Is Never Overwritten by Defaults*, every settings mutation SHALL take a process-local write lock and an inter-process sidecar lock, then re-read the current parseable settings file, or use defaults when the file is absent. It SHALL apply only the requested mutation to that fresh state, atomically replace the file, and only then publish the resulting state in memory. This order SHALL preserve unrelated changes made by another instance rather than serialising an older whole-file snapshot over them. If a present file cannot be read or parsed, the mutation SHALL fail without overwriting or moving it. Within one running instance, saves SHALL still reach the file in the order their changes were made. Reading the current in-memory settings SHALL NOT wait for a save's file I/O to finish.

A provider credential save, replacement or clear SHALL hold that same inter-process lock across its staged secure-store work, fresh settings read, settings activation/removal and rollback or cleanup. It SHALL durably identify the active secure entry and any in-progress transaction using non-secret metadata. Before a later settings mutation or durable provider-credential resolution proceeds, it SHALL recover interrupted transaction state under the same lock: an entry staged before the settings commit remains ineligible and is rolled back, while a committed replacement or clear remains authoritative and cleanup of a retired entry is completed or retained for retry. Recovery metadata SHALL contain no credential. Consequently, a stale desktop or standalone-server instance SHALL NOT resurrect a removed legacy plaintext credential or erase secure-source or recovery metadata when it later writes an unrelated setting.

#### Scenario: A failed save leaves the previous file intact

- **WHEN** a settings file holding configured GitHub credential state exists
- **AND** a later save fails before the rename completes
- **THEN** the settings file still holds its previous contents
- **AND** no temporary file is left beside it
- **AND** the control that triggered the save reports the failure

#### Scenario: Concurrent changes both reach disk

- **WHEN** two settings are changed concurrently in the same instance
- **THEN** after both changes return, the settings file on disk holds both new values
- **AND** the settings file equals the settings the instance holds in memory

#### Scenario: Separate instances preserve unrelated changes

- **WHEN** one instance saves a credential securely and removes its legacy plaintext while an older instance later changes the reading width
- **THEN** the older instance re-reads the saved credential metadata and missing plaintext under the inter-process lock before applying the width
- **AND** the resulting file contains both changes and no resurrected plaintext credential

#### Scenario: An interrupted credential stage grants no authority

- **WHEN** a process exits after staging a replacement credential but before the settings commit activates it
- **THEN** the next durable credential resolution recovers the transaction under the inter-process lock
- **AND** the staged credential is never returned as active or accepted for a review write

#### Scenario: A committed credential change survives interrupted cleanup

- **WHEN** settings commits a credential replacement or clear and the process exits before its retired secure entry is removed
- **THEN** recovery preserves the committed active or cleared state
- **AND** it completes the retired-entry cleanup or retains non-secret cleanup state for a later retry without making the retired entry eligible

#### Scenario: A newly damaged file is not overwritten

- **WHEN** an instance loaded valid settings but finds the settings file unreadable or unparsable after acquiring the inter-process lock for a later mutation
- **THEN** that mutation fails and leaves the file untouched
- **AND** the failure is reported on the control that requested it

#### Scenario: Reading settings does not wait on a save

- **WHEN** a settings save is in progress
- **THEN** a read of the current in-memory settings returns without waiting for the save's file I/O

### Requirement: A Damaged Settings File Is Never Overwritten by Defaults

Loading the settings file SHALL NOT write to disk except as described here. The outcome SHALL depend on what loading finds:

- **The file is missing.** The settings SHALL load as the defaults, and no file SHALL be created until a setting is changed.
- **The file was read but does not parse as a settings document.** Examples are invalid JSON, an empty file, or a whole-document type mismatch. The file SHALL be moved aside to the first free `settings.json.corrupt-<n>` sibling before anything else happens, so its contents stay recoverable. The condition SHALL be logged, naming the backup path, and the settings SHALL load as the defaults. Later saves, including the first-run identity seed during startup, SHALL write a new settings file and SHALL NOT touch the backup.
- **The file exists but cannot be read.** Examples are a permission error or an I/O error. The file SHALL be left in place, untouched. The condition SHALL be logged, and the settings SHALL load as the defaults for the session. Every save in that session SHALL fail without writing to the settings path, and each failure SHALL be reported on the control the user operated, as the *Settings Persist by One Rule* requirement describes.
- **Moving the damaged file aside fails.** The store SHALL then be treated as unreadable, as in the previous case, so that no save can overwrite the damaged file.

Field-level tolerance SHALL be unchanged. A settings file that a version predating a setting wrote, or one that carries a value this version does not recognise for a field that tolerates unknown values, SHALL load without being moved aside. An example is an unrecognised reading width. A key this version no longer reads SHALL be tolerated in the same way. A `panelPosition` stored under `bitbucket` or `github` by a version that had pull-request panels SHALL be ignored on load, whatever its value, SHALL NOT fail or alter the load of any other setting, and SHALL be absent from the settings file after the next settings write. Loading alone SHALL NOT rewrite the file to remove it.

#### Scenario: A missing settings file creates nothing

- **WHEN** the application starts and no settings file exists
- **THEN** the settings are the defaults
- **AND** loading creates no settings file

#### Scenario: A settings file that fails to parse is moved aside before startup saves

- **WHEN** the application starts with a settings file that is truncated JSON
- **AND** a registered workspace has a detectable git identity, so the first-run identity seed saves the settings
- **THEN** the truncated file is preserved byte for byte as `settings.json.corrupt-0`
- **AND** a new settings file holding the seeded identity is written
- **AND** the condition is logged with the backup path

#### Scenario: An existing backup is not overwritten

- **WHEN** `settings.json.corrupt-0` already exists
- **AND** the application starts with a settings file that fails to parse
- **THEN** the damaged file is moved to `settings.json.corrupt-1`
- **AND** `settings.json.corrupt-0` is unchanged

#### Scenario: An unreadable settings file is never saved over

- **WHEN** the application starts and the settings file exists but reading it fails with an error other than not-found
- **THEN** the settings for the session are the defaults
- **AND** the file is neither moved nor modified
- **AND** turning on a settings switch reports a failed write on that switch
- **AND** the file at the settings path is still unchanged

#### Scenario: A tolerated unknown value does not move the file aside

- **WHEN** the application starts with a settings file whose `bitbucket` and `github` blocks each carry a `panelPosition` written by an earlier version
- **THEN** the file loads with every other setting as stored, and the stored positions have no effect
- **AND** no `.corrupt-<n>` backup is created
- **AND** loading does not rewrite the file

#### Scenario: A stored panel position is dropped on the next write

- **WHEN** a settings file carrying `bitbucket.panelPosition` and `github.panelPosition` has been loaded, and the user then changes any setting
- **THEN** the settings file written holds the changed setting and every other stored setting
- **AND** it holds no `panelPosition` under `bitbucket` or `github`

### Requirement: Provider Credential Editing Is Desktop-Only

GitHub and BitBucket credential fields, active/stored source state, save actions, clear actions and legacy re-save prompts SHALL render only in the native desktop Settings view. The browser skin SHALL keep the integrations' enabled switches and descriptions, but SHALL render no credential value, source state, field or mutation control. It SHALL state that provider credentials are managed in the desktop app when guidance is needed. The terminal frontend SHALL retain only its existing provider enabled toggles and SHALL expose no credential source, field, save or clear operation.

This host boundary SHALL apply whether the active credential comes from the environment, the operating-system credential store or legacy plaintext settings. Hiding the controls SHALL be backed by absent web-dispatch operations and native-only API guards (see the *Command Transport Mirrors the In-Process Command Surface* requirement in the `web-ui` capability), not by CSS alone.

#### Scenario: Browser integrations have no credential editor

- **WHEN** the Integrations group renders in the browser skin with GitHub enabled
- **THEN** it shows the enabled switch and applicable non-secret integration information
- **AND** it shows no token field, save action, clear action or legacy re-save control

#### Scenario: Native Settings can replace a legacy credential

- **WHEN** native Settings reports that a GitHub or BitBucket credential comes from legacy plaintext settings
- **THEN** it offers an explicit re-save path to the operating-system credential store
- **AND** it never fills the credential field with the old secret

#### Scenario: Hiding a control is not the boundary

- **WHEN** browser code attempts to call a provider credential setter directly
- **THEN** the frontend refuses the native-only call and the web server has no matching dispatch operation

#### Scenario: Terminal settings cannot edit a credential

- **WHEN** the terminal Settings screen shows the GitHub and BitBucket integrations
- **THEN** it offers their enabled toggles but no credential value, source, field, save action or clear action

## REMOVED Requirements

### Requirement: The Layout Group Gathers the Side Panes' Occupants

**Reason**: The pull-request panels are removed, so there is no panel position to choose, to hide for an off provider, to reflect from another window or to keep while a provider is off.

**Migration**: Replaced by *The Layout Group Holds the Reading Width and Commit History*. A stored `panelPosition` is ignored on load and dropped on the next settings write (see *A Damaged Settings File Is Never Overwritten by Defaults*).

### Requirement: Opt-In Integrations Collapse While Off

**Reason**: An enabled pull-request card no longer names a slot or leads to the Layout group, since there is no panel and no position. One of the requirement's scenarios describes exactly that pointer.

**Migration**: Replaced by *Opt-In Integration Cards Collapse While Off*, which keeps every other rule and scenario unchanged: what an off card presents, the credential fields and instructions of an on card, the separate environment and stored sources, and the legacy re-save prompt.
