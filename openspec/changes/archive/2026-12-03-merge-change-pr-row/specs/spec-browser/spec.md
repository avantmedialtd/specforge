## ADDED Requirements

### Requirement: Merged Change and Pull-Request Row

A change and the pull request that carries it are one piece of work. Where they are the only rows of a branch group, the Repo group SHALL draw them as a single **merged row**, in the desktop application and the browser skin, in place of the group's heading, the change row and the pull-request row.

**When.** A branch group (see *Branch Groups in a Repo Group*) SHALL be drawn as a merged row when, and only when, all of these hold:

- it is a worktree's group, not a not-checked-out one;
- it holds exactly one change, and that change has exactly one rendered instance;
- it holds exactly one pull request, and that pull request has a web URL, so it can be opened.

Every other group SHALL keep a row per change and a row per pull request under its heading. A group SHALL become a merged row, and stop being one, as its rows come and go, without a restart.

**What it is.** A merged row is a second-level row and a leaf, and the tree stays two levels. It is the pull request's row (see *Pull-Request Rows in the Workspace Tree*) that also stands for the change; it is not a change row. The top-level row's change count and pull-request count SHALL count the change and the pull request as they would with two rows.

**Content.** The row SHALL render two lines:

- **Line 1** SHALL show the pull-request glyph and the pull request's title, as a pull-request row does. It SHALL NOT show the change's title or name.
- **Line 2, leading edge** SHALL show the pull request's number, target, markers, review tag, author and signals, exactly as a pull-request row's line 2 does.
- **Line 2, trailing edge** SHALL show the change's status, as a single-instance change row's line 2 does (see *Two-Line Change-Row Layout*): the task-progress meter or the completion ✓, one relative time, the divergence label when present, and the uncommitted-spec chip when present. The time SHALL be the later of the change's modification time and the pull request's updated time, so the row says when the work last moved.

The row SHALL carry the completion rail and wash of a completed change, and otherwise the workspace-colour rail. Its tooltip SHALL state what a pull-request row's tooltip states, then the group's branch label, then the change's name, since no heading names the branch and line 1 does not name the change. When the pull request's snapshot is stale, only the pull request's signals SHALL be de-emphasised: the change's status is not stale.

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
- **THEN** the group shows its heading, the change's row and a row for each pull request

#### Scenario: A change in several worktrees is not merged

- **WHEN** a change has two rendered instances, and its default instance's worktree is linked to one pull request
- **THEN** the change keeps its own row, carrying its instance-count chip, and the pull request keeps its own row beneath the group's heading

#### Scenario: A stale snapshot dims the signals only

- **WHEN** the provider's snapshot is marked stale
- **THEN** the merged row's pull-request signals are de-emphasised
- **AND** its change status is not

## MODIFIED Requirements

### Requirement: Workspace Tree Hierarchy

The tree pane SHALL display tracked workspaces grouped by repository where applicable, as a tree of exactly **two levels**: top-level rows and, beneath them, second-level rows of two kinds, change rows and pull-request rows. For each git repository with at least one tracked workspace, the tree SHALL render a top-level Repo group node containing one row per active logical change and one row per pull request that belongs to the repository (see *Pull-Request Rows in the Workspace Tree*), except that a change and a pull request that are the only rows of one branch group SHALL share a single **merged row** (see *Merged Change and Pull-Request Row*). Inside a Repo group the second-level rows SHALL be presented in branch groups, each under a heading naming its branch (see *Branch Groups in a Repo Group*). A heading is a label, not a row: it adds no level, and the tree SHALL stay two levels. For each non-git workspace, the tree SHALL render a top-level workspace node containing that workspace's changes directly, with no branch groups and no pull-request rows. Pull requests that belong to no registered repository are listed after the workspaces, under top-level rows of their own (see *Other Repositories Section*).

A logical change groups every `ChangeInstance` in one repository that shares the same **logical change identifier**: the change's directory name for an active instance, and that directory name with at most one leading `YYYY-MM-DD-` prefix removed for an archived one. The two forms are grouped together deliberately, so that an active instance and an archived instance of one change are comparable — which is what the *Per-Instance Divergence Label* requirement needs in order to report `[stale]` at all.

