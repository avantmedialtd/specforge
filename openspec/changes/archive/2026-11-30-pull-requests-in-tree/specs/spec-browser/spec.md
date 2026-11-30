## ADDED Requirements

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

**Heading.** Each group SHALL render a heading above its rows, showing the group's label, followed by the words "not checked out" for a not-checked-out group. In a sidebar too narrow to show both, the heading SHALL keep the label and MAY drop those words, which its tooltip and the group's accessible name still state. The heading SHALL be quiet, visually subordinate to the rows it heads. It is a label: it SHALL NOT be a tree row, SHALL NOT be focusable or activatable, and SHALL NOT take the selection. The heading SHALL be omitted in exactly one case: the Repo group has exactly one branch group, that group is a worktree's group, and the worktree's branch is the repository's default branch, which the top-level row already names. A Repo group whose default branch is not known SHALL always show its headings.

**Accessibility.** Each branch group SHALL be exposed to assistive technology as a group whose accessible name is its label, with "not checked out" where that applies, whether or not its heading is shown. The visible heading SHALL be hidden from assistive technology, so the name is announced once. The rows inside a branch group SHALL remain level-2 tree rows (see *Workspace Tree Keyboard Navigation*).

#### Scenario: A change and its pull request share a heading

- **WHEN** a repository's main worktree, on `main`, hosts the change `fix-cache`, and a second worktree, on `add-rate-limits`, hosts the change `add-rate-limits` and is linked to GitHub pull request 42
- **THEN** the Repo group shows a heading `add-rate-limits` above that change's row followed by pull request 42's row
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

#### Scenario: A heading is not a row

- **WHEN** a Repo group shows the heading `spike` followed by "not checked out"
- **THEN** the heading takes no keyboard focus, does nothing when clicked, and is not exposed as a tree row
- **AND** its rows are exposed in a group whose accessible name states `spike` and that it is not checked out
- **AND** the visible heading is hidden from assistive technology

### Requirement: Pull-Request Rows in the Workspace Tree

While the BitBucket or the GitHub pull-request feature is enabled, every pull request its snapshot lists SHALL be a **pull-request row** of the workspace tree, in the desktop application and the browser skin: every row of the BitBucket snapshot, and every row of both lists of the GitHub snapshot (see the *BitBucket Pull Requests in the Workspace Tree* requirement in the `bitbucket-pull-requests` capability and the *GitHub Pull Requests in the Workspace Tree* requirement in the `github-pull-requests` capability). A provider that is disabled, or whose snapshot has not been read yet, SHALL contribute no row. The tree SHALL be the only list of these pull requests, and SHALL offer no filter over them.

**Placement.** A pull-request row is a second-level row and a leaf. A pull request SHALL have one row under **every** registered repository it belongs to (see the *Pull Requests Belong to Tracked Repositories* requirement in the `pull-request-worktree-links` capability), in that repository's Repo group, inside the branch group that *Branch Groups in a Repo Group* assigns it. A pull request that belongs to two registered clones therefore has two rows. A pull request that belongs to no registered repository SHALL have one row in the Other repositories section (see *Other Repositories Section*). A flat workspace SHALL hold no pull-request row.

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

A pull-request row is not a favoritable row: it SHALL render no favorite toggle, and the favorite chord SHALL do nothing on it (see *Change-Row Favorite Toggle*).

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

- **WHEN** a pull-request row is hovered or holds the tree's roving focus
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

### Requirement: Other Repositories Section

Pull requests that belong to no registered repository (see the *Pull Requests Belong to Tracked Repositories* requirement in the `pull-request-worktree-links` capability) SHALL be listed in an **Other repositories** section of the workspace tree, after the last workspace's rows. These are the pull requests of repositories that are not registered or are disabled, and any pull request listed without a web URL. The section SHALL be headed by a label reading "Other repositories". The label is not a tree row: it SHALL NOT be focusable, activatable or selectable. While no such pull request is listed, neither the section nor its label SHALL be rendered.

