# spec-browser Specification

## Purpose

Defines the master-detail browser surface of the desktop application that lets users navigate the OpenSpec artifacts of every registered workspace and read their rendered markdown content in a single window.

## Requirements

### Requirement: Master-Detail Layout

The main application window SHALL present a master-detail layout of two primary panes — a tree-navigation pane on the left and a content-rendering (detail) pane in the center — plus an optional commit-graph rail on the far right (see the *Commit-Graph Rail Pane* requirement in the `commit-graph` capability). Resizable dividers separate the panes. The tree pane and the rail are each independently hideable (see the *Side-Pane Visibility Toggles* requirement); the detail pane is always visible.

Dragging a divider SHALL be driven by pointer input, so that a mouse, a touch contact, and a pen all resize the panes through the same clamps (see the *Drag Interactions Accept Pointer Input* requirement in the `touch-input` capability).

The shell SHALL size itself to the viewport that is actually visible to the user, and SHALL NOT size itself to a viewport height that assumes retractable browser chrome has been retracted. Because the shell suppresses document scrolling, any part of the layout that exceeds the visible viewport is permanently unreachable — there is no scroll with which to recover it — so the shell SHALL never exceed the visible viewport. In particular, content anchored to the bottom of the sidebar SHALL remain on screen and operable at every viewport height at which the application is usable, including the sidebar footer entrypoints covered by the *Settings Entrypoint in Sidebar Footer* and *Archive Entrypoint in Sidebar Footer* requirements, and any usage-quota strips rendered beneath them.

The detail (center) pane SHALL render one of five targets: an OpenSpec artifact's markdown, a commit's detail view when a commit is selected in the rail, the **pull-request view** when the address names a pull request (see the *Pull-Request Addresses* requirement in the `view-routing` capability and the *Pull-Request View* requirement in the `pull-request-viewer` capability), the **Dashboard** (see the *Dashboard Home Surface* requirement in the `dashboard` capability), or the **Archive view** (see the *Archive View* requirement in the `archive-browser` capability) when the Archive entrypoint is active. The Dashboard SHALL be the default target: it is rendered at startup and whenever no artifact and no commit is selected, the address names no pull request, and the Archive view is not open, in place of any "nothing selected" placeholder. The Archive view and the Settings view are modal pane targets toggled from their sidebar entrypoints; while either is open it takes precedence over the artifact/commit/pull-request/Dashboard target, and closing it returns the pane to whichever of those was selected most recently. The tree's change rows drive the artifact target, the rail drives the commit target, and a pull-request row of the tree (see the *Pull-Request Rows in the Workspace Tree* requirement), a pull-request chip in the change header (see the *Pull-Request Chip in the Change Header* requirement) or a pull-request address drives the pull-request target.

While the address names a pull request, the pull-request target SHALL hold the pane even when that pull request cannot be shown: the pane SHALL then show the outcome the address resolves to (see the *Pull-Request Addresses* and *Cold-Load Address Resolution* requirements in the `view-routing` capability), and never the Dashboard in its place.

#### Scenario: Panes visible at startup

- **WHEN** the user opens the main window for the first time
- **THEN** the tree pane and the detail pane are visible side by side
- **AND** the commit-graph rail is visible on the far right
- **AND** the detail pane renders the Dashboard (no artifact or commit having been selected, and the Archive view not open)
- **AND** the dividers between the panes can be dragged to adjust their widths

#### Scenario: Shell fits a browser viewport with persistent chrome

- **WHEN** the served web UI is loaded in a browser whose chrome occupies part of the screen and does not retract
- **THEN** the shell's height matches the viewport the browser actually exposes
- **AND** no part of the layout extends below the bottom edge of that viewport

#### Scenario: Sidebar footer entrypoints stay reachable on a short viewport

- **WHEN** the served web UI is loaded at a viewport height short enough that the sidebar tree must scroll
- **THEN** the Settings entrypoint, the Archive entrypoint, and any usage-quota strips beneath them are fully visible
- **AND** each of them can be activated
- **AND** the sidebar tree above them absorbs the reduced height by scrolling

#### Scenario: Detail pane renders the Dashboard by default

- **WHEN** no artifact and no commit is selected, the address names no pull request, and the Archive view is not open
- **THEN** the detail pane renders the Dashboard
- **AND** no "nothing selected" placeholder is shown

#### Scenario: Detail pane renders artifact markdown by default

- **WHEN** the user selects a renderable artifact node in the tree
- **THEN** the detail pane renders that artifact's markdown

#### Scenario: Detail pane renders commit detail when a commit is selected

- **WHEN** the user selects a commit in the commit-graph rail
- **THEN** the detail pane renders that commit's detail view
- **AND** selecting an artifact node in the tree afterwards returns the detail pane to artifact markdown

#### Scenario: Detail pane renders a pull request at its address

- **WHEN** the user clicks an openable pull-request row in the workspace tree
- **THEN** the detail pane renders the pull-request view for that pull request
- **AND** the address names that pull request
- **AND** selecting an artifact node in the tree afterwards returns the detail pane to artifact markdown

#### Scenario: A pending pull-request address does not show the Dashboard

- **WHEN** the application is loaded at a pull-request address while that provider is enabled and its first poll is still running
- **THEN** the detail pane shows "Loading…"
- **AND** the Dashboard is not rendered in the interim

#### Scenario: Detail pane renders the Archive view when its entrypoint is active

- **WHEN** the user activates the Archive entrypoint
- **THEN** the detail pane renders the Archive view in place of the artifact/commit/pull-request/Dashboard target
- **AND** closing the Archive view returns the detail pane to the most recently selected artifact, commit, pull request, or the Dashboard

### Requirement: Side-Pane Visibility Toggles

The tree-navigation pane (sidebar) and the commit-graph rail SHALL each be independently hideable and restorable, in both the desktop application and the served web UI; the rail is hideable while it exists (see the *Rail Exists Only While Commit History Is On* requirement). Any combination of hidden/shown SHALL be reachable. With both side panes hidden, or with the sidebar hidden and the rail absent, the detail pane SHALL occupy the full window width. The detail pane itself SHALL NOT be hideable.

Each visibility SHALL be togglable by keyboard: Cmd+B (macOS) / Ctrl+B (Windows, Linux) for the sidebar, and Cmd+Alt+B (macOS) / Ctrl+Alt+B (Windows, Linux) for the rail, with the same bindings active in the served web UI. While the rail is absent, its binding SHALL change nothing.

Each expanded side pane SHALL display a collapse affordance (a chevron control) at its top. While a side pane is hidden, a restore affordance SHALL be displayed in the corresponding top corner of the detail pane (top-left for the sidebar, top-right for the rail), so that restoring a pane never requires a keyboard shortcut, a menu, or an application restart. An absent rail is not hidden, since there is nothing to restore, and SHALL display no restore affordance.

On a device that reports no hover capability, these collapse and restore affordances SHALL be rendered visibly at rest rather than being revealed by pointer hover, so that pane visibility stays operable where neither hover nor a hardware keyboard is available (see the *Essential Controls Are Discoverable Without Hover* requirement in the `touch-input` capability).

Each pane's visibility SHALL persist across sessions in frontend view state, consistent with how the rail width persists (see the *Commit-Graph Rail Pane* requirement in the `commit-graph` capability); visibility SHALL NOT be stored in application settings. Whether commit history is on is a separate application setting, not part of the rail's visibility (see the *Commit History Can Be Turned Off* requirement in the `commit-graph` capability). A hidden pane's width SHALL be preserved: restoring the pane SHALL bring back the width it had when hidden, clamped to the window's current constraints. A hidden pane's divider SHALL NOT be rendered.

Pane visibility is ambient view state: it SHALL NOT be part of the Address, the URL, or navigation history (see the `view-routing` capability), and navigating — including Back/Forward — SHALL NOT change pane visibility.

On entering a pull request in the main pane, a visible sidebar SHALL start collapsed to an icon strip. The strip SHALL offer an expand control, Dashboard, Archive and Settings, with accessible names, without the tree or resize divider; each quota strip gives way to its compact gauge (see *Compact Quota Gauges in the Collapsed Sidebar*). During review the sidebar chevron SHALL return the expanded sidebar to the strip. Collapse SHALL NOT hide the sidebar, change the saved visibility or expanded width, or persist outside that review.

On macOS in the desktop application, while the sidebar is hidden the detail pane SHALL reserve the top clearance for the window controls (traffic lights) and the titlebar drag strip that the sidebar normally provides, so that detail-pane content is not obscured.

#### Scenario: Sidebar toggles independently

- **WHEN** the user presses Cmd/Ctrl+B with the sidebar visible or activates the sidebar's collapse chevron outside a pull request
- **THEN** the sidebar and its divider are hidden and the detail pane widens to absorb the space
- **AND** the commit-graph rail's visibility is unchanged
- **AND** a restore affordance appears in the detail pane's top-left corner

#### Scenario: Rail toggles independently

- **WHEN** the rail exists and the user presses Cmd/Ctrl+Alt+B or activates the rail's collapse chevron
- **THEN** the rail and its divider are hidden and the detail pane widens to absorb the space
- **AND** the sidebar's visibility is unchanged
- **AND** a restore affordance appears in the detail pane's top-right corner

#### Scenario: Both panes hidden yields full-width content

- **WHEN** the sidebar and the rail are both hidden
- **THEN** the detail pane occupies the full window width
- **AND** restore affordances for both panes remain visible in the detail pane's top corners
- **AND** both keyboard toggles remain active

#### Scenario: Pane affordances are visible at rest without hover

- **WHEN** the served web UI is loaded on a device that reports no hover capability
- **THEN** the visible side panes' collapse chevrons are visible at rest
- **AND** activating one hides its pane and reveals a restore affordance that is likewise visible at rest
- **AND** the pane can be restored without a keyboard

#### Scenario: Restoring a pane recovers its previous width

- **WHEN** the user hides a side pane and later restores it
- **THEN** the pane returns at the width it had when hidden, clamped to fit the current window

#### Scenario: Visibility persists across sessions

- **WHEN** the user hides the rail and quits the application
- **AND** relaunches it
- **THEN** the rail is still hidden and the sidebar is still visible

#### Scenario: Navigation does not change visibility

- **WHEN** a side pane is hidden
- **AND** the user navigates to any address, including via Back/Forward
- **THEN** the pane remains hidden and the address is unaffected by pane visibility

#### Scenario: Opening a pull request makes room for review

- **WHEN** a tree row, header chip, direct link or history navigation opens a pull request in the main pane
- **THEN** a visible sidebar becomes a narrow strip with working icons for Expand sidebar, Dashboard, Archive and Settings
- **AND** the tree, expanded quota strips, resize divider and floating restore control are absent from view
- **AND** the rail's visibility is unchanged

#### Scenario: Expanding the sidebar during review

- **WHEN** the user expands the sidebar while reading a pull request
- **THEN** the sidebar returns at its previous width subject to window constraints and reveals the selected pull request if listed
- **AND** a refresh or canonical spelling of the same pull request keeps the sidebar open
- **AND** opening a different pull request collapses it again

#### Scenario: Automatic collapse lasts only for the visit

- **WHEN** the sidebar was visible before opening a pull request and the user goes Back to the Dashboard without toggling it
- **THEN** the sidebar is expanded again
- **AND** going Forward to the pull request collapses it again

#### Scenario: Opening a detached review

- **WHEN** the user opens a pull request in a separate window or tab
- **THEN** the original window's sidebar visibility is unchanged

#### Scenario: Hidden sidebar keeps macOS window controls clear

- **WHEN** the sidebar is hidden in the desktop application on macOS
- **THEN** the detail pane's content starts below the traffic-light / titlebar drag area rather than underneath it

#### Scenario: Hidden sidebar with no rail yields full-width content

- **WHEN** the sidebar is hidden and the rail is absent
- **THEN** the detail pane occupies the full window width
- **AND** only the sidebar's restore affordance is displayed
- **AND** pressing Cmd/Ctrl+Alt+B changes nothing

### Requirement: Compact Quota Gauges in the Collapsed Sidebar

Below Settings, the collapsed sidebar SHALL show each enabled provider's short name and one ring per window in expanded order. Each ring SHALL fill clockwise from the top using the bar's threshold colours, mark elapsed time when known and enclose its label and percentage or reset countdown. The tooltip and accessible name SHALL give full names and readings. The gauges SHALL NOT take keyboard focus or trigger extra requests.

#### Scenario: Usage stays visible in the collapsed sidebar
- **WHEN** Claude quota tracking is on with a 5-hour window at 42% and a weekly window at 93%, and the reader opens a pull request
- **THEN** the icon strip shows a "Claude" compact gauge below Settings with a green ring and a red ring
- **AND** "5h 42%" and "wk 93%" are visible inside the respective rings and included in the tooltip and accessible name

#### Scenario: A model has reached its weekly limit
- **WHEN** Claude reports a fully used model window that resets in 50 minutes
- **THEN** the model label and "0:50" appear inside its full red ring
- **AND** the tooltip and accessible name give the full model name and explain the countdown

#### Scenario: The reset time is unknown
- **WHEN** a window is fully consumed and has no known reset time
- **THEN** the gauge shows "full" and omits the time marker

#### Scenario: The latest read failed
- **WHEN** the provider has a stale snapshot
- **THEN** the gauge is dimmed and the tooltip and accessible name say it is updating

#### Scenario: A provider has no current reading
- **WHEN** a provider is signed out or unavailable
- **THEN** its label and a dash replace the rings and the tooltip and accessible name explain why

#### Scenario: Both providers in the collapsed sidebar
- **WHEN** both quota features are on and the sidebar is collapsed
- **THEN** the strip shows the Claude compact gauge above the ChatGPT one, each with its own label

#### Scenario: No gauge for a provider that is off
- **WHEN** neither quota feature is on and the sidebar is collapsed
- **THEN** the strip shows no compact gauge

### Requirement: Workspace Tree Hierarchy

The tree pane SHALL display tracked workspaces grouped by repository where applicable, as a tree of exactly **two levels**: top-level rows and, beneath them, second-level rows of two kinds, change rows and pull-request rows. For each git repository with at least one tracked workspace, the tree SHALL render a top-level Repo group node containing one row per active logical change and one row per pull request that belongs to the repository (see *Pull-Request Rows in the Workspace Tree*), except that a change and a pull request that are the only rows of one branch group SHALL share a single **merged row** (see *Merged Change and Pull-Request Row*). Inside a Repo group the second-level rows SHALL be presented in branch groups, without visible headings (see *Workspace Row Ordering by Branch*). For each non-git workspace, the tree SHALL render a top-level workspace node containing that workspace's changes directly, with no branch groups and no pull-request rows. Pull requests that belong to no registered repository are listed after the workspaces, under top-level rows of their own (see *Other Repositories Section*).

A logical change groups every `ChangeInstance` in one repository that shares the same **logical change identifier**: the change's directory name for an active instance, and that directory name with at most one leading `YYYY-MM-DD-` prefix removed for an archived one. The two forms are grouped together deliberately, so that an active instance and an archived instance of one change are comparable — which is what the *Per-Instance Divergence Label* requirement needs in order to report `[stale]` at all.

Grouping them, however, SHALL NOT put an archived instance in front of a consumer that renders active changes. Within a logical change, instances SHALL be partitioned by whether they are archived in their worktree, and only the non-archived partition counts as rendered. An archived instance is summarised from a directory listing rather than parsed — it carries no title, no task counts and no artifacts, because the archive is deliberately never read on the aggregation path (see *On-Demand, Off-Hot-Path Loading* in the `archive-browser` capability).

Inside a Repo group, each logical change SHALL be rendered as exactly **one row**, whatever its rendered instance count: a change row, or the merged row it shares with its pull request (see *Merged Change and Pull-Request Row*), which is not a change row and which the rest of this paragraph and the next do not describe. A change with one rendered instance renders as a two-line row that names no branch (see *Workspace Row Ordering by Branch*). A change with two or more renders the same single row carrying an instance-count chip (see *Two-Line Change-Row Layout*). It sits in the branch group of its default instance, and the instance to read is chosen in the change header (see *Instance Switcher in the Change Header*). An archived instance SHALL NOT contribute to that count.

A change row is a **leaf**. It SHALL expose no artifact, capability, section or task rows beneath it and no disclosure affordance. Activating a change row SHALL navigate to the change's **default artifact** of its **default instance**: the first artifact present on disk in the fixed order Proposal, Design, Tasks, then the first capability spec in listing order; and the main worktree's instance when it hosts the change, otherwise the first rendered instance in aggregation order. The change's other artifacts are reached from the change header (see *Artifact Tab Strip in the Change Header*). A change with no artifact present SHALL still be selectable, and the detail pane SHALL show its empty state.

The tree SHALL render **active changes only**. Archived logical changes SHALL NOT appear anywhere in the tree — neither in an Active section nor in a separate Archive section. Archived changes are browsed exclusively in the dedicated Archive view (see the *Archive View* requirement in the `archive-browser` capability).

A top-level row SHALL always show the rows beneath it. It SHALL carry no disclosure chevron and no toggle affordance, and the tree SHALL hold no disclosure state of any kind: nothing a pointer or the keyboard does hides a top-level row's rows, and nothing about them is written to settings. A row the user does not want to see is removed from the tree by unregistering its workspace, or for an other-repository row by hiding it (see *Hide an Other Repository*). A top-level row (a Repo group node or a non-git workspace node) with no active changes and no pull-request row SHALL be rendered with nothing beneath it. The row SHALL continue to display its count badge with the value `0` and SHALL remain selectable, where "selectable" means a click on the row updates the tree's selected-node state — applying the same visual selection treatment a non-empty top-level row receives — and opens the workspace file browser for the row's workspace in the detail pane (see the `workspace-file-browser` capability). No placeholder child row SHALL be rendered beneath an empty top-level row. A top-level row whose only changes are archived SHALL therefore render with nothing beneath it and a `0` active count, the same as a row with no changes at all, unless pull-request rows sit beneath it. A Repo group node with no active change and at least one pull-request row SHALL show those rows beneath it, and a change count of `0` beside its pull-request count (see *Pull-Request Rows in the Workspace Tree*).

A top-level row that reports no OpenSpec (see the *OpenSpec Presence Is Derived on Every Aggregation* requirement in the `workspace-registry` capability) SHALL render a muted "no OpenSpec" marker **in place of** its count badge, so it is not mistaken for an OpenSpec repository with nothing active. The marker SHALL carry the accessible name "No OpenSpec folder". In every other respect the row is an empty top-level row:
- it has no row beneath it, unless pull-request rows belong to it, in which case they are listed beneath it and it shows its pull-request count beside the marker;
- it is selectable and opens the workspace file browser;
- it keeps its display name, swatch, dirty indicator and position.

When the row later reports OpenSpec present, the marker SHALL give way to the count badge without a restart.

#### Scenario: Git repo with multiple worktrees shown as one Repo group

- **WHEN** a repository has three tracked worktrees, two of which contain a change with the same directory name
- **THEN** the tree shows one top-level Repo group for that repository
- **AND** the two-instance change appears as exactly one change row carrying an instance-count chip
- **AND** any single-instance change appears as one change row in the branch group of its worktree, naming no branch itself

#### Scenario: An archived instance is not rendered beside its active twin

- **WHEN** a change is archived in one worktree of a repository and still active in another
- **THEN** the tree renders exactly one row for it, counting the active instance only
- **AND** that row carries no instance-count chip
- **AND** no unlabelled or artifact-less row is rendered for the archived copy

#### Scenario: Non-git workspace shown as a standalone top-level node

- **WHEN** a tracked workspace is not inside a git repository
- **THEN** the workspace is rendered as a top-level node (not a Repo group)
- **AND** the workspace's changes are rendered directly underneath without instance aggregation

#### Scenario: Activating a change row opens its default artifact

- **WHEN** the user activates the row of a change whose `proposal.md` is absent and whose `design.md` is present
- **THEN** the detail pane renders that change's design
- **AND** the change header's tab strip shows Design as the active tab

#### Scenario: Activating a multi-instance change row opens the default instance

- **WHEN** the user activates the row of a change hosted in the repository's main worktree and in one feature worktree
- **THEN** the detail pane renders the main worktree's copy of the default artifact
- **AND** the change header's instance switcher marks the main worktree's instance as selected

#### Scenario: A change row exposes nothing beneath it

- **WHEN** a change row is rendered
- **THEN** it has no disclosure chevron
- **AND** no artifact, capability, section or task row is rendered beneath it

#### Scenario: Archived logical changes are not shown in the tree

- **WHEN** every instance of a logical change is under `openspec/changes/archive/` in its worktree
- **THEN** the logical change is not shown anywhere in the tree
- **AND** it is browsable in the Archive view instead

#### Scenario: Empty top-level row renders as a leaf

- **WHEN** a top-level Repo group node or non-git workspace node that reports OpenSpec present has zero active changes and no pull-request row
- **THEN** the row renders with no row beneath it, no disclosure chevron and no toggle affordance
- **AND** the row's count badge displays `0`
- **AND** clicking the row updates the tree's selected-node state and applies the same visual selection treatment a non-empty top-level row receives
- **AND** the detail pane shows the workspace file browser for the row's workspace (see the `workspace-file-browser` capability)
- **AND** no placeholder child row (such as "no active changes") is rendered beneath the row

#### Scenario: Top-level row with only archived changes renders as a leaf

- **WHEN** a top-level row has zero active changes and no pull-request row, but one or more archived changes
- **THEN** the row renders as a leaf with a `0` active count
- **AND** no archived change is rendered beneath it in the tree

#### Scenario: Empty top-level row becomes non-empty when a change is added

- **WHEN** a top-level row had no row beneath it because it had zero active changes
- **AND** the watcher reports a new active change for that workspace
- **THEN** the change's row is rendered beneath it
- **AND** the count badge advances from `0` to the new count

#### Scenario: A top-level row has no disclosure

- **WHEN** a top-level row has rows beneath it
- **THEN** it renders no disclosure chevron and exposes no expanded or collapsed state
- **AND** a click on it, and every key the tree answers, leaves its rows shown
- **AND** the rows are shown again after a restart, with no settings write in between

#### Scenario: A repository without OpenSpec shows the marker instead of a count

- **WHEN** a top-level Repo group node reports no OpenSpec and no listed pull request belongs to it
- **THEN** the row renders as a leaf with the "no OpenSpec" marker where the count badge would be
- **AND** no `0` count badge is rendered
- **AND** clicking the row opens the workspace file browser for the repository

#### Scenario: The marker gives way to the count when OpenSpec appears

- **WHEN** a row showing the "no OpenSpec" marker begins to report OpenSpec present
- **THEN** the marker is replaced by the count badge without a restart

#### Scenario: Pull-request rows are second-level rows

- **WHEN** a repository has two active changes and a listed pull request that belongs to it and is linked to none of its worktrees
- **THEN** its Repo group holds three second-level rows: two change rows and one pull-request row
- **AND** no row is rendered beneath any of them

#### Scenario: Branch headings add no level

- **WHEN** a Repo group's rows are presented in two branch groups
- **THEN** every change row and pull-request row beneath them is a second-level row
- **AND** no branch heading is rendered

#### Scenario: A repository with pull requests and no change shows their rows

- **WHEN** a top-level Repo group node has zero active changes and one pull-request row
- **THEN** the pull request's row is rendered beneath it
- **AND** it shows the change count `0` and its pull-request count

#### Scenario: A repository without OpenSpec still lists its pull requests

- **WHEN** a top-level Repo group node reports no OpenSpec and a listed pull request belongs to it
- **THEN** the row shows the "no OpenSpec" marker in place of the change count, and its pull-request count
- **AND** the pull request's row is rendered beneath it

### Requirement: Top-Level Row Display Name and Swatch