Grouping them, however, SHALL NOT put an archived instance in front of a consumer that renders active changes. Within a logical change, instances SHALL be partitioned by whether they are archived in their worktree, and only the non-archived partition counts as rendered. An archived instance is summarised from a directory listing rather than parsed — it carries no title, no task counts and no artifacts, because the archive is deliberately never read on the aggregation path (see *On-Demand, Off-Hot-Path Loading* in the `archive-browser` capability).

Inside a Repo group, each logical change SHALL be rendered as exactly **one row**, whatever its rendered instance count: a change row, or the merged row it shares with its pull request (see *Merged Change and Pull-Request Row*), which is not a change row and which the rest of this paragraph and the next do not describe. A change with one rendered instance renders as a two-line row that names no branch, because its branch group's heading names it, or its repository's row does where that heading is omitted (see *Branch Groups in a Repo Group*). A change with two or more renders the same single row carrying an instance-count chip (see *Two-Line Change-Row Layout*). It sits in the branch group of its default instance, and the instance to read is chosen in the change header (see *Instance Switcher in the Change Header*). An archived instance SHALL NOT contribute to that count.

A change row is a **leaf**. It SHALL expose no artifact, capability, section or task rows beneath it and no disclosure affordance. Activating a change row SHALL navigate to the change's **default artifact** of its **default instance**: the first artifact present on disk in the fixed order Proposal, Design, Tasks, then the first capability spec in listing order; and the main worktree's instance when it hosts the change, otherwise the first rendered instance in aggregation order. The change's other artifacts are reached from the change header (see *Artifact Tab Strip in the Change Header*). A change with no artifact present SHALL still be selectable, and the detail pane SHALL show its empty state.

The tree SHALL render **active changes only**. Archived logical changes SHALL NOT appear anywhere in the tree — neither in an Active section nor in a separate Archive section. Archived changes are browsed exclusively in the dedicated Archive view (see the *Archive View* requirement in the `archive-browser` capability).

A top-level row is a **disclosure row**, open by default. A top-level row the user closes SHALL stay closed for the rest of the session and SHALL NOT be persisted: no disclosure state of any kind survives a restart, and the tree performs no settings write on a toggle. A top-level row (a Repo group node or a non-git workspace node) with no active changes and no pull-request row SHALL be rendered as a leaf row with no disclosure chevron and no toggle affordance. The row SHALL continue to display its count badge with the value `0` and SHALL remain selectable, where "selectable" means a click on the row updates the tree's selected-node state — applying the same visual selection treatment a non-empty top-level row receives — and opens the workspace file browser for the row's workspace in the detail pane (see the `workspace-file-browser` capability). No placeholder child row SHALL be rendered beneath an empty top-level row. A top-level row whose only changes are archived SHALL therefore render as a leaf with a `0` active count, the same as a row with no changes at all, unless pull-request rows sit beneath it. A Repo group node with no active change and at least one pull-request row is not a leaf: it SHALL be a disclosure row, open by default like any other, showing a change count of `0` beside its pull-request count (see *Pull-Request Rows in the Workspace Tree*).

A top-level row that reports no OpenSpec (see the *OpenSpec Presence Is Derived on Every Aggregation* requirement in the `workspace-registry` capability) SHALL render a muted "no OpenSpec" marker **in place of** its count badge, so it is not mistaken for an OpenSpec repository with nothing active. The marker SHALL carry the accessible name "No OpenSpec folder". In every other respect the row is an empty top-level row:
- it is a leaf with no disclosure chevron, unless pull-request rows sit beneath it, in which case it is a disclosure row and shows its pull-request count beside the marker;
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
- **THEN** the row renders as a leaf with no disclosure chevron and no toggle affordance
- **AND** the row's count badge displays `0`
- **AND** clicking the row updates the tree's selected-node state and applies the same visual selection treatment a non-empty top-level row receives
- **AND** the detail pane shows the workspace file browser for the row's workspace (see the `workspace-file-browser` capability)
- **AND** no placeholder child row (such as "no active changes") is rendered beneath the row

#### Scenario: Top-level row with only archived changes renders as a leaf

- **WHEN** a top-level row has zero active changes and no pull-request row, but one or more archived changes
- **THEN** the row renders as a leaf with a `0` active count
- **AND** no archived change is rendered beneath it in the tree