**Groups.** The section SHALL hold one **other-repository row** per provider and destination repository, comparing the repository's `owner/repo` ignoring ASCII case. An other-repository row is a top-level disclosure row, open by default, whose disclosure follows the rule for every top-level row (see *Workspace Tree Hierarchy*): closed by the user it stays closed for the session, and nothing is persisted. The row SHALL be labelled `owner/repo`, SHALL name its provider in its meta and in its tooltip, and SHALL show the number of pull-request rows beneath it with the accessible name "n pull requests". The rows SHALL be ordered by `owner/repo`, and by provider, BitBucket before GitHub, where both providers list a repository of the same name.

Nothing local stands behind an other-repository row, so it SHALL select nothing and open nothing: a click on it, and Enter or Space while it holds focus, SHALL toggle its disclosure and SHALL NOT change the detail pane, the tree's selection or the address. For the same reason it SHALL show no swatch, no dirty indicator and no change count.

**Rows.** Beneath an other-repository row, its pull requests SHALL be pull-request rows as *Pull-Request Rows in the Workspace Tree* specifies, grouped by head branch as *Branch Groups in a Repo Group* groups the pull requests that are linked to no worktree: one group per label, the label being the head branch, or `owner:branch` for a pull request from a fork, with groups ordered by label and rows by ascending number. Every such group is not checked out, so its heading SHALL show the label alone, without the words "not checked out", and SHALL always be rendered.

**No workspace registered.** With no workspace registered, the tree's "No workspaces registered" empty state SHALL still be shown, and the section SHALL follow it while it has rows.

#### Scenario: An unregistered repository's pull requests are grouped under it

- **WHEN** GitHub lists pull requests 3 and 9 into `acme/docs`, and no registered repository has a remote that agrees with `acme/docs`
- **THEN** the tree shows the label "Other repositories" after the last workspace
- **AND** beneath it a top-level row labelled `acme/docs`, naming GitHub, with the count two
- **AND** beneath that row the rows of pull requests 3 and 9, each under a heading naming its head branch

#### Scenario: The section is absent with nothing to list

- **WHEN** every listed pull request belongs to a registered repository
- **THEN** no "Other repositories" label and no other-repository row is rendered

#### Scenario: An other-repository row toggles and selects nothing

- **WHEN** the user clicks an other-repository row, or presses Enter or Space while it holds keyboard focus
- **THEN** its disclosure toggles
- **AND** the detail pane, the tree's selected row and the address are unchanged

#### Scenario: Headings there omit "not checked out"

- **WHEN** an other-repository row holds a pull request whose head branch is `spike`
- **THEN** its heading reads `spike`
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

A change row — the **sole row for its change**, since the tree renders exactly one row per change (see *Workspace Tree Hierarchy*) — SHALL render across two stacked lines within a single selectable row. Exactly two row types are change rows:

- a **logical-change row** — one row per git logical change, whatever its rendered instance count; and
- a **flat-workspace change row** — a `ChangeData` row rendered directly under a non-git workspace node.

Repo-group and workspace header rows are excluded and SHALL remain single-line. A pull-request row is not a change row: its two lines are specified by *Pull-Request Rows in the Workspace Tree*.

**Line 1 (primary).** Line 1 SHALL display the change's `proposal.md` title when one is extractable (see *Proposal Title Extraction*) — falling back, for a git singleton, to the logical change name, and for a flat-workspace change row, to its directory name. When a git singleton's line 1 shows the proposal title, the row SHALL expose the logical change name via its hover tooltip so the directory identity stays recoverable. The label SHALL render with slightly heavier weight than the tree's meta text so it reads as the row's heading, and SHALL own the full row width — no trailing branch chip or status meta shares the line — except for the favorite toggle's reserved trailing slot (see *Change-Row Favorite Toggle*); it SHALL ellipsize against that slot when it exceeds the available width. Line 1 carries no worktree identity, swatch, or colour tint on its text.