The tree pane SHALL render every top-level row — a flat workspace node or a repository group node — using the row's configured display name when one is set, and using the row's derived default name (the folder basename for a flat workspace, the main worktree's basename for a repository group) when none is set. A registered top-level row, whether a repository group or a flat workspace, SHALL lead with no glyph. It SHALL instead **start its workspace's rail**: its inline-start edge SHALL carry the rail its second-level rows carry (see *Two-Line Change-Row Layout*), thickened into a solid bar for the height of the row, so the colour reads as one line that begins heavy at the heading and runs down the rows beneath it. The bar is decorative and hidden from assistive technology. The row's name SHALL start on the edge the glyphs of the rows beneath it start on. The row's **swatch** is that bar and rail drawn in the row's configured palette colour when one is set. When no palette colour is configured the bar and rail SHALL take the neutral tone its rows' rail takes: the row has no swatch and still starts a rail. An other-repository row carries no rail and leads with its provider's mark (see *Other Repositories Section*).

The swatch is the rail and not a separate mark. A coloured circle read as one more of the tree's status dots, and an icon on every heading made the leading column a run of line drawings beside the document and pull-request glyphs under it. The rail already says which rows belong to a workspace; starting it at the heading says whose it is with no further mark.

A top-level row's name SHALL be set heavier than the titles of the rows beneath it. Nothing is indented under a top-level row (see *Two-Line Change-Row Layout*), so the weight of its name is what says it is their heading.

A top-level row's change count SHALL lead with the document glyph a change row leads with, as its pull-request count leads with the pull-request glyph, so neither is a bare number. Its tooltip and its accessible text SHALL read "n active changes" ("1 active change" for one).

The swatch SHALL be applied to the top-level row only. Child rows (logical changes, instances, artifact nodes, sections, tasks, capability spec rows) SHALL NOT render a swatch. The row's background SHALL be the default row background regardless of palette colour. The existing selection treatment (a 2px `border-left` in the selection edge colour) SHALL compose with the swatch: while the row is selected the selection edge takes the inline-start border slot, and the bar beside it keeps the palette colour, so the two signals do not overlap.

#### Scenario: Top-level row uses configured display name

- **WHEN** a flat workspace has a configured display name
- **THEN** its top-level tree row renders with that display name
- **AND** the configured name is also used wherever the row is referenced (for example, the row's accessible label)

#### Scenario: Top-level row falls back to derived name when no display name is configured

- **WHEN** a flat workspace or a repository group has no configured display name
- **THEN** its top-level tree row renders with the folder basename (or main worktree basename, for a repository group)

#### Scenario: Top-level row shows the configured palette colour as a swatch

- **WHEN** a flat workspace or a repository group has a configured palette colour
- **THEN** its top-level tree row's inline-start edge carries a solid bar and rail in the colour corresponding to that palette token, continuous with the rail of the rows beneath it
- **AND** the row leads with no glyph, the same for a repository group and a flat workspace
- **AND** the row background is the default row background, unchanged by the palette colour
- **AND** child rows below it render no swatch and the default row background

#### Scenario: Top-level row omits the swatch when no palette colour is configured

- **WHEN** a flat workspace or a repository group has no configured palette colour
- **THEN** its top-level tree row's bar and rail take the neutral tone, with no palette colour
- **AND** its name starts on the edge a coloured row's name starts on
- **AND** the row background is the default row background

#### Scenario: Selection highlight composes with the swatch

- **WHEN** the user selects a top-level row that has a configured palette colour
- **THEN** the row renders both the selection edge in its inline-start border slot and the swatch
- **AND** the two signals do not overlap visually (the selection edge is in the inline-start border slot; the swatch's bar sits beside it)
- **AND** the row background is unchanged by the selected state

#### Scenario: Presentation update re-renders the row without a manual refresh

- **WHEN** the user changes the display name or palette colour of a workspace from the Settings view
- **THEN** the corresponding top-level row in the tree pane updates to reflect the new name and swatch without the user having to close and reopen the window or otherwise force a refresh

#### Scenario: A top-level name outweighs and aligns with the rows beneath it

- **WHEN** a repository lists a change row and a pull-request row
- **THEN** the repository's name is set heavier than either row's title
- **AND** the name starts on the edge the two rows' glyphs start on

#### Scenario: The change count says what it counts

- **WHEN** a repository has three active changes
- **THEN** its count shows the document glyph and "3"
- **AND** its tooltip and its accessible text read "3 active changes"

### Requirement: Inter-Workspace Divider

Successive top-level rows in the tree pane SHALL be separated by a 1px `var(--border)` horizontal hairline. The hairline SHALL be rendered as a `border-top` on every top-level row except the first, so that the first top-level row carries no top border and every subsequent top-level row carries one. The hairline replaces the section-header affordance previously provided by the full-row background tint.

The hairline SHALL apply only to top-level rows (flat workspace nodes and repository group nodes). Child rows SHALL NOT render a `border-top`. The hairline SHALL compose with the row's other visual signals — the swatch in the content area, the selection bar in the inline-start border slot, and any hover/focus state — without modification: it is a cross-axis 1px line and does not occupy the inline-start border slot.

#### Scenario: Second and subsequent workspaces render a hairline

- **WHEN** the tree pane renders two or more top-level rows
- **THEN** the second and every subsequent top-level row resolves a 1px `var(--border)` `border-top`
- **AND** the first top-level row resolves a `border-top` of `0`

#### Scenario: Child rows render no hairline

- **WHEN** a top-level row is expanded
- **THEN** none of its child rows (changes, instances, artifacts, sections, tasks, capability specs) renders a `border-top`
- **AND** the only horizontal separation between successive child rows is the row's vertical padding

#### Scenario: Hairline composes with selection and swatch on the same row

- **WHEN** the user selects a top-level row that is not the first top-level row and that has a configured palette colour
- **THEN** the row simultaneously renders the 1px `var(--border)` `border-top`, the 2px `--accent` `border-left`, and the 8px swatch in the content area
- **AND** no signal visually displaces or hides any other

### Requirement: Markdown Rendering of Leaf Artifacts

Clicking a leaf artifact node (Proposal, Design, Tasks, or an individual capability spec under the Specs node) SHALL render that artifact's markdown file in the detail pane. Rendering MUST support GitHub-Flavored Markdown including syntax-highlighted fenced code blocks.

#### Scenario: Click proposal renders proposal.md

- **WHEN** the user clicks a change's Proposal node
- **THEN** the detail pane shows the rendered content of `proposal.md` for that change

#### Scenario: Click design renders design.md

- **WHEN** the user clicks a change's Design node
- **THEN** the detail pane shows the rendered content of `design.md` for that change

#### Scenario: Click tasks renders tasks.md

- **WHEN** the user clicks a change's Tasks node
- **THEN** the detail pane shows the rendered content of `tasks.md` for that change

#### Scenario: Click individual capability spec renders that spec.md

- **WHEN** the user clicks a child node under the Specs artifact node
- **THEN** the detail pane shows the rendered content of `specs/<capability>/spec.md` for that change

### Requirement: Reactive Updates from Filesystem

The tree pane and every **document surface** SHALL reflect on-disk changes within the watcher's debounce window without requiring user action. A document surface is any surface that renders one markdown document: the detail pane, the workspace file browser's preview region, and a reader window (see the `reader-window` capability). Every guarantee this requirement makes about a document surface binds all three; where the text below says "the pane", it is naming the behaviour of a document surface, not the detail pane alone.

After the watcher finishes processing a debounced batch of filesystem events, the *first* refresh the frontend performs in response to that batch SHALL observe the post-batch state — the UI MUST NOT lag behind by one event for any on-disk change, including content-only changes inside a change directory that is already tracked (artifact file creation, task checkbox toggles, edits to spec or proposal markdown).

A document surface's refresh SHALL re-read the document it is currently rendering. It SHALL be driven by the change notification alone and MUST NOT be conditioned on the workspace named in that notification's payload, because a notification MAY carry any tracked workspace as a carrier rather than the workspace whose contents changed.

A document surface's freshness SHALL NOT depend on where in the workspace its document lies. For a document beneath a change directory the workspace watcher supplies the notification; for any other markdown document — a capability specification beneath `openspec/specs/`, or a file anywhere else in the browse root — a document watch supplies it, per the `document-watch` capability. Both deliver the same guarantee to the surface, and a surface SHALL NOT be required to know which mechanism notified it.

A refresh the user did not initiate SHALL preserve the reading position, SHALL NOT present a loading indicator, and SHALL NOT alter the rendered document when the document's bytes are unchanged. (This narrows a previous contract, under which such a refresh was required to be wholly unobservable when the bytes were unchanged. That is no longer correct: a file rewritten with identical bytes has a **new modification time**, and the header reports modification time — see *Change Identity Header in the Detail Pane*, "Last changed". The protection this clause exists to give — an undisturbed reader, no loading indicator, no repaint of the document — is unchanged; what narrows is its scope, from the whole pane to the document within it.) When such a refresh fails to read the document, the surface SHALL continue to display the content it already holds rather than replacing it with an error. A read the user initiated by selecting a document retains its existing loading and error presentation.

The cost of the unfiltered subscription SHALL remain bounded by this guarantee: a refresh that changes neither the document's bytes nor its modification time SHALL do no work beyond the read itself, and one that changes only the modification time SHALL NOT re-render the document. Where two mechanisms both notify a surface about one document — possible for a document beneath a change directory, per the *Independent of the Workspace Watcher* requirement in the `document-watch` capability — the surface SHALL coalesce the resulting refreshes, and the duplicate SHALL remain unobservable under the clause above.

#### Scenario: Tree updates when new change appears

- **WHEN** a new change directory is created on disk in a registered workspace
- **THEN** the new change appears as a child of that workspace in the tree

#### Scenario: Detail pane updates when shown file is edited

- **WHEN** the detail pane is currently rendering an artifact's markdown
- **AND** that markdown file is modified on disk
- **THEN** the detail pane re-renders with the updated content

#### Scenario: Every document surface updates when its file is edited

- **WHEN** a document is rendered in the file browser's preview region or in a reader window
- **AND** that file is modified on disk
- **THEN** that surface re-renders with the updated content

#### Scenario: Freshness does not depend on where the document lives

- **WHEN** a document surface is rendering a markdown file that lies outside `openspec/changes/`
- **AND** that file is modified on disk
- **THEN** the surface re-renders with the updated content, exactly as it would for a change artifact

#### Scenario: Reading position survives a refresh the user did not initiate

- **WHEN** a document surface is rendering a document and the user has scrolled away from the top
- **AND** that document's file is modified on disk while the user's selection is unchanged
- **THEN** the surface renders the updated content
- **AND** the reading position is preserved — the surface neither scrolls to the top nor scrolls back to a section or task the user selected in the tree earlier
- **AND** no loading indicator is presented

#### Scenario: Refresh with unchanged content is not observable

- **WHEN** a document surface is rendering a document
- **AND** a filesystem change elsewhere triggers a refresh whose read returns content identical to what is displayed, with an unchanged modification time
- **THEN** the rendered output, the reading position, and the loading indicator are all unchanged

#### Scenario: A duplicate notification for one document is not observable

- **WHEN** a document surface is rendering a document beneath a change directory, for which both the workspace watcher and a document watch deliver a notification for one edit
- **THEN** the resulting refreshes are coalesced
- **AND** the rendered output, the reading position, and the loading indicator show no additional disturbance

#### Scenario: A modification-time-only change updates the header and nothing else

- **WHEN** a document surface is rendering a document
- **AND** a refresh returns content identical to what is displayed but a newer modification time
- **THEN** the header's last-changed label updates
- **AND** the rendered document is not re-rendered
- **AND** the reading position is preserved and no loading indicator is presented

#### Scenario: Refresh is not conditioned on the workspace the notification names

- **WHEN** a document surface is rendering a document belonging to one tracked workspace
- **AND** a filesystem-change notification arrives naming a different tracked workspace
- **THEN** the surface still re-reads its document and renders the current on-disk content

#### Scenario: Failed background read preserves the displayed content

- **WHEN** a document surface is rendering a document
- **AND** a refresh the user did not initiate fails to read that document, because its file was removed, became unreadable, or was caught mid-write
- **THEN** the surface continues to display the content it already loaded
- **AND** no error state replaces it

#### Scenario: Failed selection read still reports the error

- **WHEN** the user selects a document whose file cannot be read
- **THEN** the document surface presents its error state

#### Scenario: Tree updates when change is archived on disk

- **WHEN** a change directory is moved from `openspec/changes/<id>/` to `openspec/changes/archive/<id>/`
- **THEN** the change is removed from the tree

#### Scenario: Artifact row flips to present when its file is created inside an existing change

- **WHEN** a change directory already exists and is tracked by the watcher (for example because `openspec new change` previously wrote only its `.openspec.yaml`)
- **AND** a subsequent on-disk write creates one of the four artifact files (`proposal.md`, `design.md`, `tasks.md`, or a `specs/<capability>/spec.md`) inside that change directory
- **THEN** the corresponding artifact row in the tree re-renders as present (full opacity, interactive) within the watcher's debounce window
- **AND** the row reaches its present state on the first refresh the frontend performs after that write — no further on-disk edit or user action is required to flip the row

#### Scenario: Instance-row task progress updates when a checkbox is toggled

- **WHEN** an instance row (or, for a singleton logical change, the flattened row) is rendered in the tree with a task-progress meter
- **AND** an on-disk edit to that change's `tasks.md` flips a task line's checkbox between `- [ ]` and `- [x]`
- **THEN** the row's task-progress meter re-renders with its fill width reflecting the new completion ratio within the watcher's debounce window
- **AND** the new fill is visible on the first refresh the frontend performs after that edit — no further edit, focus change, or window action is required to surface it

#### Scenario: Section completion glyph and auto-collapse update when the last task in a section is toggled

- **WHEN** a Section node is rendered expanded with at least one incomplete task
- **AND** an on-disk edit to `tasks.md` toggles the last incomplete task in that section from `- [ ]` to `- [x]`
- **THEN** the Section row's trailing `✓` glyph and the Section's auto-collapsed rendering both appear within the watcher's debounce window
- **AND** both are visible on the first refresh the frontend performs after that edit

### Requirement: Window State Persistence

The main window's position, size, and maximised state SHALL persist across application restarts.

#### Scenario: Window size restored after relaunch

- **WHEN** the user resizes the main window to a non-default dimension
- **AND** quits and relaunches the application
- **THEN** the main window opens at the previously set size and position

### Requirement: Read-Only Viewer

In v1, the application SHALL NOT modify any spec file as a result of user interaction with the rendered content.

#### Scenario: Task checkboxes are not interactive

- **WHEN** the detail pane is rendering a `tasks.md` containing markdown task checkboxes
- **THEN** clicking a rendered checkbox does not modify the underlying file

### Requirement: Per-Instance Divergence Label

For every `ChangeInstance` that is not on the repository's default branch, the application SHALL compute and display at most one divergence label by comparing the instance's change directory contents against the default-branch instance of the same logical change. The labels are:

- `[diverged]` — the change exists in both the default-branch instance and the non-default instance, but the file contents differ at the byte level.
- `[stale]` — the change is archived on the default branch (under `openspec/changes/archive/`) but is still active in the non-default instance.

If the change does not exist on the default branch at all, or if no default branch is known, or if the contents are identical, the instance SHALL display no divergence label.

The label is a property of an **instance**, and is displayed where instances are named: on the instance's entry in the change header's instance switcher (see *Instance Switcher in the Change Header*) when the change has several rendered instances, and on the change row's detail line when the change has exactly one (see *Two-Line Change-Row Layout*). A multi-instance change row itself SHALL show no divergence label, because the row names no instance.

Two instances SHALL be recognised as instances of the same logical change whether or not they are archived, and whether or not their archive directories carry a date prefix. An archived instance's directory is named `<YYYY-MM-DD>-<id>` in ordinary use and `<id>` in the legacy un-dated form; the logical change it belongs to is identified by `<id>` in both cases. Comparing an active instance against an archived one SHALL therefore key on the change's bare identifier, never on the archive directory's raw name — keying the two forms differently makes the `[stale]` label unreachable for every dated archive directory, which is the form that occurs in practice.

#### Scenario: Diverged content gets the diverged label

- **WHEN** an instance on a non-default branch has different content under `openspec/changes/<name>/` than the default-branch instance of the same logical change
- **THEN** the instance's switcher entry (or, for a singleton, its change row) displays the `[diverged]` label

#### Scenario: Stale-vs-archive gets the stale label

- **WHEN** the default-branch instance of a logical change is in `openspec/changes/archive/<name>/`
- **AND** a non-default instance of the same logical change is in `openspec/changes/<name>/` (still active)
- **THEN** the non-default instance's switcher entry (or, for a singleton, its change row) displays the `[stale]` label

#### Scenario: Stale label fires against a dated archive directory

- **WHEN** the default-branch instance of a logical change `add-thing` is archived at `openspec/changes/archive/2026-09-05-add-thing/`
- **AND** a non-default instance is still active at `openspec/changes/add-thing/`
- **THEN** the non-default instance's switcher entry (or, for a singleton, its change row) displays the `[stale]` label
- **AND** the date prefix on the archive directory does not prevent the two instances from being recognised as the same logical change

#### Scenario: Branch-only change gets no label

- **WHEN** a logical change has no instance on the default branch (it was created only on a feature branch)
- **THEN** every non-default instance displays no divergence label

#### Scenario: Identical content gets no label

- **WHEN** a non-default instance has byte-identical content to the default-branch instance of the same logical change
- **THEN** the non-default instance's switcher entry (or, for a singleton, its change row) displays no divergence label

#### Scenario: No default branch produces no labels

- **WHEN** the repository has no detected default branch
- **THEN** no instance of any logical change in that repository displays a divergence label

### Requirement: Change-Row Completion Glyph

For change rows that surface task progress — the flat-workspace change row (`FlatChangeNode`) and the logical-change row (`LogicalChangeRow`), see *Two-Line Change-Row Layout* — when every parsed task in the change is complete (`totalTasks > 0` and `completedTasks === totalTasks`), the row SHALL show its completion as the **full task-progress meter** (see the *Task Progress Meter* requirement in `visual-identity`) in the row's trailing meta cluster, where the in-progress meter stands, and SHALL render no `Check` glyph and no completion disc. A check on a workspace-tree row is kept for a pull request's build (see *Build Mark*), so that a row carrying both a change and a pull request never shows two checks that mean different things. When the change has no tasks at all, the row SHALL render no meter.

The `Check` glyph SHALL NOT appear in the row's leading slot on either row type.

#### Scenario: Flat-change row gets a trailing tick when all tasks complete

- **WHEN** a flat-workspace change row is rendered for a change with at least one task and every task complete
- **THEN** the row's trailing meta cluster contains the full task-progress meter and no `Check` glyph
- **AND** no `Check` glyph appears in the row's leading slot

#### Scenario: Instance row gets a trailing tick when all tasks complete

- **WHEN** a per-instance change row is rendered for an instance with at least one task and every task complete
- **THEN** the row's trailing meta cluster contains the full task-progress meter, in the done green, and no `Check` glyph
- **AND** the meter sits where the in-progress meter stands, between the leading meta and the modification-time element

#### Scenario: Rows without complete tasks have no trailing tick

- **WHEN** a flat-change row or instance row is rendered for a change with at least one incomplete task, or for a change with no tasks at all
- **THEN** the row's meta cluster contains no `Check` glyph and no full meter
- **AND** the leading slot also contains no `Check` glyph

### Requirement: Settings Entrypoint in Sidebar Footer

The Settings entrypoint SHALL be rendered as a labeled row pinned to the bottom of the tree-navigation (left) pane. The row SHALL contain an icon and the visible text label "Settings". In the collapsed sidebar only the icon SHALL be visible, with an accessible name and a "Settings" tooltip. The row SHALL remain visible regardless of the scroll position of the workspace tree above it.

Clicking the row SHALL toggle the right pane between the workspace-tree's detail view and the Settings view, preserving the existing toggle semantics (a second click while Settings is open returns the right pane to its prior detail-view target).

The row SHALL convey its current state visually: when Settings is open in the right pane, the row SHALL render in an active treatment distinct from its idle state, mirroring the established active-affordance vocabulary already used elsewhere in the application chrome.

The Settings entrypoint SHALL NOT be rendered as a floating button overlaying the master-detail surface. No Settings affordance SHALL appear in the top-right corner of the application window.

#### Scenario: Footer row is visible at startup

- **WHEN** the user opens the main window with the sidebar expanded
- **THEN** a row labeled "Settings" with an icon is rendered at the bottom of the left sidebar
- **AND** no floating Settings button is rendered in the top-right corner of the window

#### Scenario: Footer row stays pinned while the tree scrolls

- **WHEN** the workspace tree contains more rows than fit in the sidebar's height
- **AND** the user scrolls the tree to its midpoint or end
- **THEN** the Settings row remains visible at the bottom of the sidebar without scrolling out of view

#### Scenario: Clicking the row opens Settings

- **WHEN** the user clicks the Settings row while the right pane is showing a detail view
- **THEN** the right pane swaps to the Settings view
- **AND** the Settings row renders in its active state

#### Scenario: Clicking the row again closes Settings

- **WHEN** the user clicks the Settings row while Settings is already open in the right pane
- **THEN** the right pane returns to its prior detail-view target
- **AND** the Settings row returns to its idle state

#### Scenario: Selecting a tree node while Settings is open closes Settings

- **WHEN** Settings is open in the right pane
- **AND** the user clicks a renderable tree node (instance, artifact, spec, section, or task)
- **THEN** the right pane swaps to that node's detail view
- **AND** the Settings row returns to its idle state

### Requirement: Proposal Title Extraction

The title of a change SHALL be extracted from its `proposal.md` as follows. The parser SHALL skip ignorable preamble at the top of the document: blank lines, one leading YAML frontmatter block (when the first content line is exactly `---`, through its closing `---`), and HTML comment blocks (`<!--` through `-->`, single- or multi-line). The first content line after the preamble SHALL yield a title only when it is a level-1 Markdown heading — a single `#` followed by whitespace and non-empty text after trimming leading whitespace. An optional case-insensitive `Proposal:` prefix SHALL be stripped from the heading text, and the result trimmed. Any other first content line — a deeper heading such as `## Why`, body text, or an unterminated preamble block — SHALL yield no title, and the parser SHALL NOT examine any further line of the document. A change with no extractable title SHALL continue to be labelled by its change ID wherever titles are displayed (sidebar rows, archive browser, dashboard). A missing or unreadable `proposal.md` SHALL yield no title.

#### Scenario: Title on the first line parses as before

- **WHEN** a `proposal.md` begins with `# Add User Auth` on line 1
- **THEN** the extracted title is "Add User Auth"
- **AND** a legacy `# Proposal: Add User Auth` first line also yields "Add User Auth"

#### Scenario: Title found below ignorable preamble

- **WHEN** a `proposal.md` opens with blank lines, a YAML frontmatter block, or HTML comments (in any combination), followed by `# Add User Auth`
- **THEN** the extracted title is "Add User Auth"

#### Scenario: Template-faithful proposal yields no title

- **WHEN** a `proposal.md` follows the spec-driven template and its first content line is `## Why`
- **THEN** no title is extracted (never "Why")
- **AND** the change's rows display its change ID

#### Scenario: Non-heading first content line yields no title

- **WHEN** the first content line after the preamble is body text, a deeper heading, or `#` without a following space
- **THEN** no title is extracted and no later line of the document is considered
- **AND** an h1 appearing only later in the body (for example inside a fenced code block) is never mistaken for the title

### Requirement: Archive Entrypoint in Sidebar Footer

The Archive entrypoint SHALL be rendered as a labeled row in the bottom region of the tree-navigation (left) pane, directly above the Settings entrypoint (see *Settings Entrypoint in Sidebar Footer*). The row SHALL contain an icon and the visible text label "Archive". In the collapsed sidebar only the icon SHALL be visible, with an accessible name and an "Archive" tooltip. The row SHALL remain visible regardless of the scroll position of the workspace tree above it.

Clicking the row SHALL toggle the right pane between its prior detail target and the **Archive view** (see the *Archive View* requirement in the `archive-browser` capability), preserving the same toggle semantics the Settings entrypoint uses: a second click while the Archive view is open returns the right pane to its prior detail target, and selecting a renderable tree node, opening Settings, or opening the Dashboard closes the Archive view.

The row SHALL convey its current state visually: when the Archive view is open in the right pane, the row SHALL render in an active treatment distinct from its idle state, mirroring the active-affordance vocabulary used by the Settings and Dashboard entrypoints.

The Archive entrypoint SHALL NOT be rendered as a floating button overlaying the master-detail surface, and SHALL NOT display a count badge — no archive content is computed until the view is opened.

#### Scenario: Archive row is visible in the sidebar footer

- **WHEN** the user opens the main window with the sidebar expanded
- **THEN** a row labeled "Archive" with an icon is rendered in the sidebar footer, above the "Settings" row
- **AND** no floating Archive button is rendered over the master-detail surface
- **AND** the Archive row displays no count badge

#### Scenario: Clicking the row opens the Archive view

- **WHEN** the user clicks the Archive row while the right pane is showing a detail target
- **THEN** the right pane swaps to the Archive view
- **AND** the Archive row renders in its active state

#### Scenario: Clicking the row again closes the Archive view

- **WHEN** the user clicks the Archive row while the Archive view is already open
- **THEN** the right pane returns to its prior detail target
- **AND** the Archive row returns to its idle state

#### Scenario: Selecting a tree node closes the Archive view

- **WHEN** the Archive view is open in the right pane
- **AND** the user selects a renderable tree node (instance, artifact, spec, section, or task)
- **THEN** the right pane swaps to that node's detail view
- **AND** the Archive row returns to its idle state

### Requirement: Workspace Tree Keyboard Navigation

The workspace tree SHALL be fully operable from the keyboard as a WAI-ARIA tree with a roving tabindex over its two levels: the tree occupies exactly one position in the window's Tab order, and within it a single current row carries focus, movable with the keyboard. Keyboard activation SHALL reuse the same selection contract as pointer clicks — a change row activated by keyboard navigates exactly as a click on it does, and a top-level row activated by keyboard is selected and opens the workspace file browser exactly as a click on it does. The rows the keyboard walks are every row of the tree, in rendered order: top-level rows, the other-repository rows among them (see *Other Repositories Section*), change rows and pull-request rows (see *Pull-Request Rows in the Workspace Tree*). A pull-request row activated by keyboard opens its pull request exactly as a click on it does, and an other-repository row activated by keyboard does nothing, as a click on it does nothing. A branch group (see *Workspace Row Ordering by Branch*) and the "Other repositories" label are not rows: they SHALL never take focus, be a typeahead target or be activated, and the roving focus SHALL pass over them. Switching between a change's artifacts is not a tree operation: it is done in the change header's tab strip, whose keyboard model *Artifact Tab Strip in the Change Header* defines.

#### Scenario: Tree is a single Tab stop with a roving current row

- **WHEN** the user presses Tab from the control preceding the tree (or Shift+Tab from the control following it)
- **THEN** focus lands on the tree's current row — the last row focused in this session, or the first visible row if none — rather than entering every row in sequence
- **AND** pressing Tab again moves focus out of the tree to the next control in the window's Tab order
- **AND** nothing inside a row is a Tab stop of its own, the link on a pull-request row's title in the browser skin included

#### Scenario: Arrow keys traverse visible rows

- **WHEN** the tree has focus and the user presses ArrowDown or ArrowUp
- **THEN** focus moves to the next or previous visible row in rendered order, crossing workspace boundaries, without wrapping at either end
- **AND** the newly focused row scrolls into view if it is outside the sidebar's viewport
- **AND** a branch group and the "Other repositories" label are passed over: focus moves from the row before one to the row after it

#### Scenario: Home and End jump to the extremes

- **WHEN** the tree has focus and the user presses Home or End
- **THEN** focus moves to the first or last visible row of the tree

#### Scenario: ArrowRight and ArrowLeft step between a top-level row and its rows

- **WHEN** the user presses ArrowRight on a top-level row with rows beneath it
- **THEN** focus moves to the first row beneath it, a change row or a pull-request row
- **WHEN** the user presses ArrowRight on a top-level row with no row beneath it, or on a change row or a pull-request row
- **THEN** focus does not move
- **WHEN** the user presses ArrowLeft on a change row or a pull-request row
- **THEN** focus moves to the row's top-level row
- **WHEN** the user presses ArrowLeft on a top-level row
- **THEN** focus does not move, and the rows beneath it stay shown

#### Scenario: Enter and Space activate the current row

- **WHEN** the user presses Enter or Space on a change row
- **THEN** the row is selected and the detail pane renders exactly what a pointer click on that row would render — the change's default artifact of its default instance
- **WHEN** the user presses Enter or Space on a pull-request row
- **THEN** the center pane shows that pull request at its address, exactly as a pointer click on that row would
- **WHEN** the user presses Enter or Space on a Repo group row or a non-git workspace row, with or without rows beneath it
- **THEN** the row is selected and the detail pane shows the workspace file browser, as a click would
- **AND** the rows beneath it stay shown
- **WHEN** the user presses Enter or Space on an other-repository row
- **THEN** nothing changes

#### Scenario: Debounced follow-focus opens content without per-keystroke reads

- **WHEN** keyboard focus comes to rest on a change row and remains there for a short settle delay (approximately 150 ms)
- **THEN** the detail pane renders that change's default artifact as if the row had been activated
- **WHEN** focus passes over change rows more quickly than the settle delay (for example while an arrow key is held down)
- **THEN** no intermediate change's artifact is loaded or rendered
- **WHEN** keyboard focus rests on a top-level row
- **THEN** the detail pane does not change
- **WHEN** keyboard focus rests on a pull-request row, for any length of time
- **THEN** the detail pane does not change and no request is sent to the pull request's provider

#### Scenario: First-letter typeahead

- **WHEN** the tree has focus and the user types a printable character
- **THEN** focus moves to the next visible row after the current one whose label starts with that character, comparing case-insensitively and wrapping past the end of the tree
- **AND** if no visible row label starts with that character, focus does not move

#### Scenario: Tree rows expose ARIA tree semantics

- **WHEN** the tree is rendered
- **THEN** the container exposes `role="tree"`, every row exposes `role="treeitem"` with `aria-level` of `1` for a top-level row and `2` for a change row or a pull-request row, no row exposes `aria-expanded`, the selected row exposes `aria-selected="true"`, and each top-level row's second-level rows are wrapped in a `role="group"` container
- **AND** every rendered row responds to activation and exposes no `aria-disabled`, except a pull-request row that cannot be opened because it has no web URL (see *Pull-Request Rows in the Workspace Tree*), which does not respond to activation and MAY expose `aria-disabled`
- **AND** a branch group and the "Other repositories" label expose no `role="treeitem"`

#### Scenario: Focus survives the focused row disappearing

- **WHEN** a tree refresh (for example a filesystem cache event or a provider refresh) removes the change row or the pull-request row that currently holds keyboard focus
- **THEN** focus falls back to that row's top-level row, rather than being lost to the document body

#### Scenario: Keyboard focus movement does not re-render the whole tree

- **WHEN** the user moves keyboard focus between rows
- **THEN** only the rows whose visual state changed re-render; unaffected subtrees are not re-rendered

### Requirement: Shell Keyboard Operability

The browsing shell around the tree SHALL be keyboard-operable: split-pane dividers MUST be focusable and resizable from the keyboard, the Settings and Archive panes MUST be dismissible with Escape, and every keyboard-focusable control in the shell MUST show a visible focus indicator when focused via keyboard, using the visual-identity spec's keyboard-focus recipe.

#### Scenario: Dividers resize from the keyboard

- **WHEN** a split-pane divider receives keyboard focus and the user presses ArrowLeft or ArrowRight
- **THEN** the adjacent pane resizes by a fixed step per keypress, respecting the same minimum-width limits as a pointer drag, and the divider exposes `role="separator"` with `aria-valuenow`, `aria-valuemin`, and `aria-valuemax` reflecting the current and permitted sizes

#### Scenario: Escape dismisses Settings and Archive

- **WHEN** the Settings pane or the Archive pane is open and the user presses Escape (with no text input focused that consumes it)
- **THEN** the open pane closes and the detail pane returns to what it previously displayed

#### Scenario: Focusable controls show visible keyboard focus

- **WHEN** any focusable control in the sidebar, archive view, graph rail, or settings view receives focus via keyboard
- **THEN** it renders a visible focus indicator per the visual-identity keyboard-focus recipe
- **AND** focus styles use `:focus-visible` so pointer clicks do not paint focus rings

### Requirement: Working-Tree Status Indicators

The tree pane SHALL surface git working-tree status for git-backed repositories
through two indicator families, leaving non-git (flat) workspaces unchanged.

On each repository node, when the repository's dirty rollup is set, the tree
SHALL render a whole-repo **dirty** indicator; when the repository additionally
has uncommitted specs, the tree SHALL render a **distinct** specs-uncommitted
indicator alongside it, so that an uncommitted source file is visually
distinguishable from an uncommitted spec. The two SHALL differ in shape and
not in colour alone: a ring for the dirty rollup, a dot in the warning ink for
uncommitted specs (a status dot, as *Outlined Chip Badges* in `visual-identity`
describes one), each large enough to read as a mark and exposed to
assistive technology by name. Both indicators SHALL be absent when the
repository is clean.

On each change-instance row, the tree SHALL state the instance's spec commit
state when it is `Modified` or `Untracked`, on the leading edge of the row's
line 2, after the divergence label where there is one (see *Two-Line Change-Row
Layout*). Its tooltip SHALL say what the one word means. The state SHALL be a plain label in the row's muted ink, with
no outline: the row's boxes are kept for identity and for what asks for action.
The label SHALL be led by the mark its repository row carries for
uncommitted specs, a dot in the warning ink, so the repository's dot is traced
to the row that causes it; the dot is decoration and the word carries the
meaning. A `Committed` instance SHALL render no such label.

#### Scenario: Repo with an uncommitted spec shows both rollup indicators

- **WHEN** a repository node renders and the repository has a worktree with an
  untracked or modified change directory
- **THEN** the node shows the whole-repo dirty indicator
- **AND** the node shows the distinct specs-uncommitted indicator

#### Scenario: Repo dirty only from non-spec files shows one indicator

- **WHEN** a repository is dirty solely from files outside `openspec/`
- **THEN** the node shows the whole-repo dirty indicator
- **AND** the node does not show the specs-uncommitted indicator

#### Scenario: Clean repo shows no indicators

- **WHEN** a repository and all its worktrees are clean
- **THEN** the repository node shows neither indicator

#### Scenario: Untracked instance shows a commit-state chip

- **WHEN** a change-instance row renders for a worktree whose copy of the change
  is untracked
- **THEN** the row shows an "untracked" commit-state label, with no outline,
  on the leading edge of its line 2
- **AND** the label's tooltip says the spec files are not yet committed

#### Scenario: Committed instance shows no commit-state chip

- **WHEN** a change-instance row renders for a worktree whose copy of the change
  is fully committed
- **THEN** the row shows no commit-state chip

#### Scenario: Flat workspace is unaffected

- **WHEN** a non-git (flat) workspace renders in the tree
- **THEN** no working-tree status indicators are shown for it

#### Scenario: The two rollup indicators differ in shape

- **WHEN** a repository is dirty and has uncommitted specs
- **THEN** its dirty indicator is a ring and its specs indicator a dot
- **AND** each has an accessible name saying which it is

#### Scenario: The spec-state label carries its repository's dot

- **WHEN** a change row shows "modified" or "untracked"
- **THEN** the word is led by a dot in the warning ink, the mark its repository row shows for uncommitted specs
- **AND** no other dot appears on a change row or a pull-request row

### Requirement: Artifact Reads Are Confined to Registered Workspaces

Reading an OpenSpec artifact's markdown SHALL be authorized only when the workspace it is read from is a registered (or registry-discovered) workspace, and a caller-supplied workspace that is not in the registry SHALL be refused rather than read, even when the requested path resolves to a real `openspec/changes/…` file on disk. This authorization SHALL be applied in addition to the existing path-traversal guard (which keeps the resolved file within the workspace's `openspec/changes/` subtree): the traversal guard bounds *where within a workspace* a read may reach, and this requirement bounds *which workspaces* may be read at all. The workspace SHALL be matched by its canonical path against the registry's known workspace folders using the same canonicalization the registry keys on, and the check SHALL be enforced at the shared application boundary so it holds for every frontend and transport that can read artifacts.

#### Scenario: An artifact read against an unregistered workspace is refused

- **WHEN** an artifact-read is requested for a workspace path that is not a registered or registry-discovered workspace
- **THEN** the read is refused with an error
- **AND** no file under that path is read, even if an `openspec/changes/.../<artifact>.md` file exists there

#### Scenario: An artifact read against a registered workspace succeeds

- **WHEN** an artifact-read is requested for a change in a registered workspace
- **THEN** the artifact's markdown is returned as before, subject to the existing path-traversal guard

#### Scenario: The confinement holds across transports

- **WHEN** an artifact-read is reached through the optional web command endpoint rather than the desktop command surface
- **THEN** the same registered-workspace requirement applies, because it is enforced at the shared application boundary

### Requirement: Wide Block Containment

No single block of a rendered artifact SHALL widen the document column or cause the detail pane to scroll horizontally. Every block-level element whose natural width exceeds the content column — a GFM table, a fenced code block, display mathematics, a diagram held at its legibility floor, or an image — SHALL be contained within its own bounds and SHALL scroll horizontally inside those bounds when its content cannot shrink to fit. The prose around such a block SHALL remain fixed in place while the block is scrolled.

Containment SHALL NOT introduce vertical clipping or a vertical scrollbar on the contained block: content that overhangs the block's line box vertically (a summation limit, a subscript, a descender) SHALL remain fully visible.

#### Scenario: A wide table scrolls within its own block

- **WHEN** an artifact contains a GFM table whose columns cannot fit the content column at their readable widths
- **THEN** the table scrolls horizontally within its own block
- **AND** the document column and the detail pane do not scroll horizontally
- **AND** the surrounding prose keeps its position while the table is scrolled

#### Scenario: A contained block never grows a vertical scrollbar

- **WHEN** an artifact contains display mathematics or a table contained by this requirement
- **THEN** the containing block shows no vertical scrollbar
- **AND** no vertical overhang of the content is clipped

### Requirement: Mermaid Diagram Rendering

In **workspace markdown** — change artifacts, archived artifacts and workspace file-browser previews — the detail pane SHALL render a fenced code block whose info string is `mermaid` as a graphical diagram rather than as syntax-highlighted source. Every fenced code block whose info string is not special-cased by this capability (`mermaid` here, `svg` in the *SVG Fence Rendering* requirement, `math` in the *Mathematical Notation Rendering* requirement) SHALL continue to render as syntax-highlighted source, unchanged. Diagram rendering is a client-side concern of the rich (WebView / browser) frontend bundle; the raw artifact markdown returned by the backend SHALL be unchanged, and the `terminal-ui` frontend, which cannot render SVG, SHALL continue to present `mermaid` fences as code text.

**Pull-request content** — a pull request's description, conversation and review-thread comments shown in the detail pane — SHALL draw no diagram: each `mermaid` fence in it SHALL render as its source, as plain unhighlighted text, because the diagram engine, while laying a diagram out, fetches any remote image its source declares, whatever the security level (see the *Pull-Request Content Is Untrusted* requirement in the `pull-request-viewer` capability). The rest of this requirement governs the diagrams drawn from workspace markdown.

A rendered diagram SHALL derive its colours and fonts from the application's design tokens (see the *Design Token Layer* and *Typography System* requirements in the `visual-identity` capability) so that it reads as part of the same surface as the surrounding prose in both the light and dark schemes. This obligation extends to colours the diagram engine derives on its own for values the application does not map explicitly: the application SHALL inform the engine of the active scheme so that every derived colour is derived in the direction of that scheme, rather than under an assumed light palette. Diagram text SHALL remain legible against every filled surface the engine draws — including alternating table-row fills such as entity-relationship attribute rows, whose fills SHALL come from the design tokens' surface colours. When the operating system colour scheme changes while a diagram is visible, the diagram SHALL re-render so its colours follow the active scheme.

A diagram whose natural width exceeds the detail pane's content width SHALL scale down to fit — but only to a **legibility floor**. With an authored diagram label size $$f_{\text{label}}$$ and a fit-to-pane scale $$s_{\text{fit}}$$, the diagram SHALL render at

$$s_{\text{render}} = \max\left(s_{\text{fit}},\ \frac{f_{\min}}{f_{\text{label}}}\right), \qquad f_{\min} = 10\,\text{px}$$

so rendered label text never falls below $$f_{\min}$$. A diagram held at the floor is wider than the pane and SHALL scroll horizontally within its own block per the *Wide Block Containment* requirement. Every successfully rendered diagram — scaled, floor-held, or natural size — SHALL remain openable in the maximized view described by the *Maximized Figure View* requirement.

A `mermaid` fence whose content is not valid diagram source SHALL degrade gracefully: the detail pane SHALL present the fence's raw source together with a quiet indication that the diagram could not be rendered, SHALL NOT blank or crash the pane, and SHALL NOT surface the diagram engine's own error graphic. The rest of the artifact SHALL render normally. Diagram rendering SHALL run under a strict security posture so that diagram source cannot inject active content (scripts or click-through handlers) into the application.

#### Scenario: A valid mermaid fence renders as a diagram

- **WHEN** an artifact contains a fenced code block with the `mermaid` info string and valid diagram source
- **THEN** the detail pane renders it as a graphical diagram
- **AND** the raw mermaid source text is not shown

#### Scenario: Other fenced code blocks are unaffected

- **WHEN** an artifact contains a fenced code block in another language (for example `rust` or `ts`)
- **THEN** it renders as syntax-highlighted source as before
- **AND** it is not treated as a diagram

#### Scenario: An invalid mermaid fence degrades to source

- **WHEN** an artifact contains a `mermaid` fence whose content is not valid diagram source
- **THEN** the detail pane shows the fence's raw source
- **AND** shows a quiet indication that the diagram could not be rendered
- **AND** the rest of the artifact still renders
- **AND** the diagram engine's default error graphic is not shown

#### Scenario: Diagrams follow the design tokens and colour scheme

- **WHEN** a diagram is rendered
- **THEN** its colours and font derive from the application's design tokens rather than the diagram engine's stock palette
- **AND** the diagram engine is informed of the active colour scheme, so colours it derives on its own follow that scheme
- **AND** when the operating system switches between light and dark while the diagram is visible, the diagram re-renders with the active scheme's tokens

#### Scenario: Entity-relationship attribute rows stay legible in the dark scheme

- **WHEN** an artifact contains an `erDiagram` fence whose entities carry attributes and the dark colour scheme is active
- **THEN** every attribute row's fill comes from the design tokens' surface colours
- **AND** the row text remains legible against its row fill
- **AND** no row renders as a near-white fill beneath near-white text

#### Scenario: Diagram source cannot inject active content

- **WHEN** a `mermaid` fence contains content that attempts to embed a script or a click-through handler
- **THEN** the rendered diagram contains no active content
- **AND** no script from the diagram source executes

#### Scenario: A moderately wide diagram scales down to fit

- **WHEN** an artifact contains a diagram whose natural width exceeds the pane's content width by less than the legibility floor allows
- **THEN** it is displayed scaled down to fit the pane, with no horizontal scrolling
- **AND** its rendered label text is no smaller than the legibility floor

#### Scenario: A very wide diagram stops shrinking at the legibility floor

- **WHEN** an artifact contains a diagram so wide that fitting the pane would render its label text below the legibility floor
- **THEN** the diagram renders at the floor scale instead of fitting the pane
- **AND** it scrolls horizontally within its own block while the pane and document column do not
- **AND** a control to open it in the maximized view is available on it

#### Scenario: A mermaid fence in pull-request content shows its source

- **WHEN** the detail pane shows a pull request whose description contains a `mermaid` fence of valid diagram source, one of whose nodes declares a remote image
- **THEN** the fence renders as its source, as plain unhighlighted text
- **AND** no diagram is drawn and no request is made for the image
- **AND** the same fence in a change artifact renders as a diagram

### Requirement: SVG Fence Rendering

The detail pane SHALL render a fenced code block whose info string is `svg` as an image rather than as syntax-highlighted source. Every fenced code block whose info string is not special-cased by this capability — including `xml` — SHALL continue to render as syntax-highlighted source, unchanged; the `mermaid` and `math` info strings remain governed by the *Mermaid Diagram Rendering* and *Mathematical Notation Rendering* requirements respectively. Image rendering is a client-side concern of the rich (WebView / browser) frontend bundle; the raw artifact markdown returned by the backend SHALL be unchanged, and the `terminal-ui` frontend, which cannot render SVG, SHALL continue to present `svg` fences as code text.

The fence body SHALL be presented through an image context (an `<img>` element whose source is derived from the fence body) so that active content is structurally impossible: scripts, event handlers, and references to external resources appearing in the fence body SHALL NOT execute or load. The renderer SHALL NOT inject the fence body into the host document's live DOM. This obligation holds at every displayed size, including within the maximized view.

The fence body SHALL be validated as an SVG document before display. A fence whose body is not well-formed SVG SHALL degrade gracefully: the detail pane SHALL present the fence's raw source together with a quiet indication that the image could not be rendered, SHALL NOT blank or crash the pane, and the rest of the artifact SHALL render normally. The same source fallback SHALL apply if the image context itself fails to load the derived source.

A valid fence body SHALL be normalized before display, and only in the following ways:

- A missing `xmlns` declaration on the root `svg` element SHALL be injected (it is mandatory for a standalone SVG document but routinely omitted by authors), and its absence alone SHALL NOT be treated as invalid SVG.
- When the root element lacks usable absolute `width` AND lacks usable absolute `height` — both must be missing or unusable, not merely one — but declares a `viewBox`, the width and height SHALL be derived from the viewBox extents at one user unit per CSS pixel; the displayed image SHALL be capped at the pane's content width while preserving its aspect ratio. When exactly one of `width` or `height` is authored and usable, both SHALL be left as authored: the image context SHALL derive the missing dimension from the viewBox ratio natively.
- When the root `svg` element does not already declare a `color`, the application's text design token (see the *Design Token Layer* requirement in the `visual-identity` capability) SHALL be set as the root's `color`, so that `currentColor` occurrences resolve to it through ordinary CSS inheritance within the image document; when the operating system colour scheme changes while such an image is visible, it SHALL re-render with the newly active token. A `color` the author declared — on the root or any descendant — SHALL take precedence, and the fence body SHALL NOT otherwise be rewritten.

Colours the author wrote explicitly SHALL NOT be altered: the renderer SHALL NOT invert, matte, or otherwise repaint fence content for the active scheme beyond the root `color` injection above. When the SVG document contains a root-level `<title>` element, its text SHALL be used as the image's alternative text; otherwise a generic alternative text SHALL identify the image as an embedded SVG.

A rendered image SHALL be openable in the maximized view described by the *Maximized Figure View* requirement, so that an image capped at the pane's content width remains legible.

#### Scenario: A valid svg fence renders as an image

- **WHEN** an artifact contains a fenced code block with the `svg` info string and a well-formed SVG body
- **THEN** the detail pane renders it as an image
- **AND** the raw SVG source text is not shown

#### Scenario: Other fenced code blocks are unaffected

- **WHEN** an artifact contains a fenced code block in another language (for example `xml` or `rust`)
- **THEN** it renders as syntax-highlighted source as before
- **AND** it is not treated as an image

#### Scenario: An invalid svg fence degrades to source

- **WHEN** an artifact contains an `svg` fence whose body is not well-formed SVG
- **THEN** the detail pane shows the fence's raw source
- **AND** shows a quiet indication that the image could not be rendered
- **AND** the rest of the artifact still renders

#### Scenario: Fence content cannot inject active content

- **WHEN** an `svg` fence body contains a script element, an event-handler attribute, or a reference to an external resource
- **THEN** no script executes and no external resource is fetched
- **AND** the fence body is not inserted into the host document's live DOM

#### Scenario: A naïve fence still renders correctly

- **WHEN** an `svg` fence body omits the `xmlns` declaration and declares only a `viewBox` with no `width` or `height`
- **THEN** it renders as an image sized from the viewBox extents
- **AND** it is not treated as invalid SVG

#### Scenario: currentColor follows the active colour scheme

- **WHEN** an `svg` fence body uses `currentColor` for fills or strokes without declaring its own `color`
- **THEN** those fills and strokes render with the application's text design token
- **AND** when the operating system switches between light and dark while the image is visible, it re-renders with the newly active token
- **AND** colours the author wrote explicitly — including `currentColor` resolved under an author-declared `color` — are unchanged in both schemes

#### Scenario: A rendered image offers the maximized view

- **WHEN** an artifact contains an `svg` fence that renders as an image
- **THEN** a control to open it in the maximized view is available on it
- **AND** the image's inline size and aspect ratio are unchanged by the presence of that control

### Requirement: Maximized Figure View

A figure the detail pane has rendered successfully — a `mermaid` diagram (see the *Mermaid Diagram Rendering* requirement) or an `svg` image (see the *SVG Fence Rendering* requirement) — SHALL be openable in a **maximized view**: a surface presented above the entire application window in which that single figure can be enlarged, reduced, and moved. A fence that degraded to its source, and a diagram whose rendering has not yet completed, SHALL NOT offer the maximized view, because neither has a figure to show.

**Affordance.** Each maximizable figure SHALL present a control that opens the maximized view. The control SHALL be operable by keyboard as well as by pointer (see the *Shell Keyboard Operability* requirement). On a figure that is rendered below its natural size — scaled down to fit the pane, or held at the legibility floor of the *Mermaid Diagram Rendering* requirement — the control SHALL be visible at rest on every device, because a reduced figure is exactly the one whose reader needs the escape to full size. On a device that reports no hover capability it SHALL be rendered visibly at rest regardless, and on a device whose primary pointer is coarse it SHALL present an enlarged hit area, per the *Essential Controls Are Discoverable Without Hover* and *Interactive Targets Meet a Minimum Size on Coarse Pointers* requirements in the `touch-input` capability. The figure's inline presentation SHALL be unchanged by the presence of the control: a figure still fits the detail pane's width while reading (or scrolls within its block at the legibility floor), and the maximized view is an addition to that default rather than a replacement for it.

**Initial scale.** The maximized view SHALL open with the figure fully visible — scaled so that neither dimension exceeds the surface's content area, with the scale taken from whichever axis constrains it more. For a surface of extents $$W_v \times H_v$$ with padding $$p$$, displaying content of extents $$W_c \times H_c$$:

$$s_{\text{fit}} = \min\left(\frac{W_v - 2p}{W_c},\ \frac{H_v - 2p}{H_c}\right)$$

**Zoom.** The maximized view SHALL support continuous zoom by wheel and by two-contact pinch, and SHALL provide explicit controls to return to the fit scale and to display the figure at actual size. Zoom driven by a pointer gesture SHALL be anchored at that pointer: the point of the figure beneath the pointer SHALL remain beneath it as the scale changes. Scale SHALL be bounded — never reduced below the fit scale (or actual size, whichever is smaller) and never increased beyond a fixed ceiling — so the figure can neither be lost in the surface nor enlarged without limit.

**Pan.** While the figure exceeds the surface's content area it SHALL be movable by dragging, and dragging SHALL be driven by pointer input so that a mouse, a touch contact, and a pen all move it through the same path (see the *Drag Interactions Accept Pointer Input* requirement in the `touch-input` capability).

**Fidelity.** An enlarged figure SHALL be re-rendered at the size at which it is displayed, rather than by magnifying a fixed-resolution rendering of it. Enlarging SHALL NOT degrade a figure's sharpness, in either the diagram path or the image path.

**Security posture is preserved.** The maximized view SHALL NOT relax the rendering guarantees of either path. An `svg` fence SHALL continue to be presented through an image context and SHALL NOT be injected into the host document's live DOM at any scale, and a `mermaid` diagram SHALL continue to be rendered under the strict security posture its own requirement specifies. The maximized view SHALL offer no means of editing, exporting, or otherwise writing the figure, consistent with the *Read-Only Viewer* requirement.

**Colour scheme.** While the maximized view is open the figure SHALL follow the active colour scheme exactly as it does inline, re-rendering when the operating system switches between light and dark. That re-render SHALL preserve the current scale and position, so a scheme change does not displace what the reader is looking at.

**Dismissal.** The maximized view SHALL be dismissable by the Escape key, by an explicit close control, and by activating the surface outside the figure. Dismissal SHALL return the reader to the artifact with its scroll position unchanged. Escape SHALL dismiss only the maximized view: any Settings or Archive pane open behind it SHALL remain open, and a second Escape SHALL be required to dismiss that (see the *Archive Entrypoint in Sidebar Footer* and *Settings Entrypoint in Sidebar Footer* requirements).

**The maximized view is ambient view state.** It SHALL NOT be part of the Address, the URL, or navigation history (see the `view-routing` capability), consistent with how side-pane visibility is treated by the *Side-Pane Visibility Toggles* requirement. Navigating to a different artifact SHALL close it.

A change to the artifact's content on disk while the view is open SHALL also close it. The maximized view SHALL NOT continue to present a figure rendered from source the artifact no longer contains, and SHALL NOT re-open itself on the reader's behalf. Holding it open across a reparse would require identifying one figure within an artifact across an edit to that artifact — which this capability deliberately does not do, for the same reason the view carries no Address. Closing is the honest outcome: the artifact behind it has already updated in place per the *Reactive Updates from Filesystem* requirement, and the affordance to maximize the new figure is immediately available.

#### Scenario: A rendered diagram can be maximized

- **WHEN** the detail pane has rendered a `mermaid` fence as a diagram
- **THEN** a control to maximize that diagram is available on it
- **AND** activating the control opens the diagram in a surface above the application window
- **AND** the diagram is initially shown fully visible within that surface

#### Scenario: A rendered svg image can be maximized

- **WHEN** the detail pane has rendered an `svg` fence as an image
- **THEN** a control to maximize that image is available on it
- **AND** activating the control opens the image in the same maximized surface the diagram path uses

#### Scenario: A reduced figure shows its maximize control at rest

- **WHEN** the detail pane renders a diagram scaled below its natural size — fit to the pane or held at the legibility floor
- **THEN** the maximize control on that figure is visible without hovering or focusing it
- **AND** a figure rendered at its natural size continues to reveal the control on hover or keyboard focus

#### Scenario: A degraded fence offers no maximized view

- **WHEN** an artifact contains a `mermaid` fence whose content is not valid diagram source, or an `svg` fence whose body is not well-formed SVG
- **THEN** the fence's raw source is shown with its quiet indication as before
- **AND** no maximize control is offered on it

#### Scenario: Zoom is anchored at the pointer

- **WHEN** the reader zooms in with the pointer resting over a particular node of a maximized diagram
- **THEN** that node remains beneath the pointer as the scale increases
- **AND** the rest of the figure expands around it

#### Scenario: Scale is bounded at both ends

- **WHEN** the reader zooms out repeatedly in the maximized view
- **THEN** the figure stops reducing once it is fully visible and does not shrink further
- **AND** zooming in repeatedly stops at the maximum scale rather than continuing without limit

#### Scenario: An enlarged image stays sharp

- **WHEN** the reader enlarges a maximized `svg` image well beyond its inline size
- **THEN** the image is re-rendered at the displayed size
- **AND** it is not shown as a magnified low-resolution rendering

#### Scenario: An enlarged figure can be moved

- **WHEN** a maximized figure has been enlarged beyond the surface's content area
- **THEN** dragging it moves the visible region
- **AND** a mouse drag, a touch drag, and a pen drag each move it the same way

#### Scenario: Escape dismisses only the maximized view

- **WHEN** the Archive view is open, an artifact is rendered behind it, and a figure in that artifact has been maximized
- **THEN** pressing Escape closes the maximized view
- **AND** the Archive view remains open
- **AND** pressing Escape again closes the Archive view

#### Scenario: Maximizing does not change the address

- **WHEN** the reader maximizes a figure and then dismisses it
- **THEN** the Address, the URL, and the navigation history are unchanged throughout
- **AND** the artifact's scroll position is unchanged when the view is dismissed

#### Scenario: Navigating away closes the maximized view

- **WHEN** a figure is maximized and the reader selects a different artifact in the tree
- **THEN** the maximized view closes
- **AND** the newly selected artifact is rendered in the detail pane with no figure maximized

#### Scenario: A live edit closes the maximized view rather than showing superseded source

- **WHEN** a figure is maximized and the artifact's file changes on disk so that its content is reparsed
- **THEN** the maximized view closes
- **AND** it never displays a figure rendered from source the artifact no longer contains
- **AND** the artifact behind it shows the reparsed content with its maximize affordance available

#### Scenario: A scheme change preserves scale and position

- **WHEN** a diagram is maximized and enlarged, and the operating system switches between light and dark
- **THEN** the diagram re-renders with the active scheme's design tokens
- **AND** its scale and visible region are unchanged

#### Scenario: Maximizing preserves the image path's inertness

- **WHEN** an `svg` fence whose body contains a script element or an event-handler attribute is maximized
- **THEN** the fence body is still not inserted into the host document's live DOM
- **AND** no script executes and no external resource is fetched at any scale

### Requirement: Link Handling in Rendered Artifacts

A link click inside markdown rendered by the shared markdown renderer SHALL never navigate the application's webview, whether that markdown is **workspace markdown** — change artifacts, archived artifacts, and workspace file-browser previews alike — or **pull-request content**, a pull request's description, conversation and review-thread comments shown in the detail pane. Activation paths that bypass the renderer's click handling (such as the webview's native context menu or link drag-out) SHALL be denied by a shell-level navigation guard that permits only the application's own origin.

In workspace markdown, every anchor activation SHALL be intercepted and dispatched by link class, and any class without a defined behaviour SHALL be inert. The link classes, the opening rules and the authorization that follow govern workspace markdown only: pull-request content SHALL instead follow the *Pull-Request Content Is Untrusted* and *Desktop Link Opener* requirements of the `pull-request-viewer` capability, and none of its links SHALL reach this requirement's open operation.

An absolute link with an `http` or `https` scheme SHALL open in the system default browser, and a `mailto:` or `tel:` link SHALL open via the operating system's default handler, in each case leaving the application view unchanged.

A relative link to a non-markdown file SHALL be resolved against the directory of the markdown file being viewed — after stripping any fragment and query and percent-decoding the path exactly once — and opened with the operating system's default handler for the target's type; for an `.html` mockup that is the default browser, which resolves the mockup's sibling assets (stylesheets, scripts, images) itself. The target MAY live anywhere inside the authorized root; it is not confined to the change directory the linking artifact belongs to. This boundary is deliberately wider than the `openspec/changes/` subtree that confines artifact reads (see *Artifact Reads Are Confined to Registered Workspaces*): the open operation reads and returns no file content — its effect is limited to asking the OS to display an allow-listed document inside a folder the user brought into the application.

Opening SHALL be authorized at the shared application boundary before any opener is invoked:

- The root SHALL be authorized by the same rule that authorizes file browsing (see *Browsing Is Confined to Registered Workspaces* in the `workspace-file-browser` capability): a registered or registry-discovered workspace, or a repository main worktree accepted because a worktree of that repository is registered. An unauthorized root SHALL be refused before any path is resolved.
- The canonicalised target SHALL be contained within the canonicalised authorized root — so a `..` traversal (encoded or not) or a symlink pointing outside the root is refused rather than opened.
- The target SHALL match a case-insensitive allow-list of document types — initially `.html`, `.htm`, `.png`, `.jpg`, `.jpeg`, `.gif`, `.svg`, `.webp`, `.avif`, `.css`, `.pdf`, `.txt`, `.json`, `.csv` — and directories SHALL be refused. Executable and script targets are therefore never opened: following a link SHALL NOT be able to execute a file.

The frontend SHALL NOT hold a general open-URL or open-path capability. The only open operation reachable from workspace markdown is this validated one, and the one other open operation reachable from rendered content is `open_pull_request_link` (see the *Desktop Link Opener* requirement in the `pull-request-viewer` capability), which serves only the pull-request view (its content's links, its checks' links, and its provider's page once the pull request is no longer listed) and hands the platform opener nothing but an absolute `http` or `https` URL with a host.

Relative links to markdown files (matched case-insensitively) SHALL be inert in v1, reserved for future in-app navigation. Links with any other scheme (including `javascript:` and `file:`) SHALL be inert. A **fragment-only** link is dispatched by the `document-outline` capability's *Fragment Links Resolve Within the Document* requirement: it scrolls within the rendered document when its fragment names a heading, and fails quietly as a dangling link when it does not; it never navigates the application. Inert links SHALL carry a visual affordance distinguishing them from openable links, so a dead link reads as policy rather than breakage; a fragment link that resolves to a heading is not inert and SHALL NOT carry it.

A click whose target does not exist or is refused SHALL produce a quiet indication that the link could not be opened, SHALL NOT navigate or blank the pane, and SHALL leave the rendered artifact fully usable.

Opening files is a desktop-frontend concern; other frontends degrade per their own capability specs, and the raw artifact markdown returned by the backend is unchanged by this requirement.

#### Scenario: An external link opens in the system browser

- **WHEN** the user clicks a link with an `http` or `https` URL in a rendered artifact
- **THEN** the URL opens in the system default browser
- **AND** the application view does not navigate away

#### Scenario: A relative HTML mockup link opens externally

- **WHEN** a change's `proposal.md` contains a relative link to `./mockups/login.html` and that file exists
- **THEN** clicking the link opens the mockup via the operating system's default handler for HTML
- **AND** the detail pane still shows the rendered proposal

#### Scenario: A mockup outside the change directory opens

- **WHEN** an artifact links to an `.html` file that resolves inside the authorized root but outside the linking change's directory
- **THEN** clicking the link opens the file via the operating system's default handler

#### Scenario: A fragment- or query-suffixed file link opens the file

- **WHEN** an artifact links to `./mockups/login.html#hero` or `./mockups/login.html?v=2`, or to a target whose name is percent-encoded (such as `./my%20mockup.html`)
- **THEN** the underlying file resolves and opens as if linked plainly

#### Scenario: A link escaping the root is refused

- **WHEN** an artifact's relative link resolves outside the authorized root — via `..` traversal (plain or percent-encoded) or via a symlink inside the root whose target lies outside it
- **THEN** nothing is opened
- **AND** a quiet indication is shown that the link could not be opened
- **AND** the pane neither navigates nor blanks

#### Scenario: An executable or directory target is refused

- **WHEN** an artifact links to an executable or script file (such as `./run.sh`, `./setup.command`, or `./tool.exe`) or to a directory (including an `.app` bundle)
- **THEN** nothing is opened or executed
- **AND** a quiet indication is shown that the link could not be opened

#### Scenario: The open operation refuses an unauthorized root

- **WHEN** the open operation is invoked with a root that is neither a registered or registry-discovered workspace nor a repository main worktree accepted by the browsing rule
- **THEN** it is refused with an error before any path is resolved or opened

#### Scenario: A relative markdown link is inert

- **WHEN** the user clicks a relative link to a markdown file in a rendered artifact, regardless of extension casing (`./notes.md`, `./NOTES.MD`)
- **THEN** nothing opens and the application view does not change

#### Scenario: A script-scheme link is inert

- **WHEN** a rendered artifact contains a link with a `javascript:` or `file:` href
- **THEN** clicking it executes nothing, opens nothing, and does not navigate the webview

#### Scenario: Bypassing the click handler cannot navigate the app

- **WHEN** a link is activated through a path that bypasses the renderer's click handling — the webview context menu's open-link action, or dragging the link
- **THEN** the application webview does not navigate away from the app UI

#### Scenario: A dangling link fails quietly

- **WHEN** the user clicks a relative link whose target file does not exist
- **THEN** a quiet indication is shown that the link could not be opened
- **AND** the rendered artifact remains fully usable

#### Scenario: A fragment link scrolls within the document

- **WHEN** the user clicks a fragment-only link whose fragment names a heading of the rendered artifact
- **THEN** the artifact scrolls to that heading
- **AND** the application view, the address and the history are unchanged

#### Scenario: Pull-request content follows its own link rules

- **WHEN** the detail pane in the desktop application shows a pull request whose description contains an `https` link and a `mailto:` link
- **THEN** activating the `https` link opens it in the system default browser through `open_pull_request_link`, not through this requirement's open operation
- **AND** activating the `mailto:` link opens nothing
- **AND** the application view does not navigate away

### Requirement: Mathematical Notation Rendering

The detail pane SHALL render mathematical notation as typeset formulas using double-dollar and fence delimiters only: a double-dollar-delimited expression (`$$…$$`) standing alone as its own paragraph — in either its single-line or multi-line block form — SHALL render as display (block) mathematics, a double-dollar expression embedded within surrounding prose SHALL render as inline mathematics, and a fenced code block whose info string is `math` SHALL render as display mathematics rather than as syntax-highlighted source. A single-dollar-delimited span (`$…$`) SHALL NOT be treated as mathematics: it SHALL render as literal text, dollar signs included, so prose that mentions dollar amounts can never be silently consumed and re-typeset as a formula. Mathematics rendering is a client-side concern of the rich (WebView / browser) frontend bundle; the raw artifact markdown returned by the backend SHALL be unchanged, and the `terminal-ui` frontend SHALL continue to present mathematical source as plain text.

Dollar delimiters SHALL NOT be recognised inside code spans or fenced code blocks (other than the `math` fence itself), so a literal dollar sign in backticked text — for example a `\\wsl$\<distro>` path — is never parsed as mathematics. A dollar sign with no valid closing delimiter SHALL render as a literal dollar sign.

Inline mathematics SHALL render at a size visually harmonized with the surrounding prose: the rendering engine's default enlargement relative to the surrounding font SHALL be overridden so a formula sits on the same optical line as the words around it without inflating the line's height. Display mathematics SHALL NOT be vertically clipped by its own block: limits, subscripts, and descenders SHALL remain fully visible, and the block SHALL NOT display a vertical scrollbar. Display mathematics wider than the pane's content width SHALL scroll horizontally within its own block rather than widening the artifact (see the *Wide Block Containment* requirement).

Rendered mathematics SHALL inherit the surrounding text colour, so it follows the active colour scheme in both light and dark without any repainting or re-rendering machinery. Rendered mathematics SHALL carry a machine-readable representation (MathML) alongside the visual output so assistive technology can consume it. Rendering SHALL work without network access: the mathematics engine and its assets are part of the application bundle.

Invalid input SHALL degrade gracefully and locally: a double-dollar-delimited expression that is not valid mathematical source SHALL present its raw source in place with a quiet visual indication of the error, while the rest of the artifact renders normally; a `math` fence whose body cannot be rendered SHALL likewise present the fence's raw source with a quiet visual indication that the formula could not be rendered. Neither case SHALL blank or crash the pane.

Mathematics rendering SHALL run under a non-trusting posture so mathematical source cannot inject active content: commands that would emit hyperlinks, external references, or scripts (for example `\href`) SHALL NOT produce live links, fetch external resources, or execute.

#### Scenario: Inline math renders within prose via double dollars

- **WHEN** an artifact contains a double-dollar expression such as `$$O(n \log n)$$` embedded mid-sentence
- **THEN** the detail pane renders it as typeset inline mathematics flowing with the surrounding text
- **AND** the raw LaTeX source is not shown
- **AND** its rendered size sits with the surrounding prose rather than enlarged above it

#### Scenario: Display math renders as a block

- **WHEN** an artifact contains a double-dollar-delimited expression standing alone as its own paragraph (single-line or multi-line block form) or a fenced code block with the `math` info string
- **THEN** the detail pane renders it as display mathematics in its own block
- **AND** a formula wider than the pane's content width scrolls horizontally within that block without widening the artifact

#### Scenario: Prose dollar amounts are never mathematics

- **WHEN** an artifact contains prose with multiple single-dollar amounts, such as "the plan costs $50 per seat and $60 with add-ons"
- **THEN** the sentence renders exactly as written, dollar signs and spacing intact
- **AND** no part of it is typeset as mathematics

#### Scenario: Display math is never vertically clipped

- **WHEN** an artifact contains display mathematics with under-limits or deep subscripts, such as a summation with a bound beneath it
- **THEN** every limit, subscript, and descender is fully visible
- **AND** the block shows no vertical scrollbar

#### Scenario: Dollar signs in code are never math

- **WHEN** an artifact contains dollar signs inside a code span or a fenced code block in another language — for example `` `\\wsl$\Ubuntu\home` `` or `` `releases/${tag}.md` ``
- **THEN** they render as literal dollar signs, unchanged
- **AND** a dollar sign in prose with no valid closing delimiter renders as a literal dollar sign

#### Scenario: Invalid inline math degrades in place

- **WHEN** an artifact contains a double-dollar-delimited expression whose content is not valid mathematical source
- **THEN** the detail pane presents that expression's raw source in place with a quiet indication of the error
- **AND** the rest of the artifact still renders normally

#### Scenario: An invalid math fence degrades to source

- **WHEN** an artifact contains a `math` fence whose body cannot be rendered
- **THEN** the detail pane shows the fence's raw source
- **AND** shows a quiet indication that the formula could not be rendered
- **AND** the rest of the artifact still renders

#### Scenario: Math source cannot inject active content

- **WHEN** a mathematical expression attempts to emit a hyperlink, an external reference, or a script (for example via `\href`)
- **THEN** the rendered output contains no live link and no active content
- **AND** no external resource is fetched and no script executes

#### Scenario: Math follows the colour scheme

- **WHEN** rendered mathematics is visible and the operating system switches between light and dark
- **THEN** the mathematics renders with the active scheme's surrounding text colour in both schemes

### Requirement: Change-Row Favorite Toggle

Exactly two row types are **favoritable rows**: the logical-change row, whatever its rendered instance count, and the flat-workspace change row. A merged row carries its change's toggle too (see *Merged Change and Pull-Request Row*). A favorite always attaches to the change, never to one worktree's instance, and no row stands for one instance. Every favoritable row SHALL render a favorite toggle (a star glyph) in a reserved slot on the row's primary line: at the line's extreme trailing edge on a two-line row, after any meta that line carries, and before the status on a one-line row, so the row's time ends on the edge every other row's does (see *Two-Line Change-Row Layout*). Because the slot is reserved, revealing or hiding the star SHALL NOT shift any other row content.

The toggle SHALL present two visual states: while the change is not a favorite, an outline star in the faint ink colour (`--text-faint`) that is hidden at rest and revealed while the row is hovered or holds the tree's roving focus; while the change is a favorite, a solid star in the accent ink (`--accent`) that is always visible — at rest, on hover, and while the row is selected. The filled star carries no glow and is the sole indicator of favorite status; no other badge, label, or row treatment conveys it. (The solid accent star is sanctioned by the *Accent Color* and *Outlined Chip Badges* censuses in the `visual-identity` capability, as modified by this change.)

On a device that reports no hover capability, the outline star SHALL be visible at rest rather than hidden, because neither hover nor the keyboard chord below is available to reveal it (see the *Essential Controls Are Discoverable Without Hover* requirement in the `touch-input` capability). Its reserved slot SHALL continue to prevent any other row content from shifting.

Activating the toggle SHALL flip the change's favorite state and SHALL NOT select the row, change the tree's selected-node state, or alter the detail pane — a nested row control never triggers row selection. The toggle SHALL NOT join the tab order: the tree retains its roving-focus, single-Tab-stop keyboard model, and the toggle itself is never focusable. The nested button SHALL expose `aria-pressed` and an accessible label, and the favorite state SHALL additionally be conveyed at the treeitem level (in the row's accessible name or description), so assistive technology that flattens nested-control state still announces it. The toggle's own name SHALL NOT be part of the row's accessible name (see *Tree Row Accessible Names*).

Favorite state SHALL additionally be togglable by keyboard: Cmd+D (macOS) / Ctrl+D (Windows, Linux) toggles the favorite state of the focused favoritable row, with the same binding active in the served web UI, where it SHALL suppress the browser's native bookmark shortcut. The chord SHALL take precedence over first-letter typeahead: a keypress carrying the platform command modifier SHALL NOT move typeahead focus (see the *Workspace Tree Keyboard Navigation* requirement). When the focused row is not a favoritable row, the binding SHALL have no effect. The chord is the only way to the toggle from the keyboard, so the toggle's tooltip SHALL name it and a favoritable row SHALL announce it as its key shortcut.

#### Scenario: Hover reveals the outline star on a non-favorite row

- **WHEN** the pointer hovers a favoritable row whose change is not a favorite
- **THEN** an outline star appears in the reserved slot at the trailing edge of the row's primary line
- **AND** the star is not visible on that row at rest
- **AND** no other content on the row shifts when the star appears

#### Scenario: Outline star is visible at rest on a touch device

- **WHEN** the served web UI is loaded on a device that reports no hover capability
- **AND** a favoritable row's change is not a favorite
- **THEN** the outline star is visible on that row at rest
- **AND** activating it flips the change's favorite state
- **AND** no other content on the row is shifted by the star's presence

#### Scenario: Keyboard focus reveals the outline star

- **WHEN** a favoritable row whose change is not a favorite receives the tree's roving focus
- **THEN** the outline star is visible on that row
- **AND** the toggle itself is not focusable and the tree's single Tab stop is preserved

#### Scenario: Favorite rows show a persistent filled star

- **WHEN** a favoritable row's change is a favorite
- **THEN** the row renders a solid `--accent` star, with no glow, in its reserved trailing slot at rest, on hover, and while selected

#### Scenario: Toggling never selects the row

- **WHEN** the user clicks the star on a favoritable row while another node is selected
- **THEN** the change's favorite state flips
- **AND** the tree's selected node is unchanged
- **AND** the detail pane's contents are unchanged

#### Scenario: Instance child rows carry no star

- **WHEN** a logical change lives in several worktrees
- **THEN** its one row renders the favorite toggle for the logical change
- **AND** no row or control stands for one instance's favorite

#### Scenario: Cmd/Ctrl+D toggles the focused change row

- **WHEN** a favoritable row has keyboard focus
- **AND** the user presses Cmd+D (macOS) / Ctrl+D (Windows, Linux)
- **THEN** that change's favorite state flips
- **AND** focus and selection are unchanged
- **AND** typeahead does not move focus in response to the chord's letter

#### Scenario: Cmd/Ctrl+D elsewhere is inert

- **WHEN** a non-favoritable row (an artifact, section, task, capability spec, instance, or top-level row) has keyboard focus
- **AND** the user presses Cmd+D (macOS) / Ctrl+D (Windows, Linux)
- **THEN** no favorite state changes anywhere in the tree

#### Scenario: The star sits before the status on a one-line row

- **WHEN** a favoritable row is a one-line row
- **THEN** the toggle's slot follows the title and precedes the progress meter and the time
- **AND** the row's time ends on the edge a two-line row's time ends on

#### Scenario: The chord is discoverable

- **WHEN** the pointer rests on a row's favorite toggle
- **THEN** its tooltip names Cmd/Ctrl+D

### Requirement: Favorite-First Change Ordering

The tree SHALL order favorites first, then other changes, preserving name order within each partition. A flat workspace SHALL display that order directly. Under a repository, the first change in that order sets its group's position, and changes within each group follow the same order. This keeps a group's rows together even when a later group contains a favorite. The filled star SHALL be the only favorite indicator; the partition adds no divider, header or count row.

This ordering governs the favoritable rows of the tree pane only. It SHALL NOT reorder top-level rows, pull-request rows (whose order *Workspace Row Ordering by Branch* states), instance child rows (which keep their existing order), artifact nodes (fixed order per the *Workspace Tree Hierarchy* requirement), the Archive view (date-ordered), or the Dashboard's feeds. The terminal frontend is outside this capability and keeps the shared core's order.

#### Scenario: Favorite changes float to the front of their group

- **WHEN** a Repo group contains changes `alpha`, `mid`, and `zulu` in one branch group, and `zulu` is a favorite
- **THEN** the group renders its change rows in the order `zulu`, `alpha`, `mid`
- **AND** no divider or header row separates `zulu` from `alpha`

#### Scenario: Name order is preserved within each partition

- **WHEN** a flat workspace, or one branch group of a Repo group, contains favorites `delta` and `bravo` and non-favorites `charlie` and `alpha`
- **THEN** the rows render in the order `bravo`, `delta`, `alpha`, `charlie`

#### Scenario: Unfavoriting returns a row to its name-order slot

- **WHEN** the user removes the favorite state from a floated change row
- **THEN** the row re-renders in its name-order position among the non-favorite rows of its branch group, or of its flat workspace

#### Scenario: Ordering applies per group, not across groups

- **WHEN** changes are favorites in two different top-level groups
- **THEN** each group floats only its own favorites to its own front
- **AND** the order of the top-level rows themselves is unchanged

#### Scenario: A favorite floats its branch group

- **WHEN** a Repo group holds the changes `alpha` and `mid` in the branch group `one` and the change `zulu` in the branch group `two`, and `zulu` is a favorite
- **THEN** the branch group `two` renders before the branch group `one`
- **AND** within `one` the rows render in the order `alpha`, `mid`

#### Scenario: A branch group keeps its changes together

- **WHEN** a Repo group holds the favorite `bravo` and the non-favorite `alpha` in the branch group `one`, and the favorite `delta` in the branch group `two`
- **THEN** the change rows render in the order `bravo`, `alpha`, `delta`
- **AND** `alpha` precedes the favorite `delta` because it shares `bravo`'s branch group

### Requirement: Favorite Identity and Persistence

A favorite SHALL be keyed on the logical change's position-independent identity: for a repo-group change, the repository identity plus the change directory name; for a flat-workspace change, the workspace identity plus the change directory name. The favorite SHALL therefore be unaffected by singleton↔multi-instance promotion, by which worktrees currently host the change, and by tree position.

Favorite state SHALL persist across application restarts in application settings, alongside the collapse-state overrides — never inside any workspace's `openspec/` tree. A settings file written by a version predating this feature SHALL load cleanly with an empty favorites set. Writes SHALL be coalesced so rapid toggling does not write a settings file per intermediate state, and the persisted state eventually reflects the final toggled positions.

A persisted favorite whose change is not currently rendered — because the change is archived, its workspace is unregistered, or no change by that name exists — SHALL be inert: it is ignored while unmatched and applies again if a matching change reappears. The application is not required to garbage-collect inert entries. Favorite state is ambient view preference: it SHALL NOT be part of the Address, the URL, or navigation history, and navigating SHALL NOT change any favorite.

In the served web UI, favorite state is backed by the serving machine's application settings, shared with the desktop app and every connected client of that machine, consistent with how the collapse-state overrides behave. A concurrently connected client reflects another client's toggle the next time it loads the tree (for example a page reload); no push update or same-session convergence is required.

#### Scenario: Favorites survive a restart

- **WHEN** the user favorites a change and quits and relaunches the application
- **THEN** the change renders as a favorite, floated to the front of its group, without further user action

#### Scenario: Favorite survives singleton-to-multi promotion

- **WHEN** a favorited singleton logical change gains a second worktree instance
- **THEN** the resulting multi-instance disclosure parent row renders as a favorite
- **AND** removing all but one instance leaves the flattened row still a favorite

#### Scenario: Favorite goes inert on archive and returns on reappearance

- **WHEN** a favorited change is archived on disk
- **THEN** the change leaves the tree (per the *Workspace Tree Hierarchy* requirement) and its favorite entry has no visible effect
- **AND** when a change with the same identity is active again, its row renders as a favorite

#### Scenario: Pre-feature settings file loads cleanly

- **WHEN** the application starts against a settings file with no favorites field
- **THEN** settings load successfully
- **AND** the tree renders with no favorites and all other persisted preferences intact

#### Scenario: Rapid toggling coalesces writes

- **WHEN** the user toggles the same change's favorite state several times in rapid succession
- **THEN** the persisted state eventually reflects the final position
- **AND** the application does not write a settings file for every intermediate state

#### Scenario: Web clients share the serving machine's favorites

- **WHEN** a change is favorited in the desktop app on the serving machine
- **AND** a browser client subsequently loads the served web UI
- **THEN** the web tree renders that change as a favorite, floated to the front of its group

#### Scenario: Navigation does not alter favorites

- **WHEN** the user follows any address, including Back/Forward
- **THEN** no favorite state changes
- **AND** no favorite state appears in the address

### Requirement: Change Identity Header in the Detail Pane

While the detail pane's target is an OpenSpec artifact, the pane SHALL render a **change header** above the artifact's markdown, naming the change the artifact belongs to and carrying the change's navigation. The header applies to the artifact target only: the commit detail view, the Dashboard, the workspace file browser, and the Settings view each carry their own header and SHALL be unaffected. The **Archive reader** renders this same header, in a read-only form, as the `archive-browser` capability's *Read-Only Artifact Navigation* requirement specifies; it carries no header of its own.

**Rows.** The header is composed of stacked rows in a fixed order: the **identity row** this requirement defines; then the **instance switcher** (see *Instance Switcher in the Change Header*), rendered only when the change has more than one rendered instance; then the **artifact tab strip** (see *Artifact Tab Strip in the Change Header*). In the read-only form a leading row precedes the identity row, carrying the control that returns to the archive listing together with the archived change's date and title. Every row lies inside the single sticky, measured element this requirement's *Persistence while reading*, *Clearance* and *Anchoring* clauses describe, so those clauses bind the whole header and a scroll anchor clears all of it.

**Content.** The header SHALL display the change's **directory name** — the `openspec/changes/<name>` folder name, which is the identifier a user hands to external tooling — rendered verbatim and in full, with no truncation, ellipsis, or transformation. It SHALL NOT substitute the change's `proposal.md` title, which the tree already shows (see *Two-Line Change-Row Layout*) and which is not the change's filesystem identity. Following the name, the header SHALL show the owning worktree's branch as an outlined chip (per *visual-identity → Outlined Chip Badges*). When the artifact belongs to a flat (non-git) workspace, or the worktree's branch is otherwise not known, no chip SHALL be rendered and the header SHALL show the name alone. An **archived** change SHALL render no chip: it has no live worktree, and the worktree path its artifact is read from routinely hosts other, active changes whose branch was never the archived change's.

**Branch chip colour.** The branch chip SHALL be **tinted to the owning workspace's palette colour** — chip text and border rendered in a contrast-safe (≥4.5:1) shade of that colour — so the artifact under the header reads as belonging to the workspace it came from. The workspace whose colour applies is the one owning the worktree the artifact was read from, which is the same worktree whose branch the chip names; no other workspace's colour SHALL be substituted. When the owning workspace has no configured palette colour, the chip SHALL render in the neutral ink it renders in today, and SHALL NOT fall back to an arbitrary or derived colour.

The tree omits branch headings and change-row branch chips (see the *Workspace Row Ordering by Branch* and *Two-Line Change-Row Layout* requirements), so the tree holds no chip for the header's chip to agree with. The header's chip and an instance-switcher chip naming the same branch of the same change SHALL render **identically** — the same tint, weight, and treatment (see *Instance Switcher in the Change Header*). The two are visible simultaneously, so a single value SHALL NOT be presented two ways. This equivalence is a property of the rendered result and SHALL hold for every palette colour and for the untinted case, so that changing how one of them renders the chip cannot leave the other behind.

**Last changed.** The header SHALL report **when the artifact currently rendered last changed**, as an interval elapsed since that moment, expressed in relative terms (for example `just now`, `9m ago`, `12d ago`) rather than as an absolute clock time. The detail pane is already refreshed live (see *Reactive Updates from Filesystem*), so this value does not report whether the view is current; it reports how long the artifact has stood.

The label SHALL use the **same relative-time vocabulary** as every other surface in the application that presents an elapsed time — the tree's change-row modification time (see *Two-Line Change-Row Layout*) and the Dashboard's relative archive time (see the `dashboard` capability). The header and the tree are visible simultaneously and routinely describe the same change, so one kind of value SHALL NOT be spelled two ways on one screen. This equivalence is a property of the rendered result and SHALL hold at every tier of the vocabulary, so that changing how one surface words an interval cannot leave the others behind.

The value SHALL be the modification time of **the artifact's own file** — not of the change's directory, and not of any sibling artifact. A write to `tasks.md` SHALL NOT be reported as a change to the `proposal.md` on screen, because the two are edited independently and reporting the directory's newest write would be wrong in exactly the case a reader is most likely to be watching.

Where **no** modification time is available for the artifact's file, the header SHALL render no label at all, and SHALL NOT substitute a default, derived, or epoch time in its place. The artifact itself SHALL still be displayed: an unreadable timestamp is not a failed read, and a reader SHALL NOT lose the document because the application could not date it. This mirrors the branch chip, which is likewise absent rather than defaulted when there is no branch to name.

The value SHALL be a filesystem modification time, and the header SHALL claim no more of it than that. Any operation that writes the file sets it, including a clone, a checkout, or a branch switch — so on a freshly cloned repository every artifact SHALL report having last changed at the time of that clone, regardless of when it was genuinely edited. This SHALL hold **uniformly for every artifact**, active and archived alike: no class of artifact SHALL substitute a different source for this value, because the property belongs to modification times in general and not to any one class, and an exception carved for one class would imply the others are trustworthy in a way they are not.

The label SHALL **advance without user action** for as long as the artifact remains on screen, so a reader who has not navigated away is never shown an interval that stopped counting when the pane was painted. It SHALL be updated at a cadence no finer than the smallest unit it displays. An elapsed interval that would be negative — a file whose modification time lies in the future, which clock skew, restored archives, and network filesystems all produce — SHALL be presented as the present moment rather than as a future time. Whatever advances the label SHALL NOT outlive the artifact it described.

The label SHALL occupy a **constant width**, sized to the widest text it can display, so that neither its advancing nor a change of unit alters the layout of the header. The change name shares a single flex row with the branch chip and yields to width pressure by re-wrapping mid-identifier; a label whose box changed size as it advanced would therefore re-lay-out the change name on a timer, unprompted. This is the same defect the *Confirmation* clause below forbids for a click-driven width change, arriving from a trigger the reader did not initiate at all.

**Copy on click.** The change name is a **control**. A single primary click on it SHALL place exactly that name on the clipboard. What is copied SHALL be the name alone — never the branch chip's text, never the last-changed label, and never any surrounding whitespace. The same click SHALL also select the name atomically, so the selection serves as immediate confirmation of exactly what was copied.

The application SHALL perform the clipboard write itself. (This supersedes the previous contract, under which the application performed no clipboard write and the user completed the copy with the platform's own gesture; that contract was adopted under constraints of the tree pane, which do not apply to the detail pane.) Where the asynchronous Clipboard API is not exposed — a non-loopback bind on a plain-HTTP origin is not a secure context, see the `web-ui` capability — the application SHALL still copy, using a synchronous copy over the selection it has just made. The two mechanisms SHALL NOT be chained such that a failure of the first is what triggers the second, because the synchronous mechanism is only permitted inside the originating user gesture and awaiting the asynchronous one ends it.

**Confirmation.** The header SHALL confirm the outcome. A successful copy SHALL be indicated visually and announced to assistive technology; a refused copy SHALL be distinguished from a successful one, and SHALL leave the name selected so the platform's own copy shortcut still completes the action. Confirmation SHALL NOT change the layout of the header — no label substitution, no added or removed glyph — because the name shares a flex row with the branch chip and may wrap, so any width change would move the row on every copy. Confirmation SHALL revert on its own, and SHALL NOT outlive the artifact it described.

**Keyboard.** The change name SHALL be reachable by keyboard as a single tab stop within the detail pane, SHALL expose an accessible name describing the copy action and the value, and SHALL be activated by Enter and by Space, performing the same copy as a click. It SHALL show the application's standard focus indicator. No global keyboard chord SHALL be introduced for this; in particular the platform's own copy shortcut SHALL retain its native meaning everywhere. The tree's roving-focus, single-Tab-stop model SHALL be unaffected.

**Persistence while reading.** The header SHALL remain visible while the artifact's content scrolls, so the change's identity is answerable at any scroll position rather than only at the top of the document.

**Clearance of the native titlebar strip.** In the native desktop window on macOS, a drag region spans the full width of the top of the window (see *visual-identity → macOS Hidden Inset Titlebar Layout*), and a press inside it enters window drag or zoom rather than reaching what is beneath. The header SHALL be positioned so that the change name lies **clear of that region**, so a click on the name copies it rather than starting a window drag, and a double-click does not toggle window zoom. That clearance SHALL hold at **every scroll position**, not only at scroll top. The header's own background SHALL continue to span the full pane width across the cleared area, so no document content is visible above the identity at any scroll position. The drag region SHALL be left intact: the area the header clears SHALL remain draggable, and no exception SHALL be carved out of it. This clearance is a property of the native window only; the served web UI renders no such region and SHALL receive no offset.

**Anchoring.** Because the header occupies the top of the pane's scroll port, scroll anchors (see *Outline Navigation* and *Fragment Links Resolve Within the Document* in the `document-outline` capability) SHALL account for its height: a heading scrolled to SHALL come to rest fully visible below the header, never underneath it. The height SHALL be taken from the rendered header rather than from a fixed constant, because the change name renders in full and therefore wraps at narrow pane widths — and because the macOS clearance changes that height. Any clearance SHALL therefore be inside the measured element.

**Placement.** The header SHALL be horizontally aligned with the artifact's prose column — sharing its width bound and horizontal origin — so it reads as heading the document rather than floating in the pane.

#### Scenario: Detail pane names the change it is rendering

- **WHEN** the user selects any artifact of a change in the tree
- **THEN** the detail pane displays that change's directory name above the rendered markdown
- **AND** the name is shown in full, with no truncation or ellipsis
- **AND** the name shown is the change's directory name, not its proposal title

#### Scenario: Branch appears as a chip beside the name

- **WHEN** the detail pane renders an artifact of a change in a git worktree on a named branch
- **THEN** the header shows that branch name as an outlined chip following the change name

#### Scenario: The branch chip carries the workspace's palette colour

- **WHEN** the detail pane renders an artifact of a change whose owning workspace has a configured palette colour
- **THEN** the branch chip's text and border render in a contrast-safe shade of that colour
- **AND** the colour is the one configured for the workspace owning the worktree the artifact was read from

#### Scenario: The branch chip stays neutral when no palette colour is configured

- **WHEN** the detail pane renders an artifact of a change whose owning workspace has no configured palette colour
- **THEN** the branch chip renders in the neutral ink it renders in today
- **AND** no colour is derived or substituted in place of the missing one

#### Scenario: The header chip and the tree chip agree

- **WHEN** the tree and the detail pane are both visible, and the pane's header shows the branch chip of a change that has a row in the tree
- **THEN** the tree shows no chip naming that branch
- **AND** where the header's instance switcher shows a chip naming the same branch, that chip and the identity row's chip render identically, in the same tint and treatment
- **AND** this holds for every palette colour and for a workspace with none configured

#### Scenario: A flat-workspace artifact shows no branch chip

- **WHEN** the detail pane renders an artifact of a change in a flat (non-git) workspace
- **THEN** the header shows the change's directory name alone
- **AND** no branch chip is rendered

#### Scenario: An archived change shows no branch chip

- **WHEN** the detail pane renders an artifact of an archived change
- **AND** the worktree path it was read from hosts active changes on a named branch
- **THEN** no branch chip is rendered
- **AND** that worktree's branch is not shown anywhere in the header
- **AND** no palette colour is applied, there being no chip to tint

#### Scenario: The header reports when the artifact last changed

- **WHEN** the detail pane renders an artifact whose file was last written some interval ago
- **THEN** the header displays that interval in relative terms
- **AND** the interval is measured from the modification time of that artifact's own file

#### Scenario: A sibling artifact's edit is not reported as this one's

- **WHEN** the detail pane is rendering a change's `proposal.md`
- **AND** `tasks.md` in the same change directory is written
- **THEN** the interval reported for the `proposal.md` on screen is unchanged
- **AND** it continues to reflect when `proposal.md` itself was last written

#### Scenario: The label advances while the reader stays on the artifact

- **WHEN** the detail pane has rendered an artifact and enough time passes for the reported interval to change
- **AND** the user has neither navigated away nor taken any action
- **AND** nothing on disk has changed
- **THEN** the displayed interval advances to reflect the time now elapsed

#### Scenario: A rewrite with identical bytes still updates the label

- **WHEN** the detail pane is rendering an artifact
- **AND** that artifact's file is rewritten with content identical to what is displayed, moving its modification time
- **THEN** the reported interval updates to reflect the new modification time
- **AND** the rendered document and the reading position are unchanged

#### Scenario: The advancing label never moves the change name

- **WHEN** the reported interval advances, including across a change of unit
- **THEN** the label occupies the same width as before
- **AND** the change name occupies the same width and wraps at the same points
- **AND** no element of the header changes position

#### Scenario: A modification time in the future is not shown as future

- **WHEN** the detail pane renders an artifact whose file carries a modification time later than the present
- **THEN** the header presents the artifact as having changed at the present moment
- **AND** no future interval is displayed

#### Scenario: The header and the tree word an interval the same way

- **WHEN** the tree and the detail pane are both visible, each showing a relative time
- **THEN** an interval of the same length is rendered in the same words on both
- **AND** this holds at every tier of the vocabulary

#### Scenario: An artifact with no readable modification time shows no label

- **WHEN** the detail pane renders an artifact whose file reports no usable modification time
- **THEN** the artifact's markdown is displayed as normal
- **AND** no last-changed label is rendered
- **AND** no default, derived, or epoch time is shown in its place

#### Scenario: An archived artifact reports its modification time like any other

- **WHEN** the detail pane renders an artifact of an archived change
- **THEN** the header reports that file's modification time under the same rule as an active change's
- **AND** no alternative source, such as the archive date in the directory name, is substituted

#### Scenario: The label stops when the artifact it described is gone

- **WHEN** the detail pane's artifact target changes or clears while the label is advancing
- **THEN** the label ceases to advance for the artifact that is no longer rendered
- **AND** no update is applied to a header describing a different artifact

#### Scenario: One click copies the whole name

- **WHEN** the user clicks once on the change name in the header
- **THEN** exactly that change name is placed on the clipboard
- **AND** the name is also selected, as confirmation of what was copied
- **AND** a successful copy is indicated and announced

#### Scenario: The copied value excludes the branch

- **WHEN** the user clicks once on the change name of a change whose branch chip is displayed
- **THEN** the clipboard contains the change name only
- **AND** the branch chip's text is not part of what was copied, nor of the selection

#### Scenario: The copied value excludes the last-changed label

- **WHEN** the user clicks once on the change name while the last-changed label is displayed
- **THEN** the clipboard contains the change name only
- **AND** the label's text is not part of what was copied, nor of the selection

#### Scenario: Copy works where the asynchronous clipboard API is unavailable

- **WHEN** the web UI is reached over a non-loopback bind on a plain-HTTP origin, where `navigator.clipboard` is not exposed
- **AND** the user clicks once on the change name
- **THEN** the name is still placed on the clipboard, by the synchronous mechanism over the selection
- **AND** no failure is reported to the user

#### Scenario: A refused copy leaves the value selected

- **WHEN** a copy is attempted and the clipboard write is refused
- **THEN** the failure is distinguished from a success, not reported as one
- **AND** the change name remains selected, so the platform's copy shortcut completes the action

#### Scenario: Confirming a copy does not move the header

- **WHEN** a copy succeeds and the header shows its confirmation
- **THEN** the change name occupies the same width as before the copy
- **AND** no element of the header changes position

#### Scenario: Keyboard copies without a chord

- **WHEN** the user moves focus to the change name and presses Enter or Space
- **THEN** the same copy occurs as for a click
- **AND** the focus indicator is visible on the name
- **AND** the platform's own copy shortcut retains its native meaning

#### Scenario: Identity survives scrolling a long artifact

- **WHEN** the user scrolls an artifact long enough that its first line leaves the viewport
- **THEN** the change-identity header remains visible

#### Scenario: An anchored section is not obscured by the header

- **WHEN** the user selects a section or task row that scrolls the artifact to that anchor
- **THEN** the anchored section or task comes to rest fully visible
- **AND** it is not positioned underneath the change-identity header, at any header height

#### Scenario: The change name is clickable in the native macOS window

- **WHEN** the application runs in the native window on macOS, where the titlebar drag region covers the top of the window
- **AND** the user clicks once on the change name
- **THEN** the name is copied
- **AND** the window does not begin a drag
- **AND** a double-click on the name does not toggle window zoom

#### Scenario: Clearance holds while the artifact is scrolled

- **WHEN** the application runs in the native window on macOS and the artifact is scrolled to any position
- **THEN** the change name remains clear of the titlebar drag region and remains clickable
- **AND** no document content is visible above the header

#### Scenario: The titlebar drag region keeps working

- **WHEN** the application runs in the native window on macOS
- **AND** the user presses in the top 32px of the window over the detail pane, outside the change name
- **THEN** the window enters native drag mode exactly as it does elsewhere along the strip

#### Scenario: The served web UI takes no titlebar offset

- **WHEN** the web UI is served in a browser, which renders no titlebar drag region
- **THEN** the header takes no clearance offset
- **AND** the identity sits at the top of the pane

#### Scenario: Non-artifact targets are unaffected

- **WHEN** the detail pane renders the Dashboard, a commit's detail view, the workspace file browser, the Archive view, or the Settings view
- **THEN** no change-identity header is rendered over it
- **AND** each of those views keeps the header it renders today

### Requirement: Artifact Tab Strip in the Change Header

While the detail pane's target is an OpenSpec artifact, the change header (see *Change Identity Header in the Detail Pane*, *Rows*) SHALL render a **tab strip** offering the change's artifacts, in the fixed order Proposal, Design, Tasks, then one tab per capability spec in listing order. Only artifacts **present on disk** for the rendered instance SHALL be offered: an absent artifact has no tab, dimmed or otherwise, so the strip never offers a control that cannot render. Presence is taken from the same aggregation the tree reads (`ChangeData.artifacts`), and the strip SHALL re-derive when that aggregation refreshes, so a tab appears when its file appears. In the read-only form, presence is the on-demand status the `archive-browser` capability determines for the selected copy.

The **active tab** is the artifact the current address names. Activating a tab is a **navigation**: it SHALL form the artifact address for that artifact in the same instance and navigate to it, so history, deep links and reader windows treat it exactly as a tree click was treated (see *History Entry Discipline* in the `view-routing` capability — one entry per artifact shown). When the file behind the active tab vanishes, the tab SHALL remain active while the document view reports the document missing (see *A Vanished Document Is Reported, Not Followed* in `reader-window`); the strip SHALL NOT switch tabs on the reader's behalf.

The **Tasks tab** SHALL carry the change's task progress in its trailing slot: the task-progress meter (per *Task Progress Meter* in `visual-identity`) while at least one task is incomplete, the completion ✓ glyph when every task is complete, and neither when the change parses no tasks — the same rule the change row applies, fed by the same counts, so the two never disagree on one screen.

**Keyboard.** The strip SHALL be a WAI-ARIA tab list with **manual activation**: it occupies one position in the pane's Tab order, focus moves among tabs with ArrowLeft, ArrowRight, Home and End without changing what is shown, and Enter or Space activates the focused tab. Each tab exposes `role="tab"` with `aria-selected` reflecting whether it is active; the strip exposes `role="tablist"`. Automatic activation is deliberately not used, because activation navigates and a history entry per traversed tab would make Back useless.

#### Scenario: Only present artifacts are offered

- **WHEN** the detail pane renders an artifact of a change that has a proposal, tasks and two capability specs but no design
- **THEN** the strip offers Proposal, Tasks and the two specs, in that order
- **AND** no Design tab is rendered

#### Scenario: Activating a tab navigates

- **WHEN** the user activates the Tasks tab while the proposal is shown
- **THEN** the detail pane renders the change's tasks
- **AND** a subsequent back gesture returns to the proposal

#### Scenario: The Tasks tab carries progress

- **WHEN** the change has at least one incomplete task
- **THEN** the Tasks tab shows the task-progress meter
- **WHEN** every task is complete
- **THEN** the Tasks tab shows the completion ✓ and no meter
- **WHEN** the change parses no tasks
- **THEN** the Tasks tab shows neither

#### Scenario: A newly written artifact gains a tab

- **WHEN** the detail pane renders a change's proposal and a `design.md` is then written into the change directory
- **THEN** the strip offers a Design tab once the aggregation refreshes
- **AND** the proposal remains shown

#### Scenario: Arrow keys move focus without navigating

- **WHEN** the strip has focus on the Proposal tab and the user presses ArrowRight twice
- **THEN** focus rests on the third tab
- **AND** the proposal is still shown and no history entry was created
- **WHEN** the user then presses Enter
- **THEN** the detail pane navigates to the focused tab's artifact

#### Scenario: The read-only form derives tabs from the selected copy

- **WHEN** the archive reader renders an archived change whose selected copy has a proposal and one spec on disk
- **THEN** the strip offers Proposal and that spec only

### Requirement: Instance Switcher in the Change Header

When the change the detail pane is rendering has **more than one rendered instance** (see *Workspace Tree Hierarchy*), the change header SHALL render an **instance switcher** row between the identity row and the tab strip, offering one control per rendered instance. When the change has exactly one rendered instance, no switcher row SHALL be rendered and no space reserved for it.

Each instance's control SHALL be labelled by its worktree folder basename, followed by the instance's branch as an outlined chip tinted exactly as the identity row's chip is (see *Change Identity Header in the Detail Pane*, *Branch chip colour*) — the basename alone when the branch is not known — and by its divergence label when it has one (see *Per-Instance Divergence Label*). The control for the instance currently rendered SHALL be marked as selected and exposed as such to assistive technology.

Activating an instance's control is a **navigation** to the same artifact kind (and capability) in the chosen instance, with the address carrying the instance segment per *Shortest Unambiguous Address* in the `view-routing` capability. When the chosen instance does not hold that artifact, the navigation SHALL open the chosen instance's default artifact instead (see *Workspace Tree Hierarchy*), never a read error.

In the **read-only form** the switcher offers the archived change's **copies**, labelled as *Copy Selection Within an Opened Archived Change* in the `archive-browser` capability specifies, with no branch chip and no divergence label; it renders as a plain label when there is one copy, as that requirement already demands.

#### Scenario: A singleton change shows no switcher

- **WHEN** the detail pane renders an artifact of a change with exactly one rendered instance
- **THEN** the header contains no instance switcher row

#### Scenario: A multi-instance change names each instance

- **WHEN** the detail pane renders an artifact of a change hosted in two worktrees on different branches, one of which is diverged
- **THEN** the header shows two controls, each labelled by its worktree basename and branch chip
- **AND** the diverged instance's control carries the `[diverged]` label
- **AND** the rendered instance's control is marked selected

#### Scenario: Switching instance keeps the artifact

- **WHEN** the design of the main worktree's instance is shown and the user activates the feature worktree's control
- **THEN** the detail pane renders the feature worktree's design
- **AND** the address names that instance

#### Scenario: Switching to an instance lacking the artifact opens its default

- **WHEN** the design of one instance is shown and the user switches to an instance that has no `design.md`
- **THEN** the detail pane renders that instance's default artifact
- **AND** no read error is shown

#### Scenario: The read-only form offers copies without branches

- **WHEN** the archive reader renders an archived change with two copies
- **THEN** the switcher offers the two copies under the archive's copy labels
- **AND** no branch chip or divergence label is rendered

### Requirement: Pull-Request Chip in the Change Header

When the worktree an active change's artifact is read from is linked to one or more pull requests (see the *Matching a Pull Request to a Worktree* requirement in the `pull-request-worktree-links` capability), the identity row of the change header (see *Change Identity Header in the Detail Pane*) SHALL show a **pull-request chip** for each linked pull request, following the branch chip, up to two; any further linked pull requests SHALL be summarised by one passive `+N` chip whose tooltip lists them.

A pull-request chip SHALL read `#` followed by the pull request's number, and SHALL carry the pull request's draft marker, its checks state and its conflicting marker using the same treatments the pull-request rows of the workspace tree use (see *Pull-Request Rows in the Workspace Tree*). Its tooltip and accessible name SHALL state the provider, the destination repository, the title, whether it is the viewer's own or awaiting their review, the review summary in words, and the checks state in words. The chip SHALL be an outlined chip in neutral ink, never tinted with the workspace's palette colour, so it is not mistaken for the branch chip. A chip whose pull request's checks are passing SHALL carry the passing wash behind its number and no build mark, and one whose checks are pending the pending wash and no build mark, as that pull request's row does (see *Build Mark*).

A pull-request chip is a **control**: activating it SHALL open the pull request exactly as activating its row in the workspace tree does (see the *Opening a GitHub Pull Request* requirement in the `github-pull-requests` capability and the *Opening a Pull Request* requirement in the `bitbucket-pull-requests` capability):

- **A click, Enter or Space** SHALL navigate the detail pane to the pull request's address (see the *Pull-Request Addresses* requirement in the `view-routing` capability), so the pane shows the pull request in place of the artifact whose header carries the chip. The navigation SHALL add a history entry, so a back gesture returns the pane to that artifact.
- **A click held with the platform's new-window modifier** — Cmd on macOS, Ctrl elsewhere — SHALL open the pull request in its own window: a desktop window in the desktop application, a browser tab in the browser skin (see the *Opening a Pull Request Like a Document* and *Pull-Request Window* requirements in the `pull-request-viewer` capability). It SHALL NOT alter what the detail pane displays, the tree's selection or the navigation history, so the artifact stays displayed. The modifier SHALL be selected by platform: on macOS a Ctrl-click is the secondary click, and SHALL open nothing.

A chip whose row is not openable (see the *GitHub Row Signals* requirement in the `github-pull-requests` capability) SHALL open nothing, as that row opens nothing.

In the desktop application the chip SHALL remain a button, so the webview's own link menu cannot reload the main window at the pull request's path and lose its in-memory history. In the browser skin it SHALL be a link whose target is SpecForge's own path for the pull request's address, never the provider's page, so the browser's own ways of opening or copying a link lead to the pull request in SpecForge; its click and its modifier click SHALL be handled as above, and Space SHALL activate it as Enter does. The provider's web page is one control away, in the pull-request view's header (see the *Pull-Request View* requirement in the `pull-request-viewer` capability), rather than behind the chip.

The chip SHALL be a separate element from the change name, so the name's copy-on-click, its selection, its single tab stop and its confirmation are unaffected, and it SHALL follow the change name in keyboard order.

An archived change, a change in a flat workspace, and a change whose worktree has no branch SHALL show no pull-request chip. A change whose worktree is linked to nothing SHALL render its header exactly as without this requirement.

#### Scenario: A linked worktree shows its pull request

- **WHEN** the detail pane renders an artifact read from a worktree linked to GitHub pull request 42, which has failing checks
- **THEN** the identity row shows the branch chip followed by a chip reading `#42` with the failing checks treatment
- **AND** the chip's accessible name states GitHub, the repository, the title and that the checks are failing

#### Scenario: The chip opens the pull request

- **WHEN** the detail pane shows an artifact whose header carries a chip reading `#42`, and the user activates the chip by click, Enter or Space
- **THEN** the detail pane shows pull request 42 at its address, in place of the artifact
- **AND** the provider's web page does not open
- **AND** a back gesture returns the detail pane to the artifact

#### Scenario: Copying the name ignores the chip

- **WHEN** the user clicks the change name in a header that shows a pull-request chip
- **THEN** the clipboard contains the change name only

#### Scenario: More than two linked pull requests are summarised

- **WHEN** the worktree is linked to three pull requests
- **THEN** the identity row shows two pull-request chips and a `+1` chip whose tooltip names the third

#### Scenario: An archived change shows no pull-request chip

- **WHEN** the detail pane renders an artifact of an archived change whose worktree path is linked to a pull request
- **THEN** no pull-request chip is rendered

#### Scenario: A modifier click opens the pull request's own window

- **WHEN** the detail pane shows an artifact whose header carries a chip reading `#42`, and the user clicks the chip holding Cmd on macOS or Ctrl elsewhere
- **THEN** pull request 42 opens in its own window: a desktop window in the desktop application, a browser tab in the browser skin
- **AND** the detail pane still shows the artifact
- **AND** the tree's selection and the navigation history are unchanged

#### Scenario: The secondary click opens nothing on macOS

- **WHEN** the user Ctrl-clicks a pull-request chip on macOS, which is that platform's secondary click
- **THEN** no pull-request window opens
- **AND** the detail pane still shows the artifact, and no history entry is added

#### Scenario: The browser-skin chip links to SpecForge's address

- **WHEN** the change header shows a pull-request chip in the browser skin
- **THEN** the chip is a link whose target is SpecForge's own path for the pull request's address, not the provider's page
- **AND** opening that link in a new tab through the browser gives a SpecForge tab at that address
- **AND** pressing Space on the focused chip shows the pull request in the detail pane, as Enter does

#### Scenario: A chip with passing checks is washed

- **WHEN** the worktree is linked to pull request 42, whose checks are passing
- **THEN** the chip reading `#42` carries the passing wash and no build mark
- **AND** its accessible name states that the checks are passing

#### Scenario: A chip with pending checks is washed

- **WHEN** the worktree is linked to pull request 42, whose checks are pending
- **THEN** the chip reading `#42` carries the pending wash and no build mark
- **AND** its accessible name states that the checks are pending

### Requirement: Pull-Request Marker in the Instance Switcher

In the instance switcher (see *Instance Switcher in the Change Header*), the control for an instance whose worktree is linked to one or more pull requests SHALL show, after its branch chip and before its divergence label, a passive marker reading `#` followed by the first linked pull request's number, and `+N` when more are linked. The marker SHALL NOT be separately focusable or activatable — the control remains one control whose activation switches instance — and the control's accessible name SHALL include the linked pull requests' numbers. An instance whose worktree is linked to nothing SHALL render its control exactly as without this requirement, and the read-only form SHALL show no marker.

#### Scenario: The switcher shows which instance has a pull request

- **WHEN** a change is hosted in two worktrees and only the feature worktree is linked to pull request 7
- **THEN** the feature worktree's control shows `#7` after its branch chip
- **AND** the other control shows no marker

#### Scenario: The marker does not change what the control does

- **WHEN** the user activates a control that shows a pull-request marker
- **THEN** the detail pane switches to that instance
- **AND** no pull request is opened

### Requirement: Rendered Blocks Survive Document Re-renders

When a document surface renders its document again, every rendered block whose source is unchanged SHALL keep its existing DOM element: headings, list items, task checkboxes, tables, code fences, links, diagrams and figures. This holds whether the new render came from new content elsewhere in the document or from a transient indication such as a link that could not be opened. A block SHALL be replaced only in three cases: its own source changes, a value that decides its output changes, or a block of the same kind is inserted or removed before it within the same parent. This applies to workspace markdown and pull-request content alike (see the *Pull-Request Content Is Untrusted* requirement in the `pull-request-viewer` capability).

Under that same rule, a `mermaid` diagram whose fence source is unchanged SHALL stay drawn across such a render. It SHALL NOT fall back to its pending presentation, SHALL NOT invoke the diagram engine again, and SHALL NOT change its height. A diagram SHALL still be drawn again when its own source changes and when the colour scheme changes (see the *Mermaid Diagram Rendering* requirement). Keeping unchanged blocks in place is part of how a refresh the user did not initiate preserves the reading position (see the *Reactive Updates from Filesystem* requirement).

Link classification SHALL keep reading the heading identifiers of the render in progress. A fragment link SHALL be classified against the document as currently rendered and never against the headings of an earlier render (see the *Fragment Links Resolve Within the Document* requirement in the `document-outline` capability).

The quiet indication that a link could not be opened SHALL NOT render the document again, either when it is shown or when it is cleared.

#### Scenario: An edit elsewhere leaves an unchanged diagram drawn

- **WHEN** a document surface shows an artifact holding a drawn `mermaid` diagram, and the artifact's file is modified on disk in a paragraph after the diagram
- **THEN** the surface renders the updated paragraph
- **AND** the diagram keeps its drawn element and never shows its pending presentation
- **AND** the diagram engine is not invoked for it

#### Scenario: A changed diagram is drawn again

- **WHEN** a document surface shows a drawn `mermaid` diagram and the diagram's own fence source is modified on disk
- **THEN** the diagram is drawn again from its new source

#### Scenario: A scheme change still redraws the diagram

- **WHEN** a drawn diagram is visible and the operating system switches between light and dark
- **THEN** the diagram is drawn again with the active scheme's tokens

#### Scenario: A failed link click does not re-render the document

- **WHEN** the reader activates a workspace link whose target cannot be opened, in a document holding headings, a table and a drawn diagram
- **THEN** the quiet "could not open" indication is shown and later cleared
- **AND** neither its showing nor its clearing replaces any element of the rendered document or invokes the diagram engine

#### Scenario: Fragment links follow the headings of the current render

- **WHEN** an edit on disk adds a heading whose identifier an existing fragment link in the same document names
- **THEN** after the refresh that link scrolls to the new heading rather than giving the dangling-fragment indication

#### Scenario: Pull-request content keeps its blocks too

- **WHEN** a pull request's description holding headings, a list and a table is shown, and the view renders again with the description unchanged
- **THEN** those headings, list items and table keep their elements
- **AND** the headings still carry no identifier and the description's links, images and fences still follow the pull-request rules

### Requirement: Unchanged Workspace Views Keep Their Rows

A frontend's read of the workspace views SHALL NOT disturb the parts of the tree whose data it did not change. When a read returns data equal to what the frontend holds, the frontend SHALL keep what it holds, and no tree row, header or address resolution derived from it SHALL be rebuilt. When a read changes some repositories, changes or instances, only the rows showing changed data SHALL render again, with one exception. The held data is matched to the read by position within each list, so when a row is inserted into or removed from a list, the rows after it in that same list MAY render again once. Every row before it, and every row of every other list and repository, SHALL NOT render again. Every row SHALL keep its element either way.

This SHALL never hide a real change. Every field that differs between the held data and the read SHALL reach the rows that show it on that same refresh, as the *Reactive Updates from Filesystem* requirement demands: a status dot, a dirty flag, a display name or colour, an instance, a task count, a favourite. The views' loading flag SHALL still flip once after the first read completes, whatever that read returns (see the *Cold-Load Address Resolution* requirement in the `view-routing` capability).

The same SHALL hold for the pull requests the tree lists (see *Pull-Request Rows in the Workspace Tree*). A read of either pull-request snapshot, or of the links snapshot, that returns data equal to what the frontend holds SHALL render no tree row again (see the *An Unchanged Links Snapshot Is Not Re-applied* requirement in the `pull-request-worktree-links` capability). A read that changes a pull request, or where it is placed, MAY render again the rows beneath the top-level rows that hold it or held it. The rows beneath every other top-level row SHALL NOT render again, and every surviving row SHALL keep its element.

Every window that reads the workspace views (the main window, a reader window and a pull-request window) SHALL apply this rule.

#### Scenario: A refresh that changes nothing re-renders no row

- **WHEN** a cache notification causes a views read whose result equals the held views
- **THEN** no tree row renders again
- **AND** the detail pane's header and address resolution are not recomputed

#### Scenario: One repository's change renders only its rows

- **WHEN** two repositories are registered and a task checkbox is toggled on disk in a change of the first
- **THEN** that change's row shows the new task progress on the first refresh after the edit
- **AND** the second repository's rows keep their elements and do not render again

#### Scenario: A new change renders at most the rows after it

- **WHEN** two repositories are registered and a new change appears in the first
- **THEN** the new change's row is shown on the first refresh after it appears
- **AND** the first repository's rows before it and every row of the second repository do not render again

#### Scenario: A presentation change still reaches its row

- **WHEN** a workspace is renamed or recoloured
- **THEN** its row shows the new name or swatch on the next refresh, while every other workspace's rows keep their elements

#### Scenario: A provider refresh that changes nothing re-renders no row

- **WHEN** a provider's snapshot is announced as updated and the read that follows, with the links read after it, returns data equal to what is held
- **THEN** no tree row renders again

#### Scenario: One pull request's change renders only its repository's rows

- **WHEN** two repositories each hold pull-request rows and a refresh changes the checks state of one pull request of the first
- **THEN** that pull request's row shows the new state on that refresh
- **AND** the second repository's rows keep their elements and do not render again

### Requirement: Surfaces and Rendering Engines Load on Demand

Each window kind SHALL load the code of its own root and the surfaces that root shows. A reader window, a pull-request window and an image zoom window SHALL NOT load the main window's dashboard, settings, commit-graph rail or commit garden. In the main window, the surfaces that are not shown by default (a pull request with its diff view, commit detail, settings, the workspace file browser and the archive) SHALL load when first shown or when warmed after the first paint. Their code SHALL NOT be on the path to the first paint.

While a surface's code is loading, the detail pane SHALL present what it presents for a pending address. It SHALL NOT present the Dashboard for an address that names another surface (see the *Master-Detail Layout* requirement). It SHALL NOT present an error.

The mathematics engine and its stylesheet SHALL load only when a rendered document contains mathematics, or when warmed after the first paint. Mathematics SHALL NOT be shown as its source while the engine loads. A document whose mathematics cannot yet be typeset SHALL keep its previous rendering until the engine is ready, or render nothing if it has no previous rendering. If the engine cannot be loaded at all, the document SHALL stop waiting for it and render with its mathematics as code, so it never stays blank or stops following later edits. A surface whose code cannot be loaded SHALL say so in place, with a way to reload, rather than leave the window empty. All of this SHALL work without network access, because every chunk is part of the application bundle (see the *Mathematical Notation Rendering* requirement).

The pull-request and zoom windows' head policies SHALL still be installed before any fetch they govern, including the fetch of any code those windows load on demand (see the *Pull-Request Window Permissions* requirement in the `pull-request-viewer` capability).

#### Scenario: A reader window does not load the dashboard

- **WHEN** a reader window opens on a change artifact
- **THEN** the code for the dashboard, settings, commit-graph rail and commit garden is not loaded in that window

#### Scenario: A pending surface never shows the Dashboard

- **WHEN** the main window cold-loads at a pull request's address and the pull-request surface's code has not loaded yet
- **THEN** the detail pane shows its pending presentation until the surface renders
- **AND** the Dashboard is not shown in between

#### Scenario: A document without maths does not need the engine

- **WHEN** the first document a window shows holds no double-dollar expression and no `math` fence
- **THEN** that document renders without waiting for the mathematics engine

#### Scenario: Maths never flashes its source

- **WHEN** the first document a window shows holds display mathematics and the mathematics engine has not loaded yet
- **THEN** the formula is never shown as its LaTeX source
- **AND** once the engine is ready the formula renders typeset

#### Scenario: A failed engine load shows maths as code

- **WHEN** a document holding display mathematics is shown and the mathematics engine cannot be loaded
- **THEN** the document renders with that mathematics as code rather than staying blank
- **AND** later edits to the document still reach the screen

#### Scenario: A surface that cannot load offers a reload

- **WHEN** the reader opens Settings and its code cannot be loaded
- **THEN** the detail pane says the view could not be loaded and offers Reload
- **AND** the tree and the rest of the window stay as they were

#### Scenario: The pull-request window's policy precedes its code

- **WHEN** a pull-request window opens
- **THEN** its content-security policy is in the document's head before the pull-request surface's code is requested

### Requirement: Rail Exists Only While Commit History Is On

The far-right pane of the main window, the rail (called the commit-graph rail), SHALL have one occupant, the commit graph. The main window SHALL render the rail exactly while the Commit history setting is on (see the *Commit History Can Be Turned Off* requirement in the `commit-graph` capability). Nothing else SHALL keep the rail present or bring it back. Pull requests are rows of the workspace tree (see the *Pull-Request Rows in the Workspace Tree* requirement), so enabling or disabling a pull-request feature SHALL NOT change whether the rail exists.

While commit history is off the rail SHALL be absent rather than hidden. The main window SHALL render no rail, no divider between the rail and the detail pane, and no restore affordance for the rail, and the detail pane SHALL extend to the window's right edge. While the rail is absent, its keyboard toggle and, on macOS, its View menu item SHALL change nothing; in particular they SHALL NOT change the rail's remembered visibility. The rail's visibility (see the *Side-Pane Visibility Toggles* requirement) applies only while the rail exists. When commit history is turned on, the rail SHALL return at its remembered width, clamped to the window's current constraints. It SHALL return in the visibility it last had on that surface, except on the surface where the switch was turned on, which shows it (see the *Commit History Can Be Turned Off* requirement in the `commit-graph` capability).

A commit graph with nothing to show still occupies the rail. The rail SHALL NOT be removed while it shows the commit graph's empty placeholder (no node selected, the Dashboard, a pull request, a non-git workspace, a repository without commits), so that the layout does not shift as the user navigates.

#### Scenario: Commit history off leaves no rail

- **WHEN** commit history is off
- **THEN** the main window renders no rail, no rail divider and no rail restore affordance
- **AND** the detail pane extends to the window's right edge

#### Scenario: A pull-request feature does not keep the rail

- **WHEN** commit history is off
- **AND** the BitBucket and the GitHub pull-request features are both enabled and list pull requests
- **THEN** the main window renders no rail
- **AND** the pull requests are listed in the workspace tree

#### Scenario: The rail toggle does nothing while the rail is absent

- **WHEN** the rail is absent and was shown when it last existed on this surface
- **AND** the user presses Cmd/Ctrl+Alt+B
- **THEN** no rail, rail divider or rail restore affordance appears
- **AND** when commit history is later turned on, the rail is shown rather than hidden

#### Scenario: Turning commit history on brings the rail back

- **WHEN** commit history is off and the rail is absent
- **AND** the user turns the Commit history switch on in Settings
- **THEN** the rail appears holding the commit graph, without a reload, at its remembered width

#### Scenario: Turning commit history off retires a hidden rail's restore affordance

- **WHEN** commit history is on and the rail is hidden, so its restore affordance is displayed
- **AND** the user turns the Commit history switch off
- **THEN** the rail's restore affordance is removed
- **AND** the rail is absent

#### Scenario: An empty placeholder keeps the rail

- **WHEN** commit history is on
- **AND** the detail pane shows the Dashboard with no repository selected
- **THEN** the rail is rendered showing the commit graph's empty placeholder
- **AND** selecting a change in a git repository leaves the rail's presence and width unchanged

### Requirement: Pull-Request Rows in the Workspace Tree

While the BitBucket or the GitHub pull-request feature is enabled, every pull request its snapshot lists SHALL be a **pull-request row** of the workspace tree, in the desktop application and the browser skin: every row of the BitBucket snapshot, and every row of both lists of the GitHub snapshot (see the *BitBucket Pull Requests in the Workspace Tree* requirement in the `bitbucket-pull-requests` capability and the *GitHub Pull Requests in the Workspace Tree* requirement in the `github-pull-requests` capability). A provider that is disabled, or whose snapshot has not been read yet, SHALL contribute no row. The tree SHALL be the only list of these pull requests, and SHALL offer no filter of its own over them: the tree's filter narrows them with every other row (see *Workspace Tree Filter*).

**Placement.** A pull-request row is a second-level row and a leaf. A pull request SHALL have one row under **every** registered repository it belongs to (see the *Pull Requests Belong to Tracked Repositories* requirement in the `pull-request-worktree-links` capability), in that repository's Repo group, inside the branch group that *Workspace Row Ordering by Branch* assigns it. A pull request that belongs to two registered clones therefore has two rows. A pull request that belongs to no registered repository SHALL have one row in the Other repositories section (see *Other Repositories Section*). A flat workspace SHALL hold no pull-request row. Where a pull request and a change are the only rows of one branch group, the pull request's row there SHALL be the merged row it shares with that change (see *Merged Change and Pull-Request Row*): it is placed, counted, opened and selected as this requirement states, and differs only where that requirement says so.

The pull-request snapshots and the links snapshot are separate reads that arrive in either order. A pull request a provider's snapshot lists and the links snapshot held does not name yet (see *The Pull-Request Links Snapshot* in the `pull-request-worktree-links` capability) SHALL have no row until the links snapshot names it. It SHALL NOT be shown in the Other repositories section meanwhile, and the selection SHALL NOT be revealed there. A pull request without a web URL has no entry to wait for and SHALL be listed at once.

**Top-level rows.** A top-level row with at least one pull-request row beneath it SHALL show their number beside its change count, with the accessible name "n pull requests" ("1 pull request" for one). A top-level row with none SHALL show no such number. A Repo group with pull-request rows and no active change SHALL show those rows beneath it (see *Workspace Tree Hierarchy*).

**Content.** A pull-request row SHALL render as a title line and a line of signals within a single row, in one layout shared by both providers:

- **Line 1** SHALL show a pull-request glyph and the pull request's title and, at its trailing edge, the **build mark** (see *Build Mark*) when the row's checks are failing, after the Updated badge where the row carries one (see *Pull-Request Update Badges*). The build mark SHALL be the last cell of line 1 on every row that has one, whether or not the row has a favorite toggle, so the builds of a column of rows sit on one edge. A row with neither a badge nor a build mark SHALL keep no empty cell there. A row whose checks are passing or pending SHALL draw no build mark: the whole row SHALL carry the passing wash or the pending wash instead (see *Build Mark*), so a mark on that edge is always a build that asks for something. The title is the row's label, the text first-letter typeahead matches (see *Workspace Tree Keyboard Navigation*), and it SHALL ellipsize when it exceeds the available width.
- **Line 2** SHALL show, in this order: `#` followed by the pull request's number; the **target**, an arrow followed by the destination branch, only when the destination branch is not the default branch of the repository the row is listed under; the draft marker and the conflict marker, where they apply; on a row awaiting the viewer's review, a "Review" tag; the review cell and the open-task count or the unresolved-conversation count; on a row awaiting the viewer's review, the author's login, last; and, at the trailing edge of its first line, the updated time relative to now. Which of these a provider's rows carry, and when each is omitted, is stated by that provider's requirement.

A pull request into its repository's default branch is the expected case, so naming that branch says nothing, and a pull request into any other branch stands out. Under an other-repository row, whose default branch is not known, the target SHALL always be shown. Branch names SHALL be compared exactly. The row's tooltip SHALL name the destination branch whether or not line 2 does.

When line 2's items do not fit the row's width they SHALL wrap beneath the number, and the row grows by a line; no item SHALL be clipped or dropped. The review cell and the count SHALL wrap together, as one unit. Only the target and the author's login MAY ellipsize. The author's login is the last item and the one that gives up width: it SHALL take the room the line has left and be cut short there, and SHALL move to a further line only when not even a few characters of it fit, so the items before it keep their places from row to row.

The row SHALL state its build once, as the build mark on line 1 or as its wash, and SHALL NOT repeat it as a word or a dot among line 2's cells. A failing row SHALL NOT differ from any other row by colour alone: it alone carries the cross. A passing row, a pending row and a row with no checks state differ from one another by their wash, and a washed row SHALL say which it is in words in its tooltip and its accessible name. The updated time SHALL take the primary ink while it is within the last hour, as a change row's time does (see *Two-Line Change-Row Layout*). The "Review" tag and the conflict marker SHALL share one outlined shape in every theme.

The signals and markers SHALL use the same treatments as the pull-request view's header and the change header's chip (see the *Pull-Request View* requirement in the `pull-request-viewer` capability and the *Pull-Request Chip in the Change Header* requirement), so one pull request does not read two ways on one screen. The draft marker SHALL be a plain label with no outline; of a row's markers, the conflict marker alone SHALL be outlined, since it alone asks for action. The row SHALL name neither its head branch nor its repository on its lines. The row's tooltip SHALL name the provider and the full `owner/repo#number`, SHALL say "Checks passing" or "Checks pending" when they are, and SHALL NOT carry the provider's URL. A row of a stale snapshot SHALL be de-emphasised and SHALL remain operable. De-emphasis SHALL NOT take the row's text under the legibility floor the rest of the tree is held to: the title steps down to the muted ink and the row's lines slant, and nothing is faded.

**Opening.** A pull-request row SHALL open its pull request the way a document opens (see the *Opening a Pull Request Like a Document* requirement in the `pull-request-viewer` capability): a click, Enter or Space shows it in the center pane at its address, and a click held with the platform's new-window modifier opens its pull-request window. In the browser skin the row's title SHALL also be a link whose target is the pull request's SpecForge address, never the provider's page, so the browser's own middle-click, "Open Link in New Tab" and Copy Link work on it. That link SHALL NOT be a Tab stop: the row is reached through the tree's roving focus. In the desktop application the row SHALL carry no link. A row whose pull request has no web URL SHALL still be listed, SHALL NOT be opened by a click, a key or the new-window gesture, and SHALL say in its tooltip that it cannot be opened.

Keyboard focus that rests on a pull-request row SHALL open nothing, unlike focus that rests on a change row (see *Workspace Tree Keyboard Navigation*). Showing a pull request reads from its provider under a budget (see the *Shared Backoff and Detail Budget* requirement in the `pull-request-viewer` capability), which moving focus past a row SHALL NOT spend.

A pull-request row is not a favoritable row: it SHALL render no favorite toggle, and the favorite chord SHALL do nothing on it (see *Change-Row Favorite Toggle*). A merged row is the exception: it carries its change's favorite toggle.

**Selection.** The tree's selected row SHALL follow the address. While the address names a pull request that has a row in the tree, that row SHALL be the tree's selected row, shown with the selection treatment and exposed as selected to assistive technology, and its top-level row SHALL be shown open (see the *Navigation Reveal Is Transient* requirement in the `view-routing` capability). This SHALL hold however the pull request was opened: from its row, from a chip, from a link, by Back or Forward, or by loading the application at its address. The address SHALL be matched to a row as pull-request references are compared, ignoring ASCII case in the owner and the repository (see the *Pull-Request Addresses* requirement in the `view-routing` capability). When the pull request has several rows, the selected row SHALL be the first of them in the tree's order. While the address names a pull request that has no row in the tree, no row SHALL be selected.

**Stability.** A provider refresh SHALL NOT reorder rows. The order of branch groups and of the rows within them depends on nothing a refresh routinely changes (see *Workspace Row Ordering by Branch*), so a surviving row whose title, signals or updated time changed SHALL be updated in place, a row that holds keyboard focus SHALL keep it, and a newly listed row SHALL take its ordered place without changing the order of the others. A row SHALL move only when what places it changes: the repositories its pull request belongs to, the worktree it is linked to, or its head branch.

#### Scenario: A pull request sits under its repository and its branch

- **WHEN** GitHub lists pull request 42 into `acme/api`, a registered repository has a remote pointing at `github.com/acme/api`, and one of its worktrees is linked to that pull request
- **THEN** pull request 42's row is rendered in that repository's Repo group, in that worktree's branch group

#### Scenario: A pull request with no checked-out branch still lands under its repository

- **WHEN** a listed pull request belongs to a registered repository and its head branch is checked out in no worktree
- **THEN** its row is rendered in that repository's Repo group, in a group whose accessible name includes "not checked out"
- **AND** it is not listed in the Other repositories section

#### Scenario: A newly listed pull request waits for the links

- **WHEN** a provider refresh lists a pull request that belongs to a registered repository, and the links snapshot the frontend holds was computed before that refresh
- **THEN** the pull request has no row until a links snapshot that names it is read
- **AND** it is never rendered in the Other repositories section in between
- **AND** once the links snapshot names it, its row is rendered in its repository's Repo group

#### Scenario: Two clones each list the pull request

- **WHEN** two registered clones share the remote a listed pull request's destination repository agrees with
- **THEN** each clone's Repo group holds a row for that pull request

#### Scenario: A pull request of an unregistered repository is listed apart

- **WHEN** a listed pull request belongs to no registered repository
- **THEN** it has exactly one row, in the Other repositories section

#### Scenario: The top-level row counts its pull requests

- **WHEN** a Repo group holds three active changes and two pull-request rows
- **THEN** its top-level row shows the change count `3` and, beside it, the number `2` with the accessible name "2 pull requests"
- **AND** a top-level row with no pull-request row shows no pull-request number

#### Scenario: A repository with pull requests and no change lists them

- **WHEN** a registered repository has no active change and one listed pull request belongs to it
- **THEN** the pull request's row is shown beneath its top-level row, which has no disclosure chevron
- **AND** the pull request's row is rendered beneath it

#### Scenario: A row reads in two lines

- **WHEN** GitHub pull request 42 "Add rate limits" into `main`, the default branch of the registered repository it is listed under, a draft with failing checks and two unresolved conversations, is listed as one of the viewer's own
- **THEN** line 1 of its row shows the pull-request glyph and "Add rate limits"
- **AND** line 2 shows `#42`, no target, the draft marker, the review cell, the count two for conversations, and the relative updated time at the trailing edge
- **AND** line 1 ends with the build mark for failing checks
- **AND** the row's tooltip names GitHub, `acme/api#42` and the destination branch `main`

#### Scenario: A pull request into another branch names its target

- **WHEN** a pull request into `release/2` is listed under a registered repository whose default branch is `main`
- **THEN** line 2 of its row shows an arrow and `release/2` after its number

#### Scenario: An other-repository row's pull request always names its target

- **WHEN** a pull request into `main` is listed in the Other repositories section
- **THEN** line 2 of its row shows an arrow and `main` after its number

#### Scenario: Signals that do not fit wrap

- **WHEN** a row awaiting the viewer's review carries the conflict marker, the "Review" tag, the author's login, the review cell and a conversation count, in a sidebar too narrow to hold them on one line
- **THEN** the items that do not fit are shown on a further line beneath the number, the updated time staying at the trailing edge of the first
- **AND** the review cell and the count stay together
- **AND** no item is clipped

#### Scenario: A click shows the pull request in the center pane

- **WHEN** an artifact is displayed and the user clicks a pull-request row
- **THEN** the center pane shows that pull request at its address
- **AND** a back gesture returns the center pane to the artifact

#### Scenario: The new-window gesture opens the pull request's window

- **WHEN** the user clicks a pull-request row holding Cmd on macOS or Ctrl elsewhere
- **THEN** the pull request opens in its own window: a desktop window in the desktop application, a browser tab in the browser skin
- **AND** the center pane, the tree's selection and the navigation history are unchanged

#### Scenario: The browser-skin title links to SpecForge's address

- **WHEN** a pull-request row is rendered in the browser skin
- **THEN** its title is a link whose target is SpecForge's own path for the pull request's address, not the provider's page
- **AND** the link is not a Tab stop
- **AND** opening that link in a new tab through the browser gives a SpecForge tab at that address

#### Scenario: Resting focus opens nothing

- **WHEN** keyboard focus comes to rest on a pull-request row and remains there
- **THEN** the detail pane does not change
- **AND** no request is sent to the pull request's provider
- **AND** pressing Enter or Space then shows the pull request in the center pane

#### Scenario: A pull-request row takes no favorite

- **WHEN** a pull-request row that is not a merged row is hovered or holds the tree's roving focus
- **THEN** it shows no favorite toggle
- **AND** pressing Cmd+D (macOS) / Ctrl+D (Windows, Linux) on it changes no favorite state

#### Scenario: A row without a web URL cannot be opened

- **WHEN** a listed pull request's row carries no web URL
- **THEN** the row is rendered, in the Other repositories section
- **AND** a click, Enter, Space and the new-window gesture on it open nothing
- **AND** its tooltip says it cannot be opened

#### Scenario: A stale row is de-emphasised

- **WHEN** a provider's snapshot is marked stale
- **THEN** its rows remain in the tree, rendered de-emphasised: the title in the muted ink, both lines slanted, no text faded
- **AND** activating one still shows its pull request

#### Scenario: The row of the pull request shown is selected

- **WHEN** the user opens pull request 42 from its chip in a change header, and pull request 42 has a row in the tree
- **THEN** that row is shown selected and is exposed as selected to assistive technology
- **AND** it is scrolled into view

#### Scenario: Selection ignores case in the address

- **WHEN** the application is loaded at `/pr/github/acme/api/42` and the tree holds a row for pull request 42 of `Acme/API`
- **THEN** that row is the selected row

#### Scenario: A pull request under two repositories selects its first row

- **WHEN** the address names a pull request that has a row under each of two registered clones
- **THEN** the row under the clone that comes first in the tree is the selected row
- **AND** the other row is not shown selected

#### Scenario: A refresh does not reorder rows

- **WHEN** a provider refresh reports a newer updated time and a changed checks state for a listed pull request, and lists one pull request more
- **THEN** the surviving rows keep their order, and the changed row shows its new signals in place
- **AND** a row that held keyboard focus still holds it
- **AND** the new row takes its place by provider and number without moving the others relative to one another

#### Scenario: A disabled provider lists nothing

- **WHEN** both pull-request features are disabled
- **THEN** the tree holds no pull-request row, no pull-request count and no Other repositories section

#### Scenario: The author gives up width before the signals move

- **WHEN** a row awaiting the viewer's review has a long author login and room on line 2 for only part of it
- **THEN** the login is cut short after the signals, on the same line
- **AND** the number, the tag and the signals stand where they stand on a row with no author

#### Scenario: Failing checks are a word

- **WHEN** one row's checks are failing, another's pending and a third's passing
- **THEN** line 1 of the first ends with a cross in the warning ink
- **AND** the second shows no build mark and carries the pending wash, and the third shows none and carries the passing wash
- **AND** none of them reads "Failing" or "Pending" on its lines, and the first is told from the others by its mark, not by colour alone

#### Scenario: Builds sit on one edge

- **WHEN** a pull-request row with an Updated badge, a merged row with a favorite toggle and a plain pull-request row each have failing checks
- **THEN** each row's build mark is the last cell of its line 1, on the same trailing edge
- **AND** a row whose provider reports no checks state, or whose checks pass or are pending, shows no build mark and keeps no empty cell on line 1

#### Scenario: Passing checks wash the row

- **WHEN** a pull-request row's checks are passing
- **THEN** the row carries the passing wash across its whole width and line 1 ends with no build mark
- **AND** its tooltip and its accessible name say "Checks passing"

#### Scenario: Selection outranks the passing wash

- **WHEN** a pull-request row whose checks are passing or pending is selected
- **THEN** the row shows the selection fill and edge, and neither wash

#### Scenario: Pending checks wash the row

- **WHEN** a pull-request row's checks are pending
- **THEN** the row carries the pending wash across its whole width and line 1 ends with no build mark
- **AND** its tooltip and its accessible name say "Checks pending"

### Requirement: Pull-Request Update Badges

The desktop and browser tree SHALL show one passive “Updated” badge on each openable PR row whose build, feedback, head commit or comment count differs from its baseline, kept as the *Update Baselines Are Kept by the Service* requirement says. On hover and to assistive technology the badge SHALL name each kind of news, in this order and joined by " · ": new commits, counted ("2 new commits") when the row carries a commit count and otherwise "New commits"; new comments, counted ("3 new comments"); then "Build updated" and "Feedback updated" as before. Any change of head commit SHALL be named as new commits, counted only when the commit count rose. A comment count that fell, such as comments deleted, SHALL be named as feedback updated rather than counted. A baseline stored before these signals existed SHALL be read, and its first comparison SHALL take the missing signals quietly as the new baseline. The first observation SHALL establish the baseline quietly, and SHALL never replace a baseline a view showing that PR has acknowledged. Until the frontend has received the baselines, it SHALL show no badge and SHALL establish none. Showing the PR in a visible view SHALL acknowledge its current signals across all placements, in every window and every browser tab of the same SpecForge, taking a signal the view has read more recently than the row (its head after a push, the comments after the reader's own action) as unknown rather than as the row's older value, so the next poll adopts it quietly.

#### Scenario: Build changes without a timestamp change

- **WHEN** a listed PR's checks move from pending to failing with the same update time
- **THEN** its ordinary and merged rows show a build update without moving or taking focus

#### Scenario: Review activity changes

- **WHEN** approvals, requested changes, pending reviews, unresolved conversations or open tasks change
- **THEN** the badge reports feedback, including under Other repositories
- **AND** if checks also changed the same badge reports both

#### Scenario: No news

- **WHEN** a PR first appears or only metadata, freshness or list order changes
- **THEN** no update is created and no extra provider read is made

#### Scenario: Updates survive until seen

- **WHEN** an updated PR is still different after a refresh, tree collapse, keyboard focus, reload or restart of SpecForge
- **THEN** the badge remains on all copies of that PR
- **AND** another repository or provider with the same PR number is unaffected

#### Scenario: Reading the PR

- **WHEN** the reader sees the PR in the center pane or a detached PR view
- **THEN** its badge clears and signals received while that view is visible are acknowledged
- **AND** a hidden tab does not acknowledge changes until it becomes visible

#### Scenario: Read in one place, read everywhere

- **WHEN** an updated PR is read in the desktop app while a browser tab of the same SpecForge lists it
- **THEN** its badge clears in the browser tab without a reload
- **AND** it leaves the Dashboard's Recently updated card there

#### Scenario: A push is news
- **WHEN** a listed GitHub PR receives two commits and three comments while its checks stay the same
- **THEN** its row shows Updated, named "2 new commits · 3 new comments"

#### Scenario: An older baseline stays quiet
- **WHEN** a PR's baseline was stored before head commits and comment counts were compared
- **THEN** the first refresh after the update adopts them without showing Updated

#### Scenario: Nothing is badged before the baselines arrive

- **WHEN** the pull-request lists are shown before the frontend has received the baselines
- **THEN** no row carries a badge and no baseline is written
- **AND** once they arrive, a PR that changed since it was last seen is badged

### Requirement: Other Repositories Section

Pull requests that belong to no registered repository (see the *Pull Requests Belong to Tracked Repositories* requirement in the `pull-request-worktree-links` capability) SHALL be listed in an **Other repositories** section of the workspace tree, after the last workspace's rows. These are the pull requests of repositories that are not registered or are disabled, and any pull request listed without a web URL. The section SHALL be headed by a label reading "Other repositories". The label is not a tree row: it SHALL NOT be focusable, activatable or selectable. While no such pull request is listed, neither the section nor its label SHALL be rendered.

**Groups.** The section SHALL hold one **other-repository row** per provider and destination repository, comparing the repository's `owner/repo` ignoring ASCII case. An other-repository row is a top-level row that always shows the rows beneath it, as every top-level row does (see *Workspace Tree Hierarchy*). The row SHALL be labelled `owner/repo`, SHALL name its provider in its meta and in its tooltip, and SHALL show the number of pull-request rows beneath it with the accessible name "n pull requests". The rows SHALL be ordered by `owner/repo`, and by provider, BitBucket before GitHub, where both providers list a repository of the same name.

Nothing local stands behind an other-repository row, so it SHALL select nothing and open nothing: a click on it, and Enter or Space while it holds focus, SHALL NOT change the detail pane, the tree's selection or the address, and SHALL leave its rows shown. For the same reason it SHALL show no swatch, no dirty indicator and no change count. It SHALL carry no rail (see *Top-Level Row Display Name and Swatch*), and SHALL lead with its provider's mark, in the muted ink, in the box a second-level row's glyph fills.

**Rows.** Beneath an other-repository row, its pull requests SHALL be pull-request rows as *Pull-Request Rows in the Workspace Tree* specifies, grouped by head branch as *Workspace Row Ordering by Branch* groups the pull requests that are linked to no worktree: one group per label, the label being the head branch, or `owner:branch` for a pull request from a fork, with groups ordered by label and rows by ascending number. Every such group is not checked out, so its accessible name SHALL be the label alone and it SHALL have no visible heading.

**No workspace registered.** With no workspace registered, the tree's "No workspaces registered" empty state SHALL still be shown, and the section SHALL follow it while it has rows.

#### Scenario: An unregistered repository's pull requests are grouped under it

- **WHEN** GitHub lists pull requests 3 and 9 into `acme/docs`, and no registered repository has a remote that agrees with `acme/docs`
- **THEN** the tree shows the label "Other repositories" after the last workspace
- **AND** beneath it a top-level row labelled `acme/docs`, naming GitHub, with the count two
- **AND** beneath that row the rows of pull requests 3 and 9, without branch headings

#### Scenario: The section is absent with nothing to list

- **WHEN** every listed pull request belongs to a registered repository
- **THEN** no "Other repositories" label and no other-repository row is rendered

#### Scenario: An other-repository row selects nothing

- **WHEN** the user clicks an other-repository row, or presses Enter or Space while it holds keyboard focus
- **THEN** its pull-request rows stay shown
- **AND** the detail pane, the tree's selected row and the address are unchanged

#### Scenario: Headings there omit "not checked out"

- **WHEN** an other-repository row holds a pull request whose head branch is `spike`
- **THEN** its branch group’s accessible name is `spike`
- **AND** it does not read "not checked out"

#### Scenario: Two providers' repositories of one name stay apart

- **WHEN** BitBucket lists a pull request into `acme/api` and GitHub lists a pull request into `acme/api`, and neither belongs to a registered repository
- **THEN** two other-repository rows labelled `acme/api` are rendered, BitBucket's before GitHub's, each naming its provider

#### Scenario: A disabled repository's pull request is listed here

- **WHEN** a listed pull request's destination repository agrees with a remote of a registered repository that is disabled, and with no other registered repository's
- **THEN** its row is rendered in the Other repositories section

#### Scenario: The section follows the empty state

- **WHEN** no workspace is registered and a pull-request feature lists pull requests
- **THEN** the "No workspaces registered" empty state is shown
- **AND** the Other repositories section follows it, listing those pull requests

#### Scenario: The label is not a row

- **WHEN** the user moves keyboard focus down from the last workspace's last visible row
- **THEN** focus moves to the first other-repository row
- **AND** the "Other repositories" label never takes focus

#### Scenario: An other-repository row leads with its provider's mark

- **WHEN** GitHub lists a pull request of an unregistered repository
- **THEN** that repository's row leads with GitHub's mark, in the muted ink and with no palette colour
- **AND** its label starts on the edge a registered repository's name starts on

### Requirement: Provider Notices Beneath the Tree

What a pull-request provider has to report about itself, as distinct from its pull requests, SHALL be shown as **provider notices**: a list of quiet lines beneath the workspace tree, inside the sidebar's scroll area, in the desktop application and the browser skin. The list SHALL hold at most one line per condition per provider, BitBucket's lines before GitHub's, and every line SHALL name its provider:

| Condition | The line |
|---|---|
| the snapshot is unauthenticated | says that the provider's credentials need attention, and carries a control that opens the Integrations group of the Settings view |
| the snapshot is unavailable | says that the provider is unavailable, with the reason in words when the snapshot carries one (see the *Unavailable and Stale Snapshots Carry a Reason* requirement in the `bitbucket-pull-requests` capability) |
| the snapshot is stale | says that the pull requests shown are the last list read, and why |
| GitHub withheld results | states how many; its tooltip explains single sign-on and fine-grained tokens (see the *GitHub Pull Requests in the Workspace Tree* requirement in the `github-pull-requests` capability) |
| BitBucket skipped workspaces | states how many; its tooltip names them (see the *BitBucket Pull Requests in the Workspace Tree* requirement in the `bitbucket-pull-requests` capability) |

A line SHALL be shown only while its condition holds. A provider that is disabled, or whose snapshot has not been read yet, SHALL render no line. An enabled provider with nothing to report SHALL render no line either. In particular, an enabled provider that lists no open pull request SHALL render nothing at all: no line, no row, no count and no placeholder saying that nothing is open. An empty list is the tree without pull-request rows. While no line is shown the list itself SHALL NOT be rendered, and the sidebar SHALL lay out as it does with both features disabled.

The withheld and skipped lines report what a provider could not list, and SHALL NOT be rendered as errors.

The notices are not part of the tree. The list SHALL sit outside the tree's `role="tree"` element, its lines SHALL NOT be tree rows, and the tree's roving focus SHALL NOT enter it. The control on an unauthenticated line SHALL be an ordinary keyboard-focusable control with its own place in the Tab order. Because the list scrolls with the tree, it SHALL NOT displace the sidebar footer entrypoints (see *Master-Detail Layout*).

#### Scenario: An unauthenticated provider points to Settings

- **WHEN** GitHub is enabled and its snapshot is unauthenticated
- **THEN** one line beneath the tree says that GitHub's token needs attention
- **AND** activating the line's control opens the Integrations group of the Settings view

#### Scenario: An unavailable provider says why

- **WHEN** BitBucket is enabled and its snapshot is unavailable with the reason `timeout`
- **THEN** one line beneath the tree says that BitBucket is unavailable and states the timeout in words

#### Scenario: A stale list says so

- **WHEN** GitHub's snapshot is stale and still holds rows
- **THEN** its rows remain in the tree, de-emphasised
- **AND** one line beneath the tree says that the GitHub pull requests shown are the last list read, and why

#### Scenario: Withheld results are counted

- **WHEN** GitHub's snapshot reports three withheld results
- **THEN** one line beneath the tree states that GitHub withheld three results
- **AND** its tooltip mentions single sign-on and fine-grained tokens
- **AND** the line carries no error treatment

#### Scenario: Skipped workspaces are counted

- **WHEN** BitBucket's snapshot names two skipped workspaces
- **THEN** one line beneath the tree states that BitBucket skipped two workspaces
- **AND** its tooltip names both

#### Scenario: No open pull requests renders nothing

- **WHEN** a provider is enabled, its snapshot is ok, it lists no pull request and it has nothing withheld or skipped
- **THEN** no line, no row and no placeholder is rendered for that provider

#### Scenario: A disabled provider renders no notice

- **WHEN** both pull-request features are disabled
- **THEN** no provider notice is rendered, and no empty list stands in for one

#### Scenario: A line goes when its condition clears

- **WHEN** a stale snapshot is replaced by a fresh one
- **THEN** the stale line is no longer rendered

#### Scenario: Notices are outside the tree

- **WHEN** keyboard focus is on the tree's last visible row and the user presses ArrowDown or End
- **THEN** focus stays within the tree's rows
- **AND** no provider notice is exposed as a tree row

### Requirement: Two-Line Change-Row Layout

A change row — the **sole row for its change**, since the tree renders exactly one row per change (see *Workspace Tree Hierarchy*) — SHALL render as a single selectable row of one line or of two stacked lines, by what it has to say. Exactly two row types are change rows:

- a **logical-change row** — one row per git logical change, whatever its rendered instance count; and
- a **flat-workspace change row** — a `ChangeData` row rendered directly under a non-git workspace node.

Repo-group and workspace header rows are excluded and SHALL remain single-line. A pull-request row is not a change row: its two lines are specified by *Pull-Request Rows in the Workspace Tree*.

**One line or two.** A change row SHALL have a line 2 only while it has something to show on line 2's leading edge: an instance-count chip, a flat-workspace change's identifier, a divergence label, or an uncommitted spec state. A row with none of these — a git singleton whose spec is committed and whose worktree has not diverged — SHALL be a **one-line row**: it has no line 2 and no space reserved for one, and its status (the task-progress meter, and the relative modification time) SHALL end line 1 at the row's trailing edge, at line 2's type tier, with the relative time ending on the edge a two-line row's trailing status ends on. A row SHALL change between the two forms as what it has to say changes. Where another requirement says "two-line change row" of the rail, selection or hover, it means a change row in either form.

**No indentation.** A second-level row — a change row, a pull-request row or a merged row — SHALL NOT be indented beneath its top-level row: it SHALL start on the leading edge its top-level row's content starts on, so its glyph starts on the edge the top-level row's name starts on. What tells the two levels apart is the top-level row's hairline, the thicker head of its rail, its heavier name and its trailing chips, and the second-level row's glyph.

**Line 1 (primary).** Line 1 SHALL lead with a **change glyph**: a document mark, decorative and hidden from assistive technology, drawn at the size, in the ink and in the place of a pull-request row's glyph (see *Pull-Request Rows in the Workspace Tree*), so that every second-level row leads with a mark and the mark tells a change from a pull request. The glyph SHALL start on the edge its top-level row's name starts on (see **No indentation** above). After the glyph, line 1 SHALL display the change's `proposal.md` title when one is extractable (see *Proposal Title Extraction*) — falling back, for a git singleton, to the logical change name, and for a flat-workspace change row, to its directory name. When a git singleton's line 1 shows the proposal title, the row SHALL expose the logical change name via its hover tooltip so the directory identity stays recoverable. The label SHALL render with slightly heavier weight than the tree's meta text so it reads as the row's heading, and on a two-line row SHALL own the full row width — no trailing branch chip or status meta shares the line — except for the favorite toggle's reserved trailing slot (see *Change-Row Favorite Toggle*); it SHALL ellipsize against that slot when it exceeds the available width. On a one-line row the label SHALL share the line with the favorite toggle's reserved slot and then the status, in that order, and SHALL ellipsize against them. Line 1 carries no worktree identity, swatch, or colour tint on its text.

**Line 2 (detail).** Where a row has a line 2, it SHALL render at the tree's dense meta type tier, visually subordinate, and SHALL be indented to begin at line 1's text origin (past the glyph) so it reads as belonging to the row above it. Line 2 SHALL place what identifies the row's worktrees or its change on its leading edge, where the row carries any, and status on its trailing edge:

- **Leading edge.** For a git singleton row the leading edge SHALL show no branch chip, no worktree folder name and no other worktree identity (see *Workspace Row Ordering by Branch*). It SHALL show the row's divergence label when present (per *Per-Instance Divergence Label*) and then its uncommitted-spec label when present (per *Working-Tree Status Indicators*); these are what give such a row a line 2. For a **logical-change row with two or more rendered instances** the leading edge SHALL show an **instance-count chip** (`2 worktrees`) as an outlined chip (per *visual-identity → Outlined Chip Badges*), untinted, and SHALL name no branch: the instances' branches are named in the change header's instance switcher (see *Instance Switcher in the Change Header*). The default instance's uncommitted-spec label, when present, SHALL follow the chip. A flat-workspace change row has no git worktree identity; in its place the leading edge SHALL show the change's identifier (`changeId`), the same identifier the row shows today, which SHALL give up width only when the line is full.
- **Status (trailing).** Line 2 SHALL carry the row's existing status elements, with their existing presence rules, on its trailing edge; a one-line row carries them at the trailing edge of line 1. For a **git singleton row** these are the task-progress meter, full and in the done green once every task is complete (per *Change-Row Completion Glyph* and the *Task Progress Meter* requirement in `visual-identity`), and then the relative modification time. For a **multi-instance logical-change row** the status elements are those of the change's **default instance** (see *Workspace Tree Hierarchy*), and no divergence label is shown on the row: divergence is a per-instance property and is shown per instance in the change header's switcher. For a **flat-workspace change row** the only status element is the full task-progress meter when every task is complete; a flat-workspace row carries no in-progress meter, modification time, or divergence label.
- **The time ends the line.** On every change row that shows a time, the time SHALL be the last cell of its line, after the progress meter, and no label SHALL follow it, so the times of a column of rows end on one edge. A time within the last hour SHALL be set in the primary ink, where the others are in the faint ink, so what just moved is found without reading the column.

**Workspace-colour rail.** A sole change row SHALL tint its inline-start border — the 2px slot the selection bar occupies — with the owning workspace's palette colour, so each change reads as belonging to its workspace. While the row is selected the selection bar (the 2px `--accent` border, per *visual-identity → Tree Row Selection Model*) SHALL take precedence and replace the rail; the rail SHALL reappear when the row is deselected. A row of a workspace with no configured palette colour SHALL render a neutral rail in its place, so it still reads as a row beneath its top-level row. A pull-request row and a merged row carry the same rail. Header rows and the other excluded row types do not render the rail.

**One interaction unit.** The row's lines SHALL form a single interaction unit: one click target that selects the change and one selection unit. The selection treatment (the 2px `--accent` inline-start bar plus its tint wash) and the hover wash SHALL span both lines. A change row has no disclosure chevron: it is a leaf. The favorite toggle (see *Change-Row Favorite Toggle*) is the row's only nested control; activating it SHALL NOT select the change.

#### Scenario: Git singleton renders its proposal title on the first line

- **WHEN** a git logical change has exactly one instance and its `proposal.md` yields a title
- **THEN** line 1 shows that title in a slightly heavier weight than the status
- **AND** no branch element shares the line; on a two-line row only the favorite toggle's reserved trailing slot bounds the label, and on a one-line row the toggle's slot and the status do
- **AND** the row's hover tooltip carries the logical change name

#### Scenario: Git singleton without an extractable title falls back to the change name

- **WHEN** a git logical change has exactly one instance and its `proposal.md` is missing or yields no title
- **THEN** line 1 shows the logical change name, exactly as before

#### Scenario: A single-instance change row names no branch

- **WHEN** a git singleton instance's worktree is on a named branch
- **THEN** the row shows no branch chip and no other worktree identity
- **AND** the row shows the task-progress meter and relative modification time on its trailing edge: of line 1 when it is a one-line row, of line 2 otherwise
- **AND** no visible branch heading is rendered

#### Scenario: A detached-HEAD singleton is named by its heading

- **WHEN** a git singleton instance's worktree is not on a named branch
- **THEN** the row shows no worktree folder name
- **AND** the accessible group name is the worktree folder basename

#### Scenario: Flat-workspace change row uses two lines with a meta-only detail line

- **WHEN** a change is rendered as a flat-workspace change row under a non-git workspace node
- **THEN** line 1 shows the change's title (or its change-id when no title is present)
- **AND** line 2 shows the change's `changeId` on its leading edge and the full task-progress meter (when complete) on its trailing edge, with no branch, worktree folder, in-progress meter, modification time, or divergence label

#### Scenario: Multi-instance change renders one row with an instance count

- **WHEN** a logical change has two or more rendered instances
- **THEN** it renders as exactly one two-line row
- **AND** line 2's leading edge shows an untinted instance-count chip naming the number of worktrees and no branch
- **AND** line 2's trailing edge shows the default instance's progress meter and then its relative modification time, and the row shows no divergence label

#### Scenario: Completed sole change row shows its completion glyph on the detail line

- **WHEN** a sole change row's change has at least one task and every task is complete
- **THEN** the row's trailing status shows the task-progress meter, full and in the done green, and no completion ✓, on line 2 or, for a one-line row, on line 1

#### Scenario: Selection and hover span both lines of a sole change row

- **WHEN** a sole change row is selected, or the pointer hovers over either of its two lines
- **THEN** the selection bar and tint (or the hover wash) cover both lines as one contiguous row
- **AND** a click anywhere on either line — outside the favorite toggle — selects the change and updates the detail pane

#### Scenario: Workspace-colour rail marks each change row

- **WHEN** a sole change row is rendered for a workspace that has a configured palette colour
- **AND** the row is not selected
- **THEN** the row's inline-start border (the selection-bar slot) is tinted to that workspace's palette colour
- **AND** every change row under the same workspace shares that colour, matching the workspace's top-level swatch

#### Scenario: Selection bar overrides the rail

- **WHEN** a sole change row that is showing its workspace-colour rail becomes selected
- **THEN** the inline-start border renders the 2px `--accent` selection bar instead of the workspace colour
- **AND** the workspace-colour rail reappears once the row is deselected

#### Scenario: A change row leads with a glyph, as a pull-request row does

- **WHEN** a repository lists one change and one pull request on different branches
- **THEN** the change's row leads line 1 with the document glyph and the pull request's row leads line 1 with the pull-request glyph
- **AND** the two glyphs share one leading edge, the edge the repository row's glyph starts on, and each row's line 2, where it has one, starts at its own title's edge
- **AND** neither glyph is exposed to assistive technology

#### Scenario: A change row with nothing more to say is one line

- **WHEN** a git logical change has exactly one instance, its spec is committed and its worktree has not diverged
- **THEN** its row is one line: the glyph, the title, the favorite toggle's slot, then the progress meter and the relative time
- **AND** the row is shorter than a two-line row by line 2 and the gap above it
- **AND** its relative time ends on the edge a two-line row's does
- **AND** the row keeps its workspace-colour rail, or the completion rail when every task is complete

#### Scenario: A status chip keeps the second line

- **WHEN** a git singleton's spec is untracked or modified, or its worktree carries a divergence label
- **THEN** its row is two lines, with the title alone on line 1 and the label on line 2's leading edge
- **AND** line 2's trailing edge shows the progress meter and then the time, which ends the line

#### Scenario: Second-level rows are not indented

- **WHEN** a repository lists a change row, a pull-request row and a merged row
- **THEN** each row's glyph starts on the edge the repository row's glyph starts on
- **AND** no second-level row carries a leading indent of its own

#### Scenario: A workspace with no colour gives its rows a neutral rail

- **WHEN** a workspace has no configured palette colour and lists a change
- **THEN** the change's row carries a neutral rail on its inline-start edge
- **AND** the workspace's own row carries none

#### Scenario: A time within the last hour stands out

- **WHEN** one row's time reads "50m ago" and the rows around it read hours or days
- **THEN** that row's time is in the primary ink and the others' in the faint ink
- **AND** it returns to the faint ink once it reads "1h ago"

### Requirement: Merged Change and Pull-Request Row

A change and the pull request that carries it are one piece of work. Where they are the only rows of a branch group, the Repo group SHALL draw them as a single **merged row**, in the desktop application and the browser skin, in place of the change row and the pull-request row.

**When.** A branch group (see *Workspace Row Ordering by Branch*) SHALL be drawn as a merged row when, and only when, all of these hold:

- it is a worktree's group, not a not-checked-out one;
- it holds exactly one change, and that change has exactly one rendered instance;
- it holds exactly one pull request, and that pull request has a web URL, so it can be opened.

Every other group SHALL keep a row per change and a row per pull request. A group SHALL become a merged row, and stop being one, as its rows come and go, without a restart.

**What it is.** A merged row is a second-level row and a leaf, and the tree stays two levels. It is the pull request's row (see *Pull-Request Rows in the Workspace Tree*) that also stands for the change; it is not a change row. The top-level row's change count and pull-request count SHALL count the change and the pull request as they would with two rows.

**Content.** The row SHALL render two lines:

- **Line 1** SHALL show the pull-request glyph and the pull request's title and end with the Updated badge and the build mark, as a pull-request row does, so the row's one check is its build and its tasks are its meter. It SHALL NOT show the change's title or name.
- **Line 2, leading edge** SHALL show the pull request's number, target, markers, review tag, author and signals, exactly as a pull-request row's line 2 does.
- **Line 2, trailing edge** SHALL show the change's status, as a single-instance change row's line 2 does (see *Two-Line Change-Row Layout*): the divergence label when present and the uncommitted-spec label when present, then the task-progress meter, full once every task is complete, and last one relative time, which ends the line as it does on a change row. The time SHALL be the later of the change's modification time and the pull request's updated time, so the row says when the work last moved.

The row SHALL carry the completion rail of a completed change, and otherwise the workspace-colour rail. Its tooltip SHALL state what a pull-request row's tooltip states, then the group's branch label, then the change's name, since no heading names the branch and line 1 does not name the change. When the pull request's snapshot is stale, only the pull request's signals SHALL be de-emphasised: the change's status is not stale.

**Opening.** The row SHALL open as a pull-request row opens: a click, Enter or Space shows the pull request in the center pane, the new-window gesture opens its pull-request window, the title is a link to the pull request's SpecForge address in the browser skin and plain text in the desktop application, and keyboard focus that rests on the row SHALL open nothing. The row SHALL offer no gesture that opens the change; the change is reached from the pull-request view's header, which links to it (see the `pull-request-viewer` capability).

**Favorite.** The row SHALL carry the change's favorite toggle and answer the favorite chord, with the change's favorite identity (see *Change-Row Favorite Toggle*), so a favorite is kept when the pull request appears or goes.

**Selection.** The merged row SHALL be the tree's selected row while the address names its pull request and while the address names its change, and a navigation reveal of either SHALL bring it into view.

#### Scenario: One change and its pull request are one row

- **WHEN** a worktree on `add-rate-limits` hosts the change `add-rate-limits` alone, and is linked to GitHub pull request 42 "Add rate limits" alone
- **THEN** the Repo group shows one row for them, with no heading, no separate change row and no separate pull-request row
- **AND** line 1 shows the pull-request glyph and "Add rate limits"
- **AND** line 2 shows `#42` and the pull request's signals on its leading edge, and the change's progress and time on its trailing edge

#### Scenario: The counts are unchanged

- **WHEN** a Repo group holds one change on the default branch and one merged row
- **THEN** its top-level row shows the change count `2` and the pull-request count `1`

#### Scenario: Activating the row opens the pull request

- **WHEN** the user clicks a merged row, or presses Enter or Space while it holds focus
- **THEN** the center pane shows the pull request at its address
- **AND** the change is not opened

#### Scenario: Resting focus opens nothing

- **WHEN** keyboard focus comes to rest on a merged row and remains there
- **THEN** the detail pane does not change
- **AND** no request is sent to the pull request's provider

#### Scenario: The row is selected for the change as well

- **WHEN** the user follows the pull-request view's link to the change, so the address names the change
- **THEN** the merged row is still the tree's selected row
- **AND** no other row is shown selected

#### Scenario: The time is when the work last moved

- **WHEN** the pull request was updated an hour ago and the change's files were modified a minute ago
- **THEN** the row's time reads a minute ago

#### Scenario: The tooltip names the branch and the change

- **WHEN** the pointer rests on the merged row of the change `add-rate-limits` on the branch `add-rate-limits`
- **THEN** its tooltip names the provider, `owner/repo#number` and the destination branch
- **AND** it names the branch `add-rate-limits` and the change `add-rate-limits`

#### Scenario: The row keeps the change's favorite

- **WHEN** the user favorites a change, and a pull request is then linked to its worktree so the two become a merged row
- **THEN** the merged row shows the favorite toggle, active
- **AND** pressing Cmd+D (macOS) / Ctrl+D (Windows, Linux) on it clears the change's favorite

#### Scenario: A second pull request splits the row

- **WHEN** a second pull request is linked to the worktree of a merged row
- **THEN** the group shows the change's row and a row for each pull request

#### Scenario: A change in several worktrees is not merged

- **WHEN** a change has two rendered instances, and its default instance's worktree is linked to one pull request
- **THEN** the change keeps its own row, carrying its instance-count chip, and the pull request keeps its own row in the same group

#### Scenario: A stale snapshot dims the signals only

- **WHEN** the provider's snapshot is marked stale
- **THEN** the merged row's pull-request signals are de-emphasised
- **AND** its change status is not

### Requirement: Workspace Row Ordering by Branch

The workspace tree SHALL order second-level change and pull-request rows by branch without showing branch headings. Each row belongs to exactly one group. Groups add no tree level. A flat workspace has no branch groups.

#### Scenario: Group membership follows the checkout

- **WHEN** a repository contains changes and pull requests
- **THEN** a change belongs to its default instance's worktree and a pull request belongs to its first linked worktree for this repository, in link order
- **AND** a pull request without a linked checkout belongs to a separate group for its head-branch label, even when a local worktree has the same label

#### Scenario: Branches remain named for assistive technology

- **WHEN** the tree renders a worktree's rows
- **THEN** their accessible group name is the branch, or the folder basename if the branch is unknown, and different worktrees have distinct groups
- **AND** a registered repository's group without a checkout is named for the head branch followed by “not checked out”; prefix the branch with `owner:` when the provider reports a head repository different from the destination, comparing names without case sensitivity

#### Scenario: Pull-request-only groups have stable positions

- **WHEN** a repository lists groups containing only pull requests
- **THEN** they follow every group with a change: checked-out groups first, then groups without a checkout, each set ordered by label
- **AND** within each group, changes retain favorite-first order and pull requests follow by provider and ascending number, independent of updated time or signals

#### Scenario: A lone feature branch has no heading

- **WHEN** the only change is on `feature` and the default branch is `main`
- **THEN** the change appears directly below the repository with no branch heading

#### Scenario: Several branches have no headings

- **WHEN** a repository contains changes on different branches and a pull request from a fork with no local checkout
- **THEN** all rows appear without visible branch headings
- **AND** the fork group retains its accessible name including the owner and checkout status

#### Scenario: A change in several worktrees sits in one group

- **WHEN** a change is hosted in the repository's main worktree, on `main`, and in a feature worktree, on `feature`
- **THEN** its one row sits in the `main` group, carrying its instance-count chip
- **AND** no row for it is rendered under `feature`

#### Scenario: Groups holding a change come first, and a favorite floats its group

- **WHEN** a Repo group holds the change `alpha` in the group `one`, the change `beta` in the group `two`, and a pull request alone in the group of a worktree on `zero`, and `beta` is a favorite
- **THEN** the groups render in the order `two`, `one`, `zero`

#### Scenario: Pull-request rows follow the changes, by provider and number

- **WHEN** one branch group holds a change, GitHub pull requests 12 and 7, and BitBucket pull request 30
- **THEN** its rows render in the order: the change, BitBucket 30, GitHub 7, GitHub 12

#### Scenario: A merged row's group has no heading

- **WHEN** a repository's main worktree, on `main`, hosts the change `fix-cache`, and a second worktree, on `add-rate-limits`, hosts the change `add-rate-limits` alone and is linked to GitHub pull request 42 alone
- **THEN** the Repo group shows no heading above `fix-cache`'s row
- **AND** it shows no heading reading `add-rate-limits`
- **AND** the merged row sits in a group whose accessible name is `add-rate-limits`

### Requirement: Collapsed Sidebar PR Update Badge

In the desktop and browser icon strip, the Dashboard button SHALL carry a passive badge exactly while the list defined by the *Recently Updated Pull Requests* requirement in the `dashboard` capability is nonempty. The button's tooltip and accessible name SHALL include the count of PRs with updates while badged.

#### Scenario: Updates during review

- **WHEN** the sidebar is collapsed and another PR gets both new commits and new comments
- **THEN** the Dashboard icon shows a badge counting that PR once
- **AND** the same button opens the Dashboard

#### Scenario: Reading clears the last update

- **WHEN** a visible PR view acknowledges the only remaining update
- **THEN** the badge and update count disappear without expanding the sidebar

### Requirement: Hide an Other Repository

Each Other repositories row SHALL offer a pointer and keyboard action to hide its provider and destination without opening a pull request. Saving SHALL remove the destination's rows and links immediately across the service. A failed save SHALL leave the rows available and show an error.

The keyboard action is Delete or Backspace on the focused row, which the row SHALL announce as its key shortcut. The action takes effect on one key press and removes the row it was made from, so the tree SHALL say beneath itself, outside the tree element, that the repository was hidden, with a control that shows it again and a control that dismisses the line. The line SHALL stay until one of the two is used or another repository is hidden, and using either SHALL return keyboard focus to the tree. The line's two regions SHALL exist before they have anything to say, so that assistive technology announces what is put into them. A failure to hide, or to show again, SHALL be reported in that same place, as an alert.

When the hidden row held keyboard focus, focus SHALL move to the row that took its place in the tree's order, or to the last row when it was the last, and SHALL NOT jump to the top of the tree.

#### Scenario: Hide the last other repository

- **WHEN** the reader hides the only other repository
- **THEN** the section disappears and registered workspaces stay available

#### Scenario: A failed save

- **WHEN** the setting cannot be saved
- **THEN** the row remains
- **AND** the failure is reported beneath the tree, as an alert

#### Scenario: A hide can be undone where it was made

- **WHEN** the reader hides an other repository with Delete
- **THEN** a line beneath the tree names the repository as hidden and offers Undo
- **AND** activating Undo lists the repository again and removes the line

#### Scenario: Focus stays where the hidden row was

- **WHEN** the reader hides the second of three other repositories from the keyboard
- **THEN** focus rests on the repository that followed it
- **AND** not on the first row of the tree

### Requirement: Workspace Tree Filter

The sidebar SHALL offer one text filter over the workspace tree, in the desktop application and the browser skin: a search field above the tree, shown while there is any row to filter and pinned to the top of the sidebar's scroll area. The query is session state: it SHALL NOT be persisted, SHALL NOT be part of the address, and SHALL start empty.

A non-empty query, trimmed and compared without regard to case, SHALL narrow the tree to the rows that contain it:

- a change row matches by its title as the row shows it or by its name (for a flat-workspace change, its identifier);
- a pull-request row matches by its title, its number with or without the `#`, its author, as the row writes it or bare, or its head branch;
- a top-level row whose name matches SHALL keep every row beneath it;
- any other top-level row SHALL be kept only while a row beneath it matches, with the rows that match.

Filtering SHALL remove rows and nothing else: it SHALL NOT change the order of the rows it keeps, and clearing the query SHALL put every row back where it was. Branch groups are formed from every row and narrowed afterwards, so a group keeps its place whichever of its rows are left; a change and its pull request are one merged row only while both are listed, and the one that is left is drawn as its own row, where the merged row stood. Under a query a top-level row's counts SHALL count the rows listed beneath it. When nothing matches, the sidebar SHALL say so in place of the tree. The provider notices beneath the tree are not rows and SHALL NOT be filtered.

From the field, ArrowDown SHALL move focus into the tree, to the row that holds its Tab stop, and Escape SHALL clear a non-empty query. A row brought into view by the keyboard or by a navigation reveal SHALL stop beneath the pinned field, not under it. A navigation to an address whose row the query leaves out SHALL still navigate; it SHALL reveal no row and SHALL NOT change the query.

#### Scenario: A query narrows the tree

- **WHEN** the reader types "offline" and one repository has a change titled "Offline Sync" and a pull request titled "Queue mutations made offline"
- **THEN** the tree shows that repository's row and those two rows, in the order they had
- **AND** every other repository is left out

#### Scenario: A repository's name keeps its rows

- **WHEN** the query matches a repository's name and none of its rows
- **THEN** the repository's row and every row beneath it are shown

#### Scenario: A pull request is found by its number

- **WHEN** the reader types "#215"
- **THEN** pull request 215's row is shown beneath its repository

#### Scenario: Nothing matches

- **WHEN** the query matches no row
- **THEN** the sidebar says that nothing matches the query, and shows no tree
- **AND** the field stays, so the query can be changed

#### Scenario: Clearing restores the tree

- **WHEN** the reader presses Escape in the field with a query typed
- **THEN** the query is cleared and every row is shown again, in its place

#### Scenario: The keyboard reaches the tree from the field

- **WHEN** the reader presses ArrowDown in the field
- **THEN** focus moves to a row of the tree

### Requirement: Tree Row Accessible Names

Every row of the workspace tree SHALL be named, for assistive technology, by its label followed by its status in words, and not by a reading of its content. A row's glyphs, meter, chips and nested controls are drawn for the eye; read out as content they say "Favorite" on every change row, a bare number for a count, and nothing at all for a completed change.

The status in words SHALL say what the row's marks show:

- a change row: its progress as "n of m tasks", or "complete"; its instance count when it has more than one; what its divergence label means; and what its uncommitted-spec label means;
- a flat-workspace change row: its identifier, and "complete" when every task is done, since the row shows no progress;
- a pull-request row: its number; its target when the row shows one; draft and merge conflicts; that it awaits the viewer's review, and its author; its review counts; its checks state; its open tasks or unresolved conversations; and that it was not refreshed, for a row of a stale snapshot;
- a merged row: the pull request's status, then the change's name and the change's status;
- a top-level row: its working-tree indicators, its count of active changes or that it has no OpenSpec folder, and its count of pull requests; an other-repository row its provider and its count.

A row with nothing to say beyond its label SHALL be named by its label alone. The favorite toggle's name SHALL NOT be part of any row's name; a favorite row's state is conveyed as its description (see *Change-Row Favorite Toggle*). The words SHALL be present in the markup and hidden from sight, and SHALL change as the marks change.

#### Scenario: A change row is named by its title and its progress

- **WHEN** a change titled "Offline Sync" has three of eight tasks done and lives in two worktrees
- **THEN** its row's accessible name is "Offline Sync" followed by "3 of 8 tasks, 2 worktrees"
- **AND** the name does not contain "Favorite"

#### Scenario: A completed change is announced as complete

- **WHEN** every task of a change is done
- **THEN** its row's accessible name includes "complete", and names no task count

#### Scenario: A repository row says what its numbers count

- **WHEN** a repository whose default branch is `main` has three active changes and four pull requests
- **THEN** its row's accessible name is its name followed by "3 active changes, 4 pull requests"
- **AND** the row shows no branch name

#### Scenario: A quiet row is named by its label

- **WHEN** a change row shows no meter, no completion mark and no label
- **THEN** its accessible name is its title alone

### Requirement: Build Mark

A pull request's build SHALL be shown the same way wherever the graphical frontends show it: its row in the workspace tree, the pull-request view's header and the pull-request chip in a change header.

**Failing** SHALL be shown by the build mark, a **cross** as the providers draw it, in the warning ink and with a heavy stroke, since it is the state that asks for something. On a tree row and on a chip the cross is the only build mark, so a failing build is told from every other by its shape and not by colour alone. The mark SHALL be static.

**Passing** SHALL be shown on a tree row and on a chip by the **passing wash** and no mark: a faint fill in the done green behind the whole row, or behind the chip, so that a pull request with nothing wrong with its build carries no mark and the marks left in a column of rows are the ones to look at. The wash SHALL be the theme's `--ok-tint` thinned to three fifths of its strength, SHALL deepen to the full `--ok-tint` under the pointer, and SHALL give way to the selection fill on a selected row. Body text on the full `--ok-tint` SHALL clear 4.5:1 in every theme. The pull-request view's header, which has room for words and no row to wash, SHALL show passing as a **check** in the done green (`--ok-strong`) followed by the word.

**Pending** SHALL be shown on a tree row and on a chip by the **pending wash** and no mark: the same faint fill in the accent, the ink of the pending glyph, since a build still running asks for nothing yet. The wash SHALL be the theme's `--accent-tint` thinned to three fifths of its strength, SHALL deepen to the full `--accent-tint` under the pointer, and SHALL give way to the selection fill on a selected row; thinned, it stays under the selection fill in a theme whose selection is the accent tint, and the selected row carries its edge besides. Body text on the full `--accent-tint` SHALL clear 4.5:1 in every theme, Mycelium's faint tone excepted as it is on the selection fill. The wash SHALL be static. The pull-request view's header SHALL show pending as a **ring around a dot** in the accent followed by the word.

The mark SHALL be named for assistive technology and in its tooltip by its state in words ("Checks failing", "Checks pending", and in the header "Checks passing"), except inside a control whose own label already says so, where it is decoration. A washed row and a washed chip SHALL say "Checks passing" or "Checks pending" in their tooltip and their accessible name, since a wash has neither of its own. Where a surface has room, the pull-request view's header, the state's word ("Passing", "Failing", "Pending") SHALL follow the glyph in the same ink; the tree's rows and the chip SHALL show the glyph alone. In the header each state has its own shape, so none is told from another by colour alone. A pull request with no checks state SHALL show no mark and no wash.

On a workspace-tree row a cross SHALL mean the row's build and nothing else: task completion is the task-progress meter (see *Change-Row Completion Glyph*), and a dot is working-tree state (see *Working-Tree Status Indicators*).

#### Scenario: One mark on three surfaces

- **WHEN** a GitHub pull request with failing checks is listed in the tree, linked from a change header and open in the pull-request view
- **THEN** its row, its chip and the view's header each show the same cross in the warning ink
- **AND** only the header adds the word "Failing"

#### Scenario: The mark is named

- **WHEN** assistive technology reads a pull-request row whose checks are failing
- **THEN** the row's name includes "Checks failing"

#### Scenario: A chip's mark is decoration

- **WHEN** a pull-request chip whose accessible name already states that the checks are failing renders the build mark
- **THEN** the mark is hidden from assistive technology

#### Scenario: Passing is a wash on a row and a chip, a worded check in the header

- **WHEN** a pull request whose checks are passing is listed in the tree, linked from a change header and open in the pull-request view
- **THEN** its row and its chip carry the passing wash and no build mark
- **AND** the view's header shows a check in the done green followed by "Passing"

#### Scenario: No checks state is neither marked nor washed

- **WHEN** a pull request's provider reports no checks state
- **THEN** its row and its chip show no build mark and carry no wash

#### Scenario: Pending is a wash on a row and a chip, a worded ring in the header

- **WHEN** a pull request whose checks are pending is listed in the tree, linked from a change header and open in the pull-request view
- **THEN** its row and its chip carry the pending wash and no build mark
- **AND** the view's header shows a ring around a dot in the accent followed by "Pending"

#### Scenario: A washed row is named

- **WHEN** assistive technology reads a pull-request row whose checks are pending
- **THEN** the row's name includes "Checks pending"

### Requirement: Failing-Build Rollup on a Repository Row

A Repo group's row SHALL show how many of the pull-request rows listed beneath it have failing checks, when that number is not zero: the build mark's cross and the number, in the warning ink, with no box, before the row's change count and after its working-tree marks. Its tooltip and accessible name SHALL read "n failing builds" ("1 failing build" for one), and the row's accessible name SHALL include it. Passing and pending builds SHALL NOT be rolled up, since neither asks for anything, and a row with no failing build SHALL show nothing in that place. Under the tree's filter the number SHALL count the rows the filter leaves listed, as the row's other counts do.

#### Scenario: Two of four builds fail

- **WHEN** a repository lists four pull requests, two of which have failing checks
- **THEN** its row shows a cross and "2" in the warning ink before its counts, and its pull-request count still reads four
- **AND** the row's accessible name includes "2 failing builds"

#### Scenario: Nothing failing

- **WHEN** a repository's pull requests are passing, pending or without a checks state
- **THEN** its row shows no failing-build mark

### Requirement: A Count of Nothing Steps Back

A top-level row's change count SHALL keep its place and its footprint when it is zero and SHALL step back: the faint ink and no visible box, so that the counts which say something are the ones read. Its tooltip and accessible name SHALL be unchanged ("0 active changes"). A row without OpenSpec SHALL keep its "no OpenSpec" marker as *Workspace Tree Hierarchy* describes it.

#### Scenario: A repository with no active change

- **WHEN** a repository with an OpenSpec folder has no active change
- **THEN** its count reads `0` in the faint ink with no box, in the place a count of one would stand

### Requirement: Update Baselines Are Kept by the Service

The baselines of the *Pull-Request Update Badges* requirement SHALL be kept by the application service in `pull-request-seen.json` in the shared configuration directory, on this machine only and sent to no provider. They SHALL be an ordered list of pairs, a pull request's key and its baseline, oldest first. A key SHALL be `<provider>/<owner>/<repo>/<number>`, the provider `github` or `bitbucket` and the owner and repository in ASCII lower case. A baseline SHALL be `<build>:<feedback>:<head>:<commits>:<comments>`: the build one of `none`, `passing`, `failing` and `pending`; the feedback five counts joined by commas, the approvals, requests for changes, pending reviews, unresolved conversations and open tasks; then the head commit, the commit count and the comment count. Every part but the build SHALL be empty when unknown, and a baseline MAY end after the feedback.

The file SHALL be read afresh by every call and replaced atomically by every write, as the review progress is, so a second SpecForge on the same configuration directory reads what the first stored. A write SHALL hold a lock on `pull-request-seen.json.lock`, beside the file, from the read it is made from until the file is replaced, so that two SpecForges on the same configuration directory never store over each other's writes. A file that does not parse SHALL read as no baselines and SHALL be moved aside before the first write replaces it.

Two commands SHALL carry the baselines on both transports, under the same names and shapes. `get_pull_request_seen` SHALL answer the list. `update_pull_request_seen` SHALL take keys to remove, pairs to seed, baselines to adopt and pairs to set, `{ "seed": [[key, baseline], …], "adopt": [[key, from, to], …], "set": [[key, baseline], …], "remove": [key, …] }` with any of the four left out when empty. It SHALL apply the removals, then the seeds, each stored at the end of the list only while its key holds no baseline, then the adoptions, each storing `to` only while its key holds `from`, then the sets, an adopted or set key moving to the end of the list, and store the result. The frontend SHALL send a first observation as a seed, the signals a baseline lacks as an adoption from that baseline, and an acknowledgement as a set, so that nothing the tree writes replaces what a view acknowledged. A stored value the frontend cannot read as a baseline SHALL be replaced by its row's signals through an adoption from that value. It SHALL refuse a key longer than 512 bytes or empty, a baseline longer than 256 bytes, an adoption's `from` included, and an update that carries more than 2048 entries in any one of its four lists, storing nothing of the call. The list SHALL hold at most 2048 pairs: a write that would exceed it SHALL drop the oldest. Both commands SHALL count as local review-progress operations wherever a requirement grants those: the web server's command mirror (see *Command Transport Mirrors the Desktop Command Surface* in the `web-ui` capability) and the pull-request window's capability (see *Application Commands Are Granted Per Window Kind* in the `pull-request-actions` capability).

After a write that changed the list, the service SHALL raise the notice `pull-request-seen-changed` carrying what changed, `{ "set": [[key, baseline], …], "remove": [key, …] }`: the pairs now stored that were not, and the keys no longer stored. A write that changes nothing SHALL store nothing and raise nothing. Notices SHALL be raised in the order their writes were stored. The frontend SHALL hold the list the service last answered with every notice since applied, and SHALL read the list again before it establishes baselines for a refreshed pull-request list, before it acknowledges a pull request, and when its page becomes visible again, so a notice that went missing neither leaves a badge on a pull request being read nor outlasts the reader's return. A view SHALL acknowledge again at each refreshed row and each time its page becomes visible.

Baselines an earlier version kept in the web view's local storage under `specforge.prSeen.v1` SHALL be sent to the service once, as seeds, so they are stored only for keys the service holds no baseline for, and the local-storage entry SHALL then be removed. While the entry is still held because the service could not store it, the frontend SHALL seed no baseline for a key the entry holds, so that a first observation never stands where the baseline still to be handed over belongs.

#### Scenario: Baselines survive a restart

- **WHEN** a pull request is read, SpecForge is quit and started again, and the pull request has not changed
- **THEN** its row carries no badge
- **AND** `pull-request-seen.json` holds its baseline

#### Scenario: A change reaches every client

- **WHEN** a window acknowledges a pull request through `update_pull_request_seen`
- **THEN** every desktop window and every browser tab of the same service receives `pull-request-seen-changed` naming that pull request's key and new baseline
- **AND** a later `get_pull_request_seen` answers the list with that pair last

#### Scenario: A write that changes nothing is silent

- **WHEN** `update_pull_request_seen` sets a pair that is already stored, seeds a key that holds a baseline, adopts over a baseline that is not the one held and removes a key that is not stored
- **THEN** the file is not written and no notice is raised

#### Scenario: A first observation never replaces an acknowledgement

- **WHEN** a view acknowledges a pull request and the tree's first observation of the same pull request reaches the service after it
- **THEN** the acknowledged baseline stays stored
- **AND** no notice is raised for the seed

#### Scenario: An oversized pair is refused

- **WHEN** `update_pull_request_seen` carries a baseline of 300 bytes beside valid pairs
- **THEN** the command fails and none of its pairs is stored

#### Scenario: A fill-in never replaces an acknowledgement

- **WHEN** the tree adopts a head into the baseline it read, and a view in another window has acknowledged that pull request's new build since
- **THEN** the acknowledged baseline stays stored
- **AND** the pull request being read carries no badge

#### Scenario: An acknowledgement survives a lost notice

- **WHEN** a client missed the notice of another client's acknowledgement, and the reader then looks at that pull request there
- **THEN** its acknowledgement is made from the list the service holds
- **AND** the pull request carries no badge after the next refresh

#### Scenario: A refused acknowledgement is made again

- **WHEN** an acknowledgement could not be stored, and the pull-request list is refreshed with the same signals while the view is still shown
- **THEN** the view acknowledges again and the badge clears

#### Scenario: A value that is no baseline is replaced

- **WHEN** the service holds, for a listed pull request, a value the frontend cannot read as a baseline
- **THEN** the tree replaces it with the row's signals, without a badge
- **AND** later changes of that pull request are badged

#### Scenario: Returning to the page

- **WHEN** a pull request was read elsewhere while a browser tab heard no notice, and the reader returns to that tab
- **THEN** the tab reads the baselines again and the badge clears

#### Scenario: The list is bounded

- **WHEN** a write would leave more than 2048 pairs
- **THEN** the oldest pairs are dropped down to 2048
- **AND** the notice names them as removed

#### Scenario: An update with too many entries is refused

- **WHEN** `update_pull_request_seen` carries 2049 seeds
- **THEN** the command fails and none of its pairs is stored

#### Scenario: Two SpecForges write at once

- **WHEN** the desktop app and a standalone server on the same configuration directory each store an acknowledgement of a different pull request at the same moment
- **THEN** `pull-request-seen.json` holds both baselines

#### Scenario: Another program reads what SpecForge shows

- **WHEN** a local program reads the pull-request lists and `get_pull_request_seen` through the web server
- **THEN** comparing each listed pull request with its baseline tells it which rows SpecForge badges as Updated
- **AND** reading a pull request in SpecForge reaches it as `pull-request-seen-changed`

#### Scenario: Baselines from local storage are adopted once

- **WHEN** a web view that holds baselines under `specforge.prSeen.v1` first receives the service's list
- **THEN** it sends them as seeds, and removes the local-storage entry once they are stored
- **AND** a key the service already holds keeps the service's baseline

#### Scenario: A hand-over that failed is not seeded over

- **WHEN** the service could not store the baselines from local storage, and the pull-request list is refreshed
- **THEN** no baseline is seeded for a pull request local storage holds one for
- **AND** once they are stored, a pull request that changed since its local-storage baseline carries a badge

#### Scenario: An unreadable file is preserved

- **WHEN** `pull-request-seen.json` does not parse
- **THEN** it reads as no baselines
- **AND** the first write moves it aside before replacing it
