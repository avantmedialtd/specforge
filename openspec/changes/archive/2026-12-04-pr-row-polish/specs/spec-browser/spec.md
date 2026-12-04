## MODIFIED Requirements

### Requirement: Working-Tree Status Indicators

The tree pane SHALL surface git working-tree status for git-backed repositories
through two indicator families, leaving non-git (flat) workspaces unchanged.

On each repository node, when the repository's dirty rollup is set, the tree
SHALL render a whole-repo **dirty** indicator; when the repository additionally
has uncommitted specs, the tree SHALL render a **distinct** specs-uncommitted
indicator alongside it, so that an uncommitted source file is visually
distinguishable from an uncommitted spec. Both indicators SHALL be absent when
the repository is clean.

On each change-instance row, the tree SHALL state the instance's spec commit
state when it is `Modified` or `Untracked`, positioned alongside the existing
divergence chip. The state SHALL be a plain label in the row's muted ink, with
no outline: the row's boxes are kept for identity and for what asks for action.
A `Committed` instance SHALL render no such label.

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
  beside the divergence chip

#### Scenario: Committed instance shows no commit-state chip

- **WHEN** a change-instance row renders for a worktree whose copy of the change
  is fully committed
- **THEN** the row shows no commit-state chip

#### Scenario: Flat workspace is unaffected

- **WHEN** a non-git (flat) workspace renders in the tree
- **THEN** no working-tree status indicators are shown for it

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

The signals and markers SHALL use the same treatments as the pull-request view's header and the change header's chip (see the *Pull-Request View* requirement in the `pull-request-viewer` capability and the *Pull-Request Chip in the Change Header* requirement), so one pull request does not read two ways on one screen. The draft marker SHALL be a plain label with no outline; of a row's markers, the conflict marker alone SHALL be outlined, since it alone asks for action. The row SHALL name neither its head branch nor its repository on its lines: its branch heading and its top-level row name them. The row's tooltip SHALL name the provider and the full `owner/repo#number`, and SHALL NOT carry the provider's URL. A row of a stale snapshot SHALL be de-emphasised and SHALL remain operable.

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
- **Line 2, trailing edge** SHALL show the change's status, as a single-instance change row's line 2 does (see *Two-Line Change-Row Layout*): the task-progress meter or the completion ✓, one relative time, the divergence label when present, and the uncommitted-spec label when present. The time SHALL be the later of the change's modification time and the pull request's updated time, so the row says when the work last moved.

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