**Line 2 (detail).** Line 2 SHALL render at the tree's dense meta type tier, visually subordinate, and SHALL be indented to begin at line 1's text origin (past the chevron) so it reads as belonging to the row above it. Line 2 SHALL place what identifies the row's worktrees or its change on its leading edge, where the row carries any, and status on its trailing edge:

- **Leading edge.** For a git singleton row the leading edge SHALL be empty: the row SHALL show no branch chip, no worktree folder name and no other worktree identity, because its branch group's heading names its branch, or its repository's row does where that heading is omitted (see *Branch Groups in a Repo Group*). The status elements are then the only content of line 2. For a **logical-change row with two or more rendered instances** the leading edge SHALL show an **instance-count chip** (`2 worktrees`) as an outlined chip (per *visual-identity → Outlined Chip Badges*), untinted, and SHALL name no branch: the instances' branches are named in the change header's instance switcher (see *Instance Switcher in the Change Header*). A flat-workspace change row has no git worktree identity; in its place the leading edge SHALL show the change's identifier (`changeId`), the same identifier the row shows today.
- **Status (trailing).** Line 2 SHALL carry the row's existing status elements, with their existing presence rules, on its trailing edge. For a **git singleton row** these are the task-progress meter while work is in progress or the completion ✓ when every task is complete (per *Change-Row Completion Glyph* and the *Task Progress Meter* requirement in `visual-identity`), the relative modification time, and the divergence label when present (per *Per-Instance Divergence Label*). For a **multi-instance logical-change row** the status elements are those of the change's **default instance** (see *Workspace Tree Hierarchy*), and no divergence label is shown on the row: divergence is a per-instance property and is shown per instance in the change header's switcher. For a **flat-workspace change row** the only status element is the completion ✓ when every task is complete; a flat-workspace row carries no progress meter, modification time, or divergence label.

**Workspace-colour rail.** A sole change row SHALL tint its inline-start border — the 2px slot the selection bar occupies — with the owning workspace's palette colour, so each change reads as belonging to its workspace. While the row is selected the selection bar (the 2px `--accent` border, per *visual-identity → Tree Row Selection Model*) SHALL take precedence and replace the rail; the rail SHALL reappear when the row is deselected. A workspace with no configured palette colour renders no rail. Header rows and the other excluded row types do not render the rail.

**One interaction unit.** The two lines SHALL form a single interaction unit: one click target that selects the change and one selection unit. The selection treatment (the 2px `--accent` inline-start bar plus its tint wash) and the hover wash SHALL span both lines. A change row has no disclosure chevron: it is a leaf. The favorite toggle (see *Change-Row Favorite Toggle*) is the row's only nested control; activating it SHALL NOT select the change.

#### Scenario: Git singleton renders its proposal title on the first line

- **WHEN** a git logical change has exactly one instance and its `proposal.md` yields a title
- **THEN** line 1 shows that title across the full row width, in a slightly heavier weight than line 2
- **AND** the label is not truncated by any branch or status element on the same line; only the favorite toggle's reserved trailing slot bounds it
- **AND** the row's hover tooltip carries the logical change name

#### Scenario: Git singleton without an extractable title falls back to the change name

- **WHEN** a git logical change has exactly one instance and its `proposal.md` is missing or yields no title
- **THEN** line 1 shows the logical change name, exactly as before

#### Scenario: A single-instance change row names no branch

- **WHEN** a git singleton instance's worktree is on a named branch
- **THEN** line 2 shows no branch chip and no other worktree identity
- **AND** line 2 shows the task-progress meter (or completion ✓) and relative modification time on its trailing edge
- **AND** the branch is named by the row's branch heading, or by its repository's row where that heading is omitted

#### Scenario: A detached-HEAD singleton is named by its heading

- **WHEN** a git singleton instance's worktree is not on a named branch
- **THEN** line 2 shows no worktree folder name
- **AND** the row's branch heading shows the worktree folder basename

