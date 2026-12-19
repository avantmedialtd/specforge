## ADDED Requirements

### Requirement: Build Mark

A pull request's build SHALL be shown by one mark, drawn the same wherever the graphical frontends show it: its row in the workspace tree, the pull-request view's header and the pull-request chip in a change header. The mark SHALL be one glyph per checks state, as the providers draw them: a **check** for passing, a **cross** for failing, and a **ring around a dot** for pending. Each state SHALL have its own shape, so that no state is told from another by colour alone; the ink reinforces the shape: the done green (`--ok-strong`) for passing, the warning ink for failing, drawn with a heavier stroke since it is the state that asks for something, and the accent for pending. The mark SHALL be static.

The mark SHALL be named for assistive technology and in its tooltip by its state in words ("Checks passing", "Checks failing", "Checks pending"), except inside a control whose own label already says so, where it is decoration. Where a surface has room, the pull-request view's header, the state's word ("Passing", "Failing", "Pending") SHALL follow the glyph in the same ink; the tree's rows and the chip SHALL show the glyph alone. A pull request with no checks state SHALL show no mark.

On a workspace-tree row a check, a cross or a ring SHALL mean the row's build and nothing else: task completion is the task-progress meter (see *Change-Row Completion Glyph*), and a dot is working-tree state (see *Working-Tree Status Indicators*).

#### Scenario: One mark on three surfaces

- **WHEN** a GitHub pull request with failing checks is listed in the tree, linked from a change header and open in the pull-request view
- **THEN** its row, its chip and the view's header each show the same cross in the warning ink
- **AND** only the header adds the word "Failing"

#### Scenario: The mark is named

- **WHEN** assistive technology reads a pull-request row whose checks are pending
- **THEN** the row's name includes "Checks pending"

#### Scenario: A chip's mark is decoration

- **WHEN** a pull-request chip whose accessible name already states that the checks are failing renders the build mark
- **THEN** the mark is hidden from assistive technology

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

## MODIFIED Requirements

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

### Requirement: Pull-Request Rows in the Workspace Tree

While the BitBucket or the GitHub pull-request feature is enabled, every pull request its snapshot lists SHALL be a **pull-request row** of the workspace tree, in the desktop application and the browser skin: every row of the BitBucket snapshot, and every row of both lists of the GitHub snapshot (see the *BitBucket Pull Requests in the Workspace Tree* requirement in the `bitbucket-pull-requests` capability and the *GitHub Pull Requests in the Workspace Tree* requirement in the `github-pull-requests` capability). A provider that is disabled, or whose snapshot has not been read yet, SHALL contribute no row. The tree SHALL be the only list of these pull requests, and SHALL offer no filter of its own over them: the tree's filter narrows them with every other row (see *Workspace Tree Filter*).

**Placement.** A pull-request row is a second-level row and a leaf. A pull request SHALL have one row under **every** registered repository it belongs to (see the *Pull Requests Belong to Tracked Repositories* requirement in the `pull-request-worktree-links` capability), in that repository's Repo group, inside the branch group that *Workspace Row Ordering by Branch* assigns it. A pull request that belongs to two registered clones therefore has two rows. A pull request that belongs to no registered repository SHALL have one row in the Other repositories section (see *Other Repositories Section*). A flat workspace SHALL hold no pull-request row. Where a pull request and a change are the only rows of one branch group, the pull request's row there SHALL be the merged row it shares with that change (see *Merged Change and Pull-Request Row*): it is placed, counted, opened and selected as this requirement states, and differs only where that requirement says so.

The pull-request snapshots and the links snapshot are separate reads that arrive in either order. A pull request a provider's snapshot lists and the links snapshot held does not name yet (see *The Pull-Request Links Snapshot* in the `pull-request-worktree-links` capability) SHALL have no row until the links snapshot names it. It SHALL NOT be shown in the Other repositories section meanwhile, and the selection SHALL NOT be revealed there. A pull request without a web URL has no entry to wait for and SHALL be listed at once.

