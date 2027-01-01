# settings-view Specification

## Purpose

Defines the structure of the graphical Settings view that the desktop app and the browser skin share:
- **Groups.** Settings are split into seven groups (Workspaces, Appearance, Layout, Integrations, Identity, Desktop app and About), each with fixed membership, and shown one at a time in the center pane.
- **Navigation.** The group navigation adapts to the width of the Settings view itself, not the window's.
- **Host differences.** A group with nothing to offer on the current host is omitted, as Desktop app is in the browser skin.
- **Entry points.** The sidebar row, the macOS *Settings…* item, and the re-enable paths from the Dashboard and the disabled-workspace notice all open the Workspaces group.
- **Rows.** Every setting uses one row grammar and one switch control, within a content width bounded for readable descriptions.
- **Saving.** One rule covers how every control persists its value and reports a failed write.
- **Integrations.** Opt-in integrations collapse to a single row while off.
- **Layout.** The Layout group holds the reading width and the Commit history switch, which alone decides whether the rail exists.

Other capabilities own what each individual setting does. Each setting's capability also owns the copy that setting requires, such as a token's instructions. The terminal frontend's Settings screen is specified separately, in the `terminal-ui` capability.

## Requirements

### Requirement: Settings Are Organised Into Groups

The Settings view of the desktop application and of the browser skin SHALL present its settings in seven groups, offered in this order: **Workspaces**, **Appearance**, **Layout**, **Integrations**, **Identity**, **Desktop app** and **About**. It SHALL show exactly one group at a time, under a heading naming that group, and SHALL NOT present settings from several groups as one continuous column.

Each setting SHALL belong to exactly one group:

| Group | Settings |
|---|---|
| Workspaces | the registered-workspaces list with its per-workspace controls, the add-workspace control, and, where offered, the WSL poll interval |
| Appearance | the theme, the scheme, and their sample (see the *The Appearance Group Offers Theme and Scheme* requirement) |
| Layout | the reading width with its sample, and the Commit history switch |
| Integrations | the GitHub and BitBucket pull-request features, their desktop-only credential editors, the two automatic PR loading preferences (see the *Pull-Request Loading Preferences* requirement in the `pr-content-loading` capability), the default file filter (see the *A Default File Filter* requirement in the `pr-review-workspace` capability), the review skip patterns (see the *Review Skip Patterns* requirement in the `pull-request-viewer` capability), the Claude and ChatGPT usage-quota opt-ins, and the proxy setting (see the *The Proxy Setting Is Offered in Settings* requirement in the `outbound-https-trust` capability) |
| Identity | the display name, the identities folded onto the developer, and the detected git identities |
| Desktop app | launch at login, notifications, and the embedded web server with its Tailscale options |
| About | the third-party licences and the font licences (see the *The About Group Shows the Licences* requirement) |

While either PR provider is enabled, Integrations SHALL show **Automatically show images** and **Automatically load large diffs** after the provider cards and before “Skip in review”. The image row SHALL explain that it covers changed-file comparisons and supported images in descriptions/comments; that embedded-image hosts can observe read timing and the IP of the machine running SpecForge; that embedded-image requests carry no credentials while changed-file previews use the configured provider API; and that protected/unsupported embedded images remain links. The large-diff row SHALL explain near-viewport withheld-file loading, possible provider API requests and unchanged preview/rate limits. Both rows SHALL use the existing switch, immediate persistence and row-local failure behaviour. With both providers off, their rows SHALL be omitted without clearing their saved choices.

The Workspaces group SHALL be the default group. A host-inapplicable control within a group SHALL be omitted under *Groups With Nothing to Offer Are Omitted*; provider credential editors therefore remain in Integrations on desktop and appear in no browser group. The Appearance group, both PR loading preferences, the default file filter, the proxy setting and the About group SHALL apply in both hosts.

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
- **THEN** it offers Workspaces, Appearance, Layout, Integrations, Identity, Desktop app and About, in that order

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

#### Scenario: The proxy setting follows the integrations it serves