#### Scenario: Flat-workspace change row uses two lines with a meta-only detail line

- **WHEN** a change is rendered as a flat-workspace change row under a non-git workspace node
- **THEN** line 1 shows the change's title (or its change-id when no title is present)
- **AND** line 2 shows the change's `changeId` on its leading edge and the completion ✓ (when complete) on its trailing edge, with no branch, worktree folder, progress meter, modification time, or divergence label

#### Scenario: Multi-instance change renders one row with an instance count

- **WHEN** a logical change has two or more rendered instances
- **THEN** it renders as exactly one two-line row
- **AND** line 2's leading edge shows an untinted instance-count chip naming the number of worktrees and no branch
- **AND** line 2's trailing edge shows the default instance's progress meter (or completion ✓) and relative modification time, and no divergence label

#### Scenario: Completed sole change row shows its completion glyph on the detail line

- **WHEN** a sole change row's change has at least one task and every task is complete
- **THEN** line 2's trailing edge shows the completion ✓ in place of the progress meter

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

## MODIFIED Requirements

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

Each visible side pane SHALL display a collapse affordance (a chevron control) at its top. While a side pane is hidden, a restore affordance SHALL be displayed in the corresponding top corner of the detail pane (top-left for the sidebar, top-right for the rail), so that restoring a pane never requires a keyboard shortcut, a menu, or an application restart. An absent rail is not hidden, since there is nothing to restore, and SHALL display no restore affordance.

On a device that reports no hover capability, these collapse and restore affordances SHALL be rendered visibly at rest rather than being revealed by pointer hover, so that pane visibility stays operable where neither hover nor a hardware keyboard is available (see the *Essential Controls Are Discoverable Without Hover* requirement in the `touch-input` capability).

Each pane's visibility SHALL persist across sessions in frontend view state, consistent with how the rail width persists (see the *Commit-Graph Rail Pane* requirement in the `commit-graph` capability); visibility SHALL NOT be stored in application settings. Whether commit history is on is a separate application setting, not part of the rail's visibility (see the *Commit History Can Be Turned Off* requirement in the `commit-graph` capability). A hidden pane's width SHALL be preserved: restoring the pane SHALL bring back the width it had when hidden, clamped to the window's current constraints. A hidden pane's divider SHALL NOT be rendered.

Pane visibility is ambient view state: it SHALL NOT be part of the Address, the URL, or navigation history (see the `view-routing` capability), and navigating — including Back/Forward — SHALL NOT change pane visibility.

On macOS in the desktop application, while the sidebar is hidden the detail pane SHALL reserve the top clearance for the window controls (traffic lights) and the titlebar drag strip that the sidebar normally provides, so that detail-pane content is not obscured.

#### Scenario: Sidebar toggles independently

- **WHEN** the user presses Cmd/Ctrl+B or activates the sidebar's collapse chevron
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

#### Scenario: Hidden sidebar keeps macOS window controls clear

- **WHEN** the sidebar is hidden in the desktop application on macOS
- **THEN** the detail pane's content starts below the traffic-light / titlebar drag area rather than underneath it

#### Scenario: Hidden sidebar with no rail yields full-width content

- **WHEN** the sidebar is hidden and the rail is absent
- **THEN** the detail pane occupies the full window width
- **AND** only the sidebar's restore affordance is displayed
- **AND** pressing Cmd/Ctrl+Alt+B changes nothing

### Requirement: Workspace Tree Hierarchy

The tree pane SHALL display tracked workspaces grouped by repository where applicable, as a tree of exactly **two levels**: top-level rows and, beneath them, second-level rows of two kinds, change rows and pull-request rows. For each git repository with at least one tracked workspace, the tree SHALL render a top-level Repo group node containing one row per active logical change and one row per pull request that belongs to the repository (see *Pull-Request Rows in the Workspace Tree*). Inside a Repo group the second-level rows SHALL be presented in branch groups, each under a heading naming its branch (see *Branch Groups in a Repo Group*). A heading is a label, not a row: it adds no level, and the tree SHALL stay two levels. For each non-git workspace, the tree SHALL render a top-level workspace node containing that workspace's changes directly, with no branch groups and no pull-request rows. Pull requests that belong to no registered repository are listed after the workspaces, under top-level rows of their own (see *Other Repositories Section*).