#### Scenario: Empty top-level row becomes non-empty when a change is added

- **WHEN** a top-level row was rendering as a leaf because it had zero active changes
- **AND** the watcher reports a new active change for that workspace
- **THEN** the row re-renders as an open disclosure parent
- **AND** the count badge advances from `0` to the new count

#### Scenario: Top-level disclosure does not survive a restart

- **WHEN** the user closes a top-level row and restarts the application
- **THEN** the row renders open
- **AND** no settings write was performed when it was closed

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

- **WHEN** a Repo group's rows are presented under two branch headings
- **THEN** every change row and pull-request row beneath them is a second-level row
- **AND** neither heading is a row of the tree

#### Scenario: A repository with pull requests and no change is not a leaf

- **WHEN** a top-level Repo group node has zero active changes and one pull-request row
- **THEN** the row renders as an open disclosure row, not a leaf
- **AND** it shows the change count `0` and its pull-request count

#### Scenario: A repository without OpenSpec still lists its pull requests

- **WHEN** a top-level Repo group node reports no OpenSpec and a listed pull request belongs to it
- **THEN** the row shows the "no OpenSpec" marker in place of the change count, and its pull-request count
- **AND** it is a disclosure row with the pull request's row beneath it

### Requirement: Branch Groups in a Repo Group

Inside a Repo group, the second-level rows (change rows and pull-request rows) SHALL be partitioned into **branch groups**, so that a change and the pull request that carries it sit together under the branch they share. A branch group is a presentation of second-level rows and not a level of the tree: the tree stays two levels (see *Workspace Tree Hierarchy*). A flat workspace has no branch groups.

**Membership.** Each second-level row of a Repo group SHALL belong to exactly one branch group:

- A **change row** SHALL belong to the group of the worktree of its default instance, the instance a click on the row opens (see *Workspace Tree Hierarchy*). A change hosted in several worktrees therefore sits in one group only.
- A **pull-request row** whose pull request is linked to one or more worktrees of this repository (see the *Matching a Pull Request to a Worktree* requirement in the `pull-request-worktree-links` capability) SHALL belong to the group of the first of them, in the order that requirement gives a pull request's linked worktrees.
- A **pull-request row** whose pull request is linked to no worktree of this repository SHALL belong to a group for its head branch, marked **not checked out**.

**Identity and label.** There SHALL be one group per worktree that has a row, and one not-checked-out group per distinct label:

- A worktree's group SHALL be labelled with the worktree's branch, or with the worktree's folder basename when its branch is not known (detached HEAD, bare worktree).
- A not-checked-out group SHALL be labelled with the pull request's head branch. When the pull request's head repository differs from its destination repository (a pull request from a fork), compared ignoring case, the label SHALL instead be `owner:branch`, where `owner` is the head repository's owner. When the provider reports no head repository, the label SHALL be the head branch alone.
- A worktree's group and a not-checked-out group SHALL never be merged, even when their labels are equal, and two worktrees SHALL never share a group. A fork's `main` therefore never joins the local `main`.

**Order.** The groups of a Repo group SHALL be ordered:

1. first the groups that hold at least one change row, in the order in which their first change appears in the repository's favorite-first order (see *Favorite-First Change Ordering*);
2. then the groups that hold pull-request rows only: the worktrees' groups, ordered by label, followed by the not-checked-out groups, ordered by label.

Inside a group, change rows SHALL come first, in that same favorite-first order, followed by pull-request rows ordered by provider, BitBucket before GitHub, and then by ascending number. No part of this order SHALL depend on a pull request's updated time or on any of its signals.

**Heading.** Each group SHALL render a heading above its rows, showing the group's label, followed by the words "not checked out" for a not-checked-out group. In a sidebar too narrow to show both, the heading SHALL keep the label and MAY drop those words, which its tooltip and the group's accessible name still state. The heading SHALL be quiet, visually subordinate to the rows it heads. It is a label: it SHALL NOT be a tree row, SHALL NOT be focusable or activatable, and SHALL NOT take the selection. The heading SHALL be omitted in exactly two cases. The first: the Repo group has exactly one branch group, that group is a worktree's group, and the worktree's branch is the repository's default branch, which the top-level row already names. The second: the group is drawn as a merged row (see *Merged Change and Pull-Request Row*), whose tooltip names the branch. A Repo group whose default branch is not known SHALL show the heading of every group that is not a merged row.