- **WHEN** Settings shows Integrations
- **THEN** a **Network** section after the usage-quota opt-ins holds the **Use the environment's proxy** switch, whether or not any integration is on

### Requirement: Group Navigation Follows the View's Own Width

The Settings view SHALL offer navigation between its groups that indicates the group currently shown. Let $$w$$ be the Settings view's own inline size in CSS pixels. While $$w \ge 640$$, the navigation SHALL be a list of the groups beside the shown group's content. While $$w < 640$$, it SHALL be a single-line control above the content that names the current group and from which any other group can be chosen.

The width SHALL be measured on the Settings view itself, never on the window. The view shares the window with the sidebar and the commit rail and is narrowed by them, so the window's width does not tell how much room the view has.

Choosing a group SHALL show that group without reloading the view. The navigation SHALL be operable from the keyboard, SHALL expose the entry for the shown group to assistive technology as the current one, and SHALL show a visible focus indicator on each entry focused from the keyboard.

#### Scenario: A narrow view offers a single-line switcher

- **WHEN** the Settings view is rendered at the center pane's minimum width of 320 CSS pixels
- **THEN** the groups are offered by a single-line control above the content, naming the shown group
- **AND** choosing another group from it shows that group

#### Scenario: A wide view lists the groups beside the content

- **WHEN** the Settings view's own width is 960 CSS pixels
- **THEN** the groups are listed beside the shown group's content
- **AND** the entry for the shown group is marked as current

#### Scenario: The window's width does not decide

- **WHEN** the window is 1280 CSS pixels wide
- **AND** the sidebar and the commit rail leave the Settings view less than 640 CSS pixels wide
- **THEN** the groups are offered by the single-line control

#### Scenario: Only the shown group is current

- **WHEN** a group is shown
- **THEN** its navigation entry is exposed to assistive technology as the current one
- **AND** no other entry is

### Requirement: Entry Points Open the Workspaces Group

The sidebar Settings entrypoint (see the *Settings Entrypoint in Sidebar Footer* requirement in the `spec-browser` capability) and the macOS *Settings…* menu item (see the *Settings Menu Item* requirement in the `application-menu` capability) SHALL open the Settings view at the Workspaces group whenever the Settings view is not already shown.

Some navigations exist so the user can re-enable or re-add a workspace: the Dashboard's entry for a parked or unregistered row (see the *Ship Selection Opens the Archive Browser* requirement in the `dashboard` capability) and the disabled-workspace notice (see the *Cold-Load Address Resolution* requirement in the `view-routing` capability). These SHALL open the Workspaces group by naming it, so they do not depend on which group is the default.

#### Scenario: The sidebar row opens the Workspaces group

- **WHEN** the Settings view is not shown and the user activates the sidebar Settings row
- **THEN** the Settings view opens at its Workspaces group

#### Scenario: The disabled-workspace notice leads to the Workspaces group

- **WHEN** the user follows the disabled-workspace notice's way to the settings view
- **THEN** the Settings view opens at its Workspaces group, where the disabled workspace's switch is listed

### Requirement: Groups With Nothing to Offer Are Omitted

The group navigation SHALL offer a group only when at least one of its settings applies on the current host. The browser skin SHALL therefore omit the Desktop app group entirely (see the *Desktop-Only Settings Are Hidden in the Web UI* requirement in the `web-ui` capability).

Within an offered group, a setting that does not apply on the host SHALL be omitted without leaving an empty heading or placeholder. An example is the WSL poll interval outside the Windows build (see the *Configurable Poll Interval* requirement in the `wsl-workspaces` capability).

An address naming a group the current host omits SHALL show the Workspaces group instead. It SHALL replace the current history entry with the Workspaces group's address rather than adding one (see the *History Entry Discipline* requirement in the `view-routing` capability).

#### Scenario: The browser skin offers every group but Desktop app

- **WHEN** the Settings view renders in the browser skin
- **THEN** the group navigation offers Workspaces, Appearance, Layout, Integrations, Identity and About
- **AND** it offers no Desktop app group