A logical change groups every `ChangeInstance` in one repository that shares the same **logical change identifier**: the change's directory name for an active instance, and that directory name with at most one leading `YYYY-MM-DD-` prefix removed for an archived one. The two forms are grouped together deliberately, so that an active instance and an archived instance of one change are comparable — which is what the *Per-Instance Divergence Label* requirement needs in order to report `[stale]` at all.

Grouping them, however, SHALL NOT put an archived instance in front of a consumer that renders active changes. Within a logical change, instances SHALL be partitioned by whether they are archived in their worktree, and only the non-archived partition counts as rendered. An archived instance is summarised from a directory listing rather than parsed — it carries no title, no task counts and no artifacts, because the archive is deliberately never read on the aggregation path (see *On-Demand, Off-Hot-Path Loading* in the `archive-browser` capability).

Inside a Repo group, each logical change SHALL be rendered as exactly **one change row**, whatever its rendered instance count. A change with one rendered instance renders as a two-line row that names no branch, because its branch group's heading names it, or its repository's row does where that heading is omitted (see *Branch Groups in a Repo Group*). A change with two or more renders the same single row carrying an instance-count chip (see *Two-Line Change-Row Layout*). It sits in the branch group of its default instance, and the instance to read is chosen in the change header (see *Instance Switcher in the Change Header*). An archived instance SHALL NOT contribute to that count.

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

- **WHEN** a repository has two active changes and a listed pull request that belongs to it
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

### Requirement: Workspace Tree Keyboard Navigation

The workspace tree SHALL be fully operable from the keyboard as a WAI-ARIA tree with a roving tabindex over its two levels: the tree occupies exactly one position in the window's Tab order, and within it a single current row carries focus, movable with the keyboard. Keyboard activation SHALL reuse the same selection contract as pointer clicks — a change row activated by keyboard navigates exactly as a click on it does, and a top-level row, whose click is disclosure-only, remains disclosure-only. The rows the keyboard walks are every row of the tree, in rendered order: top-level rows, the other-repository rows among them (see *Other Repositories Section*), change rows and pull-request rows (see *Pull-Request Rows in the Workspace Tree*). A pull-request row activated by keyboard opens its pull request exactly as a click on it does, and an other-repository row activated by keyboard toggles its disclosure. A branch group's heading (see *Branch Groups in a Repo Group*) and the "Other repositories" label are not rows: they SHALL never take focus, be a typeahead target or be activated, and the roving focus SHALL pass over them. Switching between a change's artifacts is not a tree operation: it is done in the change header's tab strip, whose keyboard model *Artifact Tab Strip in the Change Header* defines.

#### Scenario: Tree is a single Tab stop with a roving current row

- **WHEN** the user presses Tab from the control preceding the tree (or Shift+Tab from the control following it)
- **THEN** focus lands on the tree's current row — the last row focused in this session, or the first visible row if none — rather than entering every row in sequence
- **AND** pressing Tab again moves focus out of the tree to the next control in the window's Tab order
- **AND** nothing inside a row is a Tab stop of its own, the link on a pull-request row's title in the browser skin included

#### Scenario: Arrow keys traverse visible rows

- **WHEN** the tree has focus and the user presses ArrowDown or ArrowUp
- **THEN** focus moves to the next or previous visible row in rendered order, crossing workspace boundaries, without wrapping at either end
- **AND** the newly focused row scrolls into view if it is outside the sidebar's viewport
- **AND** a branch heading and the "Other repositories" label are passed over: focus moves from the row before one to the row after it

#### Scenario: Home and End jump to the extremes