**Accessibility.** Each branch group SHALL be exposed to assistive technology as a group whose accessible name is its label, with "not checked out" where that applies, whether or not its heading is shown. The visible heading SHALL be hidden from assistive technology, so the name is announced once. The rows inside a branch group SHALL remain level-2 tree rows (see *Workspace Tree Keyboard Navigation*).

#### Scenario: A change and its pull request share a heading

- **WHEN** a repository's main worktree, on `main`, hosts the change `fix-cache`, and a second worktree, on `add-rate-limits`, hosts the change `add-rate-limits` and is linked to GitHub pull requests 42 and 43
- **THEN** the Repo group shows a heading `add-rate-limits` above that change's row followed by the rows of pull requests 42 and 43
- **AND** it shows a heading `main` above `fix-cache`'s row

#### Scenario: A branch that is not checked out gets its own heading

- **WHEN** a pull request that belongs to the repository has the head branch `spike` and is linked to no worktree of it
- **THEN** its row sits under a heading reading `spike` followed by "not checked out"
- **AND** that group comes after every group that holds a change

#### Scenario: A fork's branch never joins the local branch

- **WHEN** a repository `acme/api` has its main worktree on `main` hosting a change, and a pull request into `acme/api` has the head branch `main` in the fork `ada/api` and is linked to no worktree
- **THEN** the pull request's row sits under a not-checked-out heading labelled `ada:main`
- **AND** the change's row stays under the heading `main`

#### Scenario: A lone default-branch group has no heading

- **WHEN** every second-level row of a Repo group belongs to the group of one worktree, and that worktree is on `main`, the repository's default branch
- **THEN** no branch heading is rendered
- **AND** the rows sit directly beneath the top-level row, which names `main`

#### Scenario: A second group brings the headings back

- **WHEN** that repository then lists a pull request whose head branch `spike` is not checked out
- **THEN** a heading `main` is rendered above the first group's rows
- **AND** a heading `spike` followed by "not checked out" is rendered above the pull request's row

#### Scenario: A lone group off the default branch keeps its heading

- **WHEN** a Repo group's only branch group is that of a worktree on `feature`, and the repository's default branch is `main`
- **THEN** the heading `feature` is rendered above its rows

#### Scenario: A detached worktree is labelled by its folder

- **WHEN** a change's default instance is in a worktree with a detached HEAD whose folder is `api-spike`
- **THEN** the change's row sits under a heading reading `api-spike`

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
- **THEN** the Repo group shows a heading `main` above `fix-cache`'s row
- **AND** it shows no heading reading `add-rate-limits`
- **AND** the merged row sits in a group whose accessible name is `add-rate-limits`

#### Scenario: A heading is not a row

- **WHEN** a Repo group shows the heading `spike` followed by "not checked out"
- **THEN** the heading takes no keyboard focus, does nothing when clicked, and is not exposed as a tree row
- **AND** its rows are exposed in a group whose accessible name states `spike` and that it is not checked out
- **AND** the visible heading is hidden from assistive technology

### Requirement: Pull-Request Rows in the Workspace Tree

While the BitBucket or the GitHub pull-request feature is enabled, every pull request its snapshot lists SHALL be a **pull-request row** of the workspace tree, in the desktop application and the browser skin: every row of the BitBucket snapshot, and every row of both lists of the GitHub snapshot (see the *BitBucket Pull Requests in the Workspace Tree* requirement in the `bitbucket-pull-requests` capability and the *GitHub Pull Requests in the Workspace Tree* requirement in the `github-pull-requests` capability). A provider that is disabled, or whose snapshot has not been read yet, SHALL contribute no row. The tree SHALL be the only list of these pull requests, and SHALL offer no filter over them.