#### Scenario: An omitted group's address falls back to Workspaces

- **WHEN** the browser skin is loaded at the address of the Desktop app group
- **THEN** the Workspaces group is shown
- **AND** the current address becomes the Workspaces group's
- **AND** no history entry is added

#### Scenario: No empty sub-section outside Windows

- **WHEN** the Workspaces group renders on macOS or Linux
- **THEN** no WSL heading, poll-interval control or placeholder is shown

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

### Requirement: Settings Persist by One Rule

Each kind of control SHALL persist its value by one rule in every group where that control applies:

- An on/off switch, or a choice among fixed values, SHALL persist when it is changed.
- A free-text or numeric field holding a setting's value SHALL persist when its edit is committed, either by pressing Enter or by moving focus out of the field. It SHALL NOT persist on each keystroke. Pressing Escape in such a field SHALL abandon the edit, restore the stored value without persisting, and SHALL NOT also dismiss the Settings view.
- A provider credential SHALL persist only through the explicit save action beside it in native Settings, and SHALL NOT persist when focus leaves its field. A credential is a GitHub token, or the BitBucket username and token submitted as one pair. Its successful save SHALL use the operating-system credential store as the provider capability requires. No provider credential control SHALL apply in the browser skin.

A committed value the setting does not accept SHALL NOT be persisted. Examples are a web-server port $$p$$ outside $$1 \le p \le 65535$$, a poll interval below one second, and a non-numeric entry in a numeric field. The rejection SHALL be reported on the field, and the stored value SHALL remain in effect.

A write that the backend rejects or cannot persist SHALL be reported on the control the user operated, and that control SHALL continue to show the stored state rather than the attempted one. Reporting the failure only to a developer console does not satisfy this. A failed operating-system credential save, replacement or clear SHALL not fall back to plaintext settings or leave a half-applied source state; the provider capability's rollback-safe transaction SHALL preserve the prior resolved and stored state. The desktop and browser frontends have no console the user can see, so a rejected applicable write would otherwise be indistinguishable from a control that does nothing.

#### Scenario: Typing a port persists once

- **WHEN** the user types 4317 into the web-server port field and presses Enter
- **THEN** exactly one write is made, persisting 4317
- **AND** no write is made while the digits are being typed

#### Scenario: Escape abandons a field edit

- **WHEN** the user edits the display name in the Identity group and presses Escape
- **THEN** the field shows the stored display name
- **AND** nothing is persisted
- **AND** the Settings view remains open

#### Scenario: An out-of-range port is refused on the field

- **WHEN** the user commits 70000 as the web-server port
- **THEN** nothing is persisted
- **AND** the field reports that the port must be between 1 and 65535
- **AND** the stored port remains in effect

#### Scenario: A credential is not sent when focus leaves its field

- **WHEN** the user types a GitHub token in native Settings and moves focus out of the field without using the save action
- **THEN** no credential-store or settings write is made

#### Scenario: A secure-store failure does not write plaintext

- **WHEN** the operating-system credential store rejects a submitted provider credential
- **THEN** the failure is reported beside that credential control
- **AND** the attempted credential is absent from application settings and is not treated as stored

#### Scenario: A failed credential clear keeps the prior state

- **WHEN** either half of clearing a stored provider credential fails
- **THEN** the failure is reported beside the clear action
- **AND** the control continues to report the previously resolved and stored source state

#### Scenario: A failed switch reports on the switch

- **WHEN** the user flips a settings switch and the write fails
- **THEN** the failure is reported beside that switch
- **AND** the switch shows the stored state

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

This host boundary SHALL apply whether the active credential comes from the environment, the operating-system credential store or legacy plaintext settings. Hiding the controls SHALL be backed by absent web-dispatch operations and native-only API guards (see the *Command Transport Mirrors the Desktop Command Surface* requirement in the `web-ui` capability), not by CSS alone.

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

### Requirement: The Appearance Group Offers Theme and Scheme