**Top-level rows.** A top-level row with at least one pull-request row beneath it SHALL show their number beside its change count, with the accessible name "n pull requests" ("1 pull request" for one). A top-level row with none SHALL show no such number. A Repo group with pull-request rows and no active change SHALL show those rows beneath it (see *Workspace Tree Hierarchy*).

**Content.** A pull-request row SHALL render as a title line and a line of signals within a single row, in one layout shared by both providers:

- **Line 1** SHALL show a pull-request glyph and the pull request's title and, at its trailing edge, the **build mark** (see *Build Mark*) when the row has a checks state, after the Updated badge where the row carries one (see *Pull-Request Update Badges*). The build mark SHALL be the last cell of line 1 on every row that has one, whether or not the row has a favorite toggle, so the builds of a column of rows sit on one edge. A row with neither a badge nor a checks state SHALL keep no empty cell there. The title is the row's label, the text first-letter typeahead matches (see *Workspace Tree Keyboard Navigation*), and it SHALL ellipsize when it exceeds the available width.
- **Line 2** SHALL show, in this order: `#` followed by the pull request's number; the **target**, an arrow followed by the destination branch, only when the destination branch is not the default branch of the repository the row is listed under; the draft marker and the conflict marker, where they apply; on a row awaiting the viewer's review, a "Review" tag; the review cell and the open-task count or the unresolved-conversation count; on a row awaiting the viewer's review, the author's login, last; and, at the trailing edge of its first line, the updated time relative to now. Which of these a provider's rows carry, and when each is omitted, is stated by that provider's requirement.

A pull request into its repository's default branch is the expected case, so naming that branch says nothing, and a pull request into any other branch stands out. Under an other-repository row, whose default branch is not known, the target SHALL always be shown. Branch names SHALL be compared exactly. The row's tooltip SHALL name the destination branch whether or not line 2 does.

When line 2's items do not fit the row's width they SHALL wrap beneath the number, and the row grows by a line; no item SHALL be clipped or dropped. The review cell and the count SHALL wrap together, as one unit. Only the target and the author's login MAY ellipsize. The author's login is the last item and the one that gives up width: it SHALL take the room the line has left and be cut short there, and SHALL move to a further line only when not even a few characters of it fit, so the items before it keep their places from row to row.

The row SHALL state its build once, as the build mark on line 1, and SHALL NOT repeat it as a word or a dot among line 2's cells. No two states SHALL differ by colour alone. The updated time SHALL take the primary ink while it is within the last hour, as a change row's time does (see *Two-Line Change-Row Layout*). The "Review" tag and the conflict marker SHALL share one outlined shape in every theme.

The signals and markers SHALL use the same treatments as the pull-request view's header and the change header's chip (see the *Pull-Request View* requirement in the `pull-request-viewer` capability and the *Pull-Request Chip in the Change Header* requirement), so one pull request does not read two ways on one screen. The draft marker SHALL be a plain label with no outline; of a row's markers, the conflict marker alone SHALL be outlined, since it alone asks for action. The row SHALL name neither its head branch nor its repository on its lines. The row's tooltip SHALL name the provider and the full `owner/repo#number`, and SHALL NOT carry the provider's URL. A row of a stale snapshot SHALL be de-emphasised and SHALL remain operable. De-emphasis SHALL NOT take the row's text under the legibility floor the rest of the tree is held to: the title steps down to the muted ink and the row's lines slant, and nothing is faded.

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
- **THEN** line 1 of the first ends with a cross in the warning ink, of the second with a ring around a dot in the accent, and of the third with a check in the done green
- **AND** none of them reads "Failing" or "Pending" on its lines, and no two of them differ by colour alone

#### Scenario: Builds sit on one edge

- **WHEN** a pull-request row with an Updated badge, a merged row with a favorite toggle and a plain pull-request row each have a checks state
- **THEN** each row's build mark is the last cell of its line 1, on the same trailing edge
- **AND** a row whose provider reports no checks state shows no build mark and keeps no empty cell on line 1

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
