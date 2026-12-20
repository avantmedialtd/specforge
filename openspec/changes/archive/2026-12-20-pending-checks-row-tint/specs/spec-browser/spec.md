## MODIFIED Requirements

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