The Appearance group SHALL offer two choices and a sample:

- **Theme** — one card per theme of the `theme-system` capability, in the order Forge, Blueprint, Folio, Mycelium, Avant, Caribbean. Each card SHALL show the theme's name, a one-line description and a preview rendered in that theme's own tokens and in the currently resolved scheme, so that a card looks like the theme it selects. Exactly one card SHALL be marked as selected, and the marking SHALL NOT rely on colour alone.
- **Scheme** — a choice among System, Light and Dark, with a line of text stating that System follows the operating system.
- **Sample** — a short fragment of document content (a heading, a sentence containing inline code and a link) rendered in the active appearance.

Both choices are choices among fixed values and SHALL persist when changed, under the *Settings Persist by One Rule* requirement. A change SHALL take effect immediately in the Settings view itself and in every other open window (see the *The Appearance Persists and Reaches Every Window* requirement in the `theme-system` capability).

Both choices SHALL be operable from the keyboard, and each card SHALL expose its theme's name and whether it is selected to assistive technology.

#### Scenario: Selecting a theme card applies it at once

- **WHEN** the user activates the Folio card
- **THEN** the Settings view and every other open window render in Folio
- **AND** the Folio card is marked as selected and no other card is

#### Scenario: A card previews its own theme

- **WHEN** the Appearance group is shown while Forge is active
- **THEN** the Blueprint card's preview is rendered with Blueprint's colours, corners and typeface
- **AND** the preview is in the scheme the window is currently resolved to

#### Scenario: Choosing a scheme applies it at once

- **WHEN** the user chooses Dark while the operating system reports light
- **THEN** the interface renders in the active theme's dark scheme
- **AND** the theme card previews are redrawn in their dark schemes

#### Scenario: The selected card is identifiable without colour

- **WHEN** the Appearance group is rendered in greyscale
- **THEN** the selected theme card can still be told apart from the others

#### Scenario: Theme cards are keyboard operable

- **WHEN** the user moves focus to a theme card with the keyboard and activates it
- **THEN** that theme is selected
- **AND** assistive technology is told the card's name and that it is selected

#### Scenario: Avant is the fifth card

- **WHEN** the Appearance group is shown
- **THEN** it is the fifth of the theme cards offered
- **AND** the Avant card's preview is rendered with Avant's colours and square corners

#### Scenario: Caribbean is the sixth card

- **WHEN** the Appearance group is shown
- **THEN** six theme cards are offered, the last of them Caribbean
- **AND** the Caribbean card's preview is rendered with Caribbean's colours and rounded corners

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

### Requirement: The Default File Filter Row

While either PR provider is enabled, Integrations SHALL show **Default file filter** after the two loading switches and before “Skip in review” (see the *A Default File Filter* requirement in the `pr-review-workspace` capability). It SHALL offer one choice among the five filters, persist on change, stay unavailable until the stored value is read, and report a failed read or write on its own row. With both providers off it SHALL be omitted without clearing the stored value.

#### Scenario: The default file filter sits between the loading switches and the skip patterns

- **WHEN** either PR provider is enabled and Integrations is opened on desktop or browser
- **THEN** the Default file filter choice appears after both loading switches and before review skip patterns, showing the stored filter
- **AND** choosing another filter stores it at once, with no Save control

#### Scenario: A failed default file filter write stays on its row

- **WHEN** storing a new default file filter fails
- **THEN** the row reports the failure beside its control
- **AND** the choice shows the stored filter, not the one that failed to save

#### Scenario: Hidden with both providers off

- **WHEN** both providers are disabled after Unreviewed was chosen as the default file filter
- **THEN** the row disappears without clearing that choice
- **AND** re-enabling either provider shows Unreviewed

### Requirement: Each Pull-Request Card Sets Its Own Refresh Interval