- **WHEN** the tree has focus and the user presses Home or End
- **THEN** focus moves to the first or last visible row of the tree

#### Scenario: ArrowRight and ArrowLeft drive disclosure and parent jumps

- **WHEN** the user presses ArrowRight on a closed top-level row
- **THEN** the row opens for the session, identically to a chevron click
- **WHEN** the user presses ArrowRight on an open top-level row
- **THEN** focus moves to the first row beneath it, a change row or a pull-request row
- **WHEN** the user presses ArrowLeft on an open top-level row
- **THEN** the row closes
- **WHEN** the user presses ArrowLeft on a change row or a pull-request row, or on a closed or leaf top-level row
- **THEN** focus moves to the row's top-level row, or does not move when the row is already top-level

#### Scenario: Enter and Space activate the current row

- **WHEN** the user presses Enter or Space on a change row
- **THEN** the row is selected and the detail pane renders exactly what a pointer click on that row would render — the change's default artifact of its default instance
- **WHEN** the user presses Enter or Space on a pull-request row
- **THEN** the center pane shows that pull request at its address, exactly as a pointer click on that row would
- **WHEN** the user presses Enter or Space on a top-level row with rows beneath it, an other-repository row included
- **THEN** the row's disclosure toggles, identically to a chevron click
- **WHEN** the user presses Enter or Space on a top-level row with no row beneath it
- **THEN** the row is selected and the detail pane shows the workspace file browser, as a click would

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
- **THEN** the container exposes `role="tree"`, every row exposes `role="treeitem"` with `aria-level` of `1` for a top-level row and `2` for a change row or a pull-request row, top-level rows with rows beneath them expose `aria-expanded` reflecting their disclosure state, the selected row exposes `aria-selected="true"`, and each top-level row's second-level rows are wrapped in a `role="group"` container
- **AND** every rendered row responds to activation and exposes no `aria-disabled`, except a pull-request row that cannot be opened because it has no web URL (see *Pull-Request Rows in the Workspace Tree*), which does not respond to activation and MAY expose `aria-disabled`
- **AND** a branch heading and the "Other repositories" label expose no `role="treeitem"`

#### Scenario: Focus survives the focused row disappearing

- **WHEN** a tree refresh (for example a filesystem cache event or a provider refresh) removes the change row or the pull-request row that currently holds keyboard focus
- **THEN** focus falls back to that row's top-level row, rather than being lost to the document body

#### Scenario: Keyboard focus movement does not re-render the whole tree

- **WHEN** the user moves keyboard focus between rows
- **THEN** only the rows whose visual state changed re-render; unaffected subtrees are not re-rendered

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

For change rows that surface task progress — the flat-workspace change row (`FlatChangeNode`) and the logical-change row (`LogicalChangeRow`), see *Two-Line Change-Row Layout* — when every parsed task in the change is complete (`totalTasks > 0` and `completedTasks === totalTasks`), the row SHALL render a trailing `Check` glyph in the row's meta cluster. On the logical-change row, the in-progress task-progress meter is hidden at 100% (see the *Task Progress Meter* requirement in `visual-identity`) and the `Check` occupies the meta position the meter would otherwise hold. When at least one task is incomplete, or when the change has no tasks at all, the row SHALL NOT render the trailing `Check` glyph.

The `Check` glyph SHALL NOT appear in the row's leading slot on either row type. Pre-existing leading-position completion markers (specifically the leading `Check` on `FlatChangeNode` rendered when all tasks were done) SHALL be removed.

#### Scenario: Flat-change row gets a trailing tick when all tasks complete

- **WHEN** a flat-workspace change row is rendered for a change with at least one task and every task complete
- **THEN** the row's trailing meta cluster contains a `Check` glyph
- **AND** no `Check` glyph appears in the row's leading slot

#### Scenario: Instance row gets a trailing tick when all tasks complete