**Placement.** A pull-request row is a second-level row and a leaf. A pull request SHALL have one row under **every** registered repository it belongs to (see the *Pull Requests Belong to Tracked Repositories* requirement in the `pull-request-worktree-links` capability), in that repository's Repo group, inside the branch group that *Branch Groups in a Repo Group* assigns it. A pull request that belongs to two registered clones therefore has two rows. A pull request that belongs to no registered repository SHALL have one row in the Other repositories section (see *Other Repositories Section*). A flat workspace SHALL hold no pull-request row. Where a pull request and a change are the only rows of one branch group, the pull request's row there SHALL be the merged row it shares with that change (see *Merged Change and Pull-Request Row*): it is placed, counted, opened and selected as this requirement states, and differs only where that requirement says so.

The pull-request snapshots and the links snapshot are separate reads that arrive in either order. A pull request a provider's snapshot lists and the links snapshot held does not name yet (see *The Pull-Request Links Snapshot* in the `pull-request-worktree-links` capability) SHALL have no row until the links snapshot names it. It SHALL NOT be shown in the Other repositories section meanwhile, and the selection SHALL NOT be revealed there. A pull request without a web URL has no entry to wait for and SHALL be listed at once.

**Top-level rows.** A top-level row with at least one pull-request row beneath it SHALL show their number beside its change count, with the accessible name "n pull requests" ("1 pull request" for one). A top-level row with none SHALL show no such number. A Repo group with pull-request rows and no active change SHALL be a disclosure row, open by default, and not a leaf (see *Workspace Tree Hierarchy*).

**Content.** A pull-request row SHALL render as a title line and a line of signals within a single row, in one layout shared by both providers:

- **Line 1** SHALL show a pull-request glyph and the pull request's title. The title is the row's label, the text first-letter typeahead matches (see *Workspace Tree Keyboard Navigation*), and it SHALL ellipsize when it exceeds the available width.
- **Line 2** SHALL show, in this order: `#` followed by the pull request's number; the **target**, an arrow followed by the destination branch, only when the destination branch is not the default branch of the repository the row is listed under; the draft marker and the conflict marker, where they apply; on a row awaiting the viewer's review, a "Review" tag and the author's login; the review cell, the checks indicator and the open-task count or the unresolved-conversation count; and, at the trailing edge of its first line, the updated time relative to now. Which of these a provider's rows carry, and when each is omitted, is stated by that provider's requirement.

A top-level row already names its repository's default branch, so a pull request into it says nothing by repeating it, and one into any other branch stands out. Under an other-repository row, whose default branch is not known, the target SHALL always be shown. Branch names SHALL be compared exactly. The row's tooltip SHALL name the destination branch whether or not line 2 does.

When line 2's items do not fit the row's width they SHALL wrap beneath the number, and the row grows by a line; no item SHALL be clipped or dropped. The review cell, the checks indicator and the count SHALL wrap together, as one unit. Only the target and the author's login MAY ellipsize.

The signals and markers SHALL use the same treatments as the pull-request view's header and the change header's chip (see the *Pull-Request View* requirement in the `pull-request-viewer` capability and the *Pull-Request Chip in the Change Header* requirement), so one pull request does not read two ways on one screen. The row SHALL name neither its head branch nor its repository on its lines: its branch heading and its top-level row name them. The row's tooltip SHALL name the provider and the full `owner/repo#number`, and SHALL NOT carry the provider's URL. A row of a stale snapshot SHALL be de-emphasised and SHALL remain operable.

**Opening.** A pull-request row SHALL open its pull request the way a document opens (see the *Opening a Pull Request Like a Document* requirement in the `pull-request-viewer` capability): a click, Enter or Space shows it in the center pane at its address, and a click held with the platform's new-window modifier opens its pull-request window. In the browser skin the row's title SHALL also be a link whose target is the pull request's SpecForge address, never the provider's page, so the browser's own middle-click, "Open Link in New Tab" and Copy Link work on it. That link SHALL NOT be a Tab stop: the row is reached through the tree's roving focus. In the desktop application the row SHALL carry no link. A row whose pull request has no web URL SHALL still be listed, SHALL NOT be opened by a click, a key or the new-window gesture, and SHALL say in its tooltip that it cannot be opened.

Keyboard focus that rests on a pull-request row SHALL open nothing, unlike focus that rests on a change row (see *Workspace Tree Keyboard Navigation*). Showing a pull request reads from its provider under a budget (see the *Shared Backoff and Detail Budget* requirement in the `pull-request-viewer` capability), which moving focus past a row SHALL NOT spend.