While a pull-request integration is on, its card in the Integrations group SHALL offer a numeric field holding that provider's refresh interval in seconds, on the desktop and in the browser skin alike: an interval is not a credential. The GitHub card's field SHALL write only GitHub's interval and the BitBucket card's only BitBucket's (see the *The GitHub Refresh Interval Is a Setting* requirement in the `github-pull-requests` capability and the *The BitBucket Refresh Interval Is a Setting* requirement in the `bitbucket-pull-requests` capability). The field SHALL NOT be shown while the integration is off.

The field SHALL persist by the *Settings Persist by One Rule* requirement. A committed value outside 60 to 86400 seconds, or one that is not a whole number, SHALL be refused on the field without a write.

#### Scenario: Each card shows its own stored interval

- **WHEN** both pull-request integrations are on, with GitHub's interval at 120 seconds and BitBucket's at 300
- **THEN** the GitHub card's field shows 120 and the BitBucket card's shows 300

#### Scenario: Committing one card's interval writes that provider only

- **WHEN** the user commits 600 in the GitHub card's field
- **THEN** exactly one write is made, setting GitHub's interval to 600
- **AND** BitBucket's interval is not written and its field still shows its stored value

#### Scenario: An interval below one minute is refused on the field

- **WHEN** the user commits 30 in either card's field
- **THEN** nothing is persisted
- **AND** the field reports that the interval must be from 60 to 86400 seconds

#### Scenario: The browser skin offers the interval

- **WHEN** the BitBucket pull-request integration is on in the browser skin
- **THEN** its card offers the refresh-interval field while still offering no credential control

#### Scenario: A card that is off offers no interval

- **WHEN** the GitHub pull-request integration is off
- **THEN** its card shows no refresh-interval field

### Requirement: Hidden Pull-Request Repositories

Desktop and browser Integrations SHALL let readers restore individual hidden destinations even without listed rows. Exclusions SHALL persist by case-insensitive provider/owner/repository until restored, default to empty and leave draft preferences independent. A hidden repository SHALL remain absent from snapshots even after late replies and SHALL NOT receive further pull-request reads.

#### Scenario: Restore after restarting

- **WHEN** GitHub `acme/app` was hidden before restarting
- **THEN** it is available to restore in Integrations and Bitbucket `acme/app` remains eligible
- **AND** restoring GitHub `acme/app` permits discovery on the next applicable poll

#### Scenario: Hide during refresh

- **WHEN** a reply arrives after its destination was hidden
- **THEN** the destination remains unlisted and cannot trigger a detail request

### Requirement: The About Group Shows the Licences

The About group SHALL hold two settings rows, **Third-party licences** and **Font licences**. Each row's control SHALL show and hide its text: the `product-identity` capability's third-party notices, or the `visual-identity` capability's typeface licences. Each text SHALL be hidden until asked for, and SHALL be available offline and on every transport that renders the Settings view.

#### Scenario: Reading a licence text

- **WHEN** the user activates a row's control in the About group
- **THEN** that row's text appears in the Settings view
- **AND** activating the control again hides it

#### Scenario: Reading the licences offline

- **WHEN** the desktop app has no network connection and the user activates either control
- **THEN** its text appears

#### Scenario: The browser shows the same texts

- **WHEN** the Settings view is open in a browser served by `specforge-serve` and the user activates either control
- **THEN** the same text appears as in the desktop app

#### Scenario: A text that cannot be loaded

- **WHEN** a text fails to load
- **THEN** its row says so and how to try again, and the control reads as closed

### Requirement: The Licence Controls Are Accessible

Each licence control SHALL be operable from the keyboard, SHALL be described by its row's title, and SHALL expose to assistive technology whether its text is shown. The text SHALL be selectable and SHALL stay within the width set by the *Settings Rows* requirement.

#### Scenario: Opening a text from the keyboard

- **WHEN** the user moves focus to a control with the keyboard and activates it
- **THEN** its text appears and can be scrolled with the keyboard
- **AND** assistive technology is told that the text is shown

#### Scenario: Long lines stay inside the group

- **WHEN** a licence text is shown in a narrow Settings view
- **THEN** its lines wrap and the view does not scroll sideways