- **WHEN** a per-instance change row is rendered for an instance with at least one task and every task complete
- **THEN** the row's trailing meta cluster contains a `Check` glyph and renders no task-progress meter (the meter is hidden at 100%)
- **AND** the glyph sits where the meter would otherwise be, between the leading meta and the modification-time element

#### Scenario: Rows without complete tasks have no trailing tick

- **WHEN** a flat-change row or instance row is rendered for a change with at least one incomplete task, or for a change with no tasks at all
- **THEN** the row's meta cluster contains no `Check` glyph
- **AND** the leading slot also contains no `Check` glyph

### Requirement: Favorite-First Change Ordering

Within each top-level group — the logical changes under a Repo group, and the changes under a flat workspace — the **favorite-first order** SHALL place favorite changes before non-favorite changes, preserving the existing name order within each partition. Under a flat workspace the tree SHALL render the change rows in that order. Under a Repo group, whose rows are presented in branch groups (see *Branch Groups in a Repo Group*), that order SHALL decide two things: the order of the branch groups that hold a change, each placed by the first of its changes in the favorite-first order, and the order of the change rows inside each branch group. A favorite therefore leads its branch group and floats that group to the front, and a Repo group whose changes all sit in one branch group renders them exactly in the favorite-first order. Where a Repo group has several branch groups, a non-favorite change MAY precede a favorite of a later group, because a branch group's changes stay together. The partition SHALL introduce no divider, section header, or count row: the filled star on each floated row is the only indicator of the grouping.

This ordering governs the favoritable rows of the tree pane only. It SHALL NOT reorder top-level rows, pull-request rows (whose order *Branch Groups in a Repo Group* states), instance child rows (which keep their existing order), artifact nodes (fixed order per the *Workspace Tree Hierarchy* requirement), the Archive view (date-ordered), or the Dashboard's feeds. The terminal frontend is outside this capability and keeps the shared core's order.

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

### Requirement: Change Identity Header in the Detail Pane

While the detail pane's target is an OpenSpec artifact, the pane SHALL render a **change header** above the artifact's markdown, naming the change the artifact belongs to and carrying the change's navigation. The header applies to the artifact target only: the commit detail view, the Dashboard, the workspace file browser, and the Settings view each carry their own header and SHALL be unaffected. The **Archive reader** renders this same header, in a read-only form, as the `archive-browser` capability's *Read-Only Artifact Navigation* requirement specifies; it carries no header of its own.

**Rows.** The header is composed of stacked rows in a fixed order: the **identity row** this requirement defines; then the **instance switcher** (see *Instance Switcher in the Change Header*), rendered only when the change has more than one rendered instance; then the **artifact tab strip** (see *Artifact Tab Strip in the Change Header*). In the read-only form a leading row precedes the identity row, carrying the control that returns to the archive listing together with the archived change's date and title. Every row lies inside the single sticky, measured element this requirement's *Persistence while reading*, *Clearance* and *Anchoring* clauses describe, so those clauses bind the whole header and a scroll anchor clears all of it.

**Content.** The header SHALL display the change's **directory name** — the `openspec/changes/<name>` folder name, which is the identifier a user hands to external tooling — rendered verbatim and in full, with no truncation, ellipsis, or transformation. It SHALL NOT substitute the change's `proposal.md` title, which the tree already shows (see *Two-Line Change-Row Layout*) and which is not the change's filesystem identity. Following the name, the header SHALL show the owning worktree's branch as an outlined chip (per *visual-identity → Outlined Chip Badges*). When the artifact belongs to a flat (non-git) workspace, or the worktree's branch is otherwise not known, no chip SHALL be rendered and the header SHALL show the name alone. An **archived** change SHALL render no chip: it has no live worktree, and the worktree path its artifact is read from routinely hosts other, active changes whose branch was never the archived change's.