A pull-request row is not a favoritable row: it SHALL render no favorite toggle, and the favorite chord SHALL do nothing on it (see *Change-Row Favorite Toggle*). A merged row is the exception: it carries its change's favorite toggle.

**Selection.** The tree's selected row SHALL follow the address. While the address names a pull request that has a row in the tree, that row SHALL be the tree's selected row, shown with the selection treatment and exposed as selected to assistive technology, and its top-level row SHALL be shown open (see the *Navigation Reveal Is Transient* requirement in the `view-routing` capability). This SHALL hold however the pull request was opened: from its row, from a chip, from a link, by Back or Forward, or by loading the application at its address. The address SHALL be matched to a row as pull-request references are compared, ignoring ASCII case in the owner and the repository (see the *Pull-Request Addresses* requirement in the `view-routing` capability). When the pull request has several rows, the selected row SHALL be the first of them in the tree's order. While the address names a pull request that has no row in the tree, no row SHALL be selected.

**Stability.** A provider refresh SHALL NOT reorder rows. The order of branch groups and of the rows within them depends on nothing a refresh routinely changes (see *Branch Groups in a Repo Group*), so a surviving row whose title, signals or updated time changed SHALL be updated in place, a row that holds keyboard focus SHALL keep it, and a newly listed row SHALL take its ordered place without changing the order of the others. A row SHALL move only when what places it changes: the repositories its pull request belongs to, the worktree it is linked to, or its head branch.

#### Scenario: A pull request sits under its repository and its branch

- **WHEN** GitHub lists pull request 42 into `acme/api`, a registered repository has a remote pointing at `github.com/acme/api`, and one of its worktrees is linked to that pull request
- **THEN** pull request 42's row is rendered in that repository's Repo group, in that worktree's branch group

#### Scenario: A pull request with no checked-out branch still lands under its repository

- **WHEN** a listed pull request belongs to a registered repository and its head branch is checked out in no worktree
- **THEN** its row is rendered in that repository's Repo group, under a heading marked "not checked out"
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

#### Scenario: A repository with pull requests and no change is a disclosure row

- **WHEN** a registered repository has no active change and one listed pull request belongs to it
- **THEN** its top-level row has a disclosure chevron and is open
- **AND** the pull request's row is rendered beneath it

#### Scenario: A row reads in two lines

- **WHEN** GitHub pull request 42 "Add rate limits" into `main`, the default branch of the registered repository it is listed under, a draft with failing checks and two unresolved conversations, is listed as one of the viewer's own
- **THEN** line 1 of its row shows the pull-request glyph and "Add rate limits"
- **AND** line 2 shows `#42`, no target, the draft marker, the review cell, the failing checks indicator, the count two for conversations, and the relative updated time at the trailing edge
- **AND** the row's tooltip names GitHub, `acme/api#42` and the destination branch `main`

#### Scenario: A pull request into another branch names its target

- **WHEN** a pull request into `release/2` is listed under a registered repository whose default branch is `main`
- **THEN** line 2 of its row shows an arrow and `release/2` after its number

#### Scenario: An other-repository row's pull request always names its target

- **WHEN** a pull request into `main` is listed in the Other repositories section
- **THEN** line 2 of its row shows an arrow and `main` after its number

#### Scenario: Signals that do not fit wrap

- **WHEN** a row awaiting the viewer's review carries the conflict marker, the "Review" tag, the author's login, the review cell, a checks indicator and a conversation count, in a sidebar too narrow to hold them on one line
- **THEN** the items that do not fit are shown on a further line beneath the number, the updated time staying at the trailing edge of the first
- **AND** the review cell, the checks indicator and the count stay together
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
- **THEN** its rows remain in the tree, rendered de-emphasised
- **AND** activating one still shows its pull request

#### Scenario: The row of the pull request shown is selected

- **WHEN** the user opens pull request 42 from its chip in a change header, and pull request 42 has a row in the tree
- **THEN** that row is shown selected and is exposed as selected to assistive technology
- **AND** its top-level row is shown open, even if the user had closed it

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