**Branch chip colour.** The branch chip SHALL be **tinted to the owning workspace's palette colour** — chip text and border rendered in a contrast-safe (≥4.5:1) shade of that colour — so the artifact under the header reads as belonging to the workspace it came from. The workspace whose colour applies is the one owning the worktree the artifact was read from, which is the same worktree whose branch the chip names; no other workspace's colour SHALL be substituted. When the owning workspace has no configured palette colour, the chip SHALL render in the neutral ink it renders in today, and SHALL NOT fall back to an arbitrary or derived colour.

The tree names a change's branch in a branch heading, or on its repository's row, and never in a chip on the change row (see the *Branch Groups in a Repo Group* and *Two-Line Change-Row Layout* requirements), so the tree holds no chip for the header's chip to agree with. The header's chip and an instance-switcher chip naming the same branch of the same change SHALL render **identically** — the same tint, weight, and treatment (see *Instance Switcher in the Change Header*). The two are visible simultaneously, so a single value SHALL NOT be presented two ways. This equivalence is a property of the rendered result and SHALL hold for every palette colour and for the untinted case, so that changing how one of them renders the chip cannot leave the other behind.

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
- **THEN** the tree shows no chip naming that branch: the row's branch heading names it, or its repository's row does where that heading is omitted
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

### Requirement: Pull-Request Chip in the Change Header

When the worktree an active change's artifact is read from is linked to one or more pull requests (see the *Matching a Pull Request to a Worktree* requirement in the `pull-request-worktree-links` capability), the identity row of the change header (see *Change Identity Header in the Detail Pane*) SHALL show a **pull-request chip** for each linked pull request, following the branch chip, up to two; any further linked pull requests SHALL be summarised by one passive `+N` chip whose tooltip lists them.

A pull-request chip SHALL read `#` followed by the pull request's number, and SHALL carry the pull request's draft marker, its checks state and its conflicting marker using the same treatments the pull-request rows of the workspace tree use (see *Pull-Request Rows in the Workspace Tree*). Its tooltip and accessible name SHALL state the provider, the destination repository, the title, whether it is the viewer's own or awaiting their review, the review summary in words, and the checks state in words. The chip SHALL be an outlined chip in neutral ink, never tinted with the workspace's palette colour, so it is not mistaken for the branch chip.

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

## REMOVED Requirements

### Requirement: Side Panes Host the Pull-Request Panel

**Reason**: Both pull-request panels are removed. Pull requests are rows of the workspace tree, so there is no panel to seat, no slot, no height reserve for the tree or the commit graph, and no panel that keeps the rail present.

**Migration**: Pull requests are listed as *Pull-Request Rows in the Workspace Tree* and *Other Repositories Section* specify, and what a panel said about its provider is shown as *Provider Notices Beneath the Tree* specifies. A stored `panelPosition` is ignored on load and dropped on the next settings write (see the *A Damaged Settings File Is Never Overwritten by Defaults* requirement in the `settings-view` capability). The collapsed state kept under `specforge.pullRequestsCollapsed` and `specforge.githubPullRequestsCollapsed` is no longer read.

### Requirement: Rail Exists Only While Occupied

**Reason**: The rail has one occupant, the commit graph, now that no pull-request panel can be seated in it. Its scenarios about a panel keeping, restoring or retiring the rail describe behaviour that no longer exists.

**Migration**: Replaced by *Rail Exists Only While Commit History Is On*, which keeps the absent-not-hidden rule, the inert toggles and the empty-placeholder rule. A surface whose rail was kept only by a panel has no rail while commit history is off.

### Requirement: Two-Line Sole-Change-Row Layout

**Reason**: A single-instance change row no longer carries a branch chip or any worktree identity on its second line: its branch heading, or its repository's row, names the branch. The requirement's scenarios about the branch chip and the detached-HEAD folder name on the detail line no longer hold.

**Migration**: Replaced by *Two-Line Change-Row Layout*, which keeps every other rule unchanged: the two lines, the instance-count chip of a multi-instance change, the status elements, the workspace-colour rail and the single interaction unit. The branch is read from the heading *Branch Groups in a Repo Group* specifies.
