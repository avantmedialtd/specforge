## ADDED Requirements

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
- a top-level row: its default branch, its working-tree indicators, its count of active changes or that it has no OpenSpec folder, and its count of pull requests; an other-repository row its provider and its count.

A row with nothing to say beyond its label SHALL be named by its label alone. The favorite toggle's name SHALL NOT be part of any row's name; a favorite row's state is conveyed as its description (see *Change-Row Favorite Toggle*). The words SHALL be present in the markup and hidden from sight, and SHALL change as the marks change.

#### Scenario: A change row is named by its title and its progress

- **WHEN** a change titled "Offline Sync" has three of eight tasks done and lives in two worktrees
- **THEN** its row's accessible name is "Offline Sync" followed by "3 of 8 tasks, 2 worktrees"
- **AND** the name does not contain "Favorite"

#### Scenario: A completed change is announced as complete

- **WHEN** every task of a change is done
- **THEN** its row's accessible name includes "complete", and names no task count

#### Scenario: A repository row says what its numbers count

- **WHEN** a repository on `main` has three active changes and four pull requests
- **THEN** its row's accessible name is its name followed by "branch main, 3 active changes, 4 pull requests"

#### Scenario: A quiet row is named by its label

- **WHEN** a change row shows no meter, no completion mark and no label
- **THEN** its accessible name is its title alone

## MODIFIED Requirements

### Requirement: Top-Level Row Display Name and Swatch

The tree pane SHALL render every top-level row — a flat workspace node or a repository group node — using the row's configured display name when one is set, and using the row's derived default name (the folder basename for a flat workspace, the main worktree's basename for a repository group) when none is set. Every top-level row SHALL lead with a glyph that says what the row is: the repository mark on a repository group, a folder on a flat workspace, and the provider's mark on an other-repository row (see *Other Repositories Section*). The glyph is decorative and hidden from assistive technology, and SHALL fill the leading box a second-level row's glyph fills, so a top-level row's name and the titles of the rows beneath it start on one edge. The row's **swatch** is that glyph drawn in the row's configured palette colour, in the palette's ink for text and strokes, when one is set. When no palette colour is configured the glyph SHALL keep the muted ink of the tree's other glyphs: the row has no swatch and still leads with its mark.

The swatch is a glyph and not a filled circle, because circles in the tree are status: the working-tree indicators beside the branch and a pull request's passing checks. A coloured circle leading the row read as one more of them, said nothing about what the row is, and left a row with no colour with no leading mark at all.

A top-level row's name SHALL be set heavier than the titles of the rows beneath it. Nothing is indented under a top-level row (see *Two-Line Change-Row Layout*), so the weight of its name is what says it is their heading.

A top-level row's change count SHALL lead with the document glyph a change row leads with, as its pull-request count leads with the pull-request glyph, so neither is a bare number. Its tooltip and its accessible text SHALL read "n active changes" ("1 active change" for one).

The swatch SHALL be applied to the top-level row only. Child rows (logical changes, instances, artifact nodes, sections, tasks, capability spec rows) SHALL NOT render a swatch. The row's background SHALL be the default row background regardless of palette colour. The existing selection treatment (a 2px `--accent` `border-left`) SHALL compose with the swatch without modification: the swatch sits in the row's content area, the selection bar lives in the inline-start border slot, and the two signals do not overlap.

#### Scenario: Top-level row uses configured display name

- **WHEN** a flat workspace has a configured display name
- **THEN** its top-level tree row renders with that display name
- **AND** the configured name is also used wherever the row is referenced (for example, the row's accessible label)

#### Scenario: Top-level row falls back to derived name when no display name is configured

- **WHEN** a flat workspace or a repository group has no configured display name
- **THEN** its top-level tree row renders with the folder basename (or main worktree basename, for a repository group)

#### Scenario: Top-level row shows the configured palette colour as a swatch

- **WHEN** a flat workspace or a repository group has a configured palette colour
- **THEN** its top-level tree row's leading glyph is drawn in the ink corresponding to that palette token: the repository mark for a repository group, a folder for a flat workspace
- **AND** the row background is the default row background, unchanged by the palette colour
- **AND** child rows below it render no swatch and the default row background

#### Scenario: Top-level row omits the swatch when no palette colour is configured

- **WHEN** a flat workspace or a repository group has no configured palette colour
- **THEN** its top-level tree row's leading glyph is drawn in the muted ink, with no palette colour
- **AND** its name starts on the edge a coloured row's name starts on
- **AND** the row background is the default row background

#### Scenario: Selection highlight composes with the swatch

- **WHEN** the user selects a top-level row that has a configured palette colour
- **THEN** the row renders both the selection edge in its inline-start border slot and the swatch
- **AND** the two signals do not overlap visually (the bar is in the inline-start border slot; the swatch is in the row's content area)
- **AND** the row background is unchanged by the selected state

#### Scenario: Presentation update re-renders the row without a manual refresh

- **WHEN** the user changes the display name or palette colour of a workspace from the Settings view
- **THEN** the corresponding top-level row in the tree pane updates to reflect the new name and swatch without the user having to close and reopen the window or otherwise force a refresh

#### Scenario: A top-level name outweighs and aligns with the rows beneath it

- **WHEN** a repository lists a change row and a pull-request row
- **THEN** the repository's name is set heavier than either row's title
- **AND** the name and both titles start on one edge, the repository's glyph directly above the two rows' glyphs

#### Scenario: The change count says what it counts

- **WHEN** a repository has three active changes
- **THEN** its count shows the document glyph and "3"
- **AND** its tooltip and its accessible text read "3 active changes"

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

### Requirement: Two-Line Change-Row Layout

A change row — the **sole row for its change**, since the tree renders exactly one row per change (see *Workspace Tree Hierarchy*) — SHALL render as a single selectable row of one line or of two stacked lines, by what it has to say. Exactly two row types are change rows:

- a **logical-change row** — one row per git logical change, whatever its rendered instance count; and
- a **flat-workspace change row** — a `ChangeData` row rendered directly under a non-git workspace node.

Repo-group and workspace header rows are excluded and SHALL remain single-line. A pull-request row is not a change row: its two lines are specified by *Pull-Request Rows in the Workspace Tree*.

**One line or two.** A change row SHALL have a line 2 only while it has something to show on line 2's leading edge: an instance-count chip, a flat-workspace change's identifier, a divergence label, or an uncommitted spec state. A row with none of these — a git singleton whose spec is committed and whose worktree has not diverged — SHALL be a **one-line row**: it has no line 2 and no space reserved for one, and its status (the task-progress meter or the completion ✓, and the relative modification time) SHALL end line 1 at the row's trailing edge, at line 2's type tier, with the relative time ending on the edge a two-line row's trailing status ends on. A row SHALL change between the two forms as what it has to say changes. Where another requirement says "two-line change row" of the rail, selection or hover, it means a change row in either form.

**No indentation.** A second-level row — a change row, a pull-request row or a merged row — SHALL NOT be indented beneath its top-level row: it SHALL start on the leading edge its top-level row's content starts on, so its glyph sits under the top-level row's glyph and its title starts on the edge the top-level row's name starts on. What tells the two levels apart is the top-level row's hairline, its glyph, its heavier name and its trailing chips, and the second-level row's glyph and rail.

**Line 1 (primary).** Line 1 SHALL lead with a **change glyph**: a document mark, decorative and hidden from assistive technology, drawn at the size, in the ink and in the place of a pull-request row's glyph (see *Pull-Request Rows in the Workspace Tree*), so that every second-level row leads with a mark and the mark tells a change from a pull request. The glyph SHALL start on the edge its top-level row's glyph starts on (see **No indentation** above). After the glyph, line 1 SHALL display the change's `proposal.md` title when one is extractable (see *Proposal Title Extraction*) — falling back, for a git singleton, to the logical change name, and for a flat-workspace change row, to its directory name. When a git singleton's line 1 shows the proposal title, the row SHALL expose the logical change name via its hover tooltip so the directory identity stays recoverable. The label SHALL render with slightly heavier weight than the tree's meta text so it reads as the row's heading, and on a two-line row SHALL own the full row width — no trailing branch chip or status meta shares the line — except for the favorite toggle's reserved trailing slot (see *Change-Row Favorite Toggle*); it SHALL ellipsize against that slot when it exceeds the available width. On a one-line row the label SHALL share the line with the favorite toggle's reserved slot and then the status, in that order, and SHALL ellipsize against them. Line 1 carries no worktree identity, swatch, or colour tint on its text.

**Line 2 (detail).** Where a row has a line 2, it SHALL render at the tree's dense meta type tier, visually subordinate, and SHALL be indented to begin at line 1's text origin (past the glyph) so it reads as belonging to the row above it. Line 2 SHALL place what identifies the row's worktrees or its change on its leading edge, where the row carries any, and status on its trailing edge:

- **Leading edge.** For a git singleton row the leading edge SHALL show no branch chip, no worktree folder name and no other worktree identity (see *Workspace Row Ordering by Branch*). It SHALL show the row's divergence label when present (per *Per-Instance Divergence Label*) and then its uncommitted-spec label when present (per *Working-Tree Status Indicators*); these are what give such a row a line 2. For a **logical-change row with two or more rendered instances** the leading edge SHALL show an **instance-count chip** (`2 worktrees`) as an outlined chip (per *visual-identity → Outlined Chip Badges*), untinted, and SHALL name no branch: the instances' branches are named in the change header's instance switcher (see *Instance Switcher in the Change Header*). The default instance's uncommitted-spec label, when present, SHALL follow the chip. A flat-workspace change row has no git worktree identity; in its place the leading edge SHALL show the change's identifier (`changeId`), the same identifier the row shows today, which SHALL give up width only when the line is full.
- **Status (trailing).** Line 2 SHALL carry the row's existing status elements, with their existing presence rules, on its trailing edge; a one-line row carries them at the trailing edge of line 1. For a **git singleton row** these are the task-progress meter while work is in progress or the completion ✓ when every task is complete (per *Change-Row Completion Glyph* and the *Task Progress Meter* requirement in `visual-identity`), and then the relative modification time. For a **multi-instance logical-change row** the status elements are those of the change's **default instance** (see *Workspace Tree Hierarchy*), and no divergence label is shown on the row: divergence is a per-instance property and is shown per instance in the change header's switcher. For a **flat-workspace change row** the only status element is the completion ✓ when every task is complete; a flat-workspace row carries no progress meter, modification time, or divergence label.
- **The time ends the line.** On every change row that shows a time, the time SHALL be the last cell of its line, after the progress meter or the completion ✓, and no label SHALL follow it, so the times of a column of rows end on one edge. A time within the last hour SHALL be set in the primary ink, where the others are in the faint ink, so what just moved is found without reading the column.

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
- **AND** the row shows the task-progress meter (or completion ✓) and relative modification time on its trailing edge: of line 1 when it is a one-line row, of line 2 otherwise
- **AND** no visible branch heading is rendered

#### Scenario: A detached-HEAD singleton is named by its heading

- **WHEN** a git singleton instance's worktree is not on a named branch
- **THEN** the row shows no worktree folder name
- **AND** the accessible group name is the worktree folder basename

#### Scenario: Flat-workspace change row uses two lines with a meta-only detail line

- **WHEN** a change is rendered as a flat-workspace change row under a non-git workspace node
- **THEN** line 1 shows the change's title (or its change-id when no title is present)
- **AND** line 2 shows the change's `changeId` on its leading edge and the completion ✓ (when complete) on its trailing edge, with no branch, worktree folder, progress meter, modification time, or divergence label

#### Scenario: Multi-instance change renders one row with an instance count

- **WHEN** a logical change has two or more rendered instances
- **THEN** it renders as exactly one two-line row
- **AND** line 2's leading edge shows an untinted instance-count chip naming the number of worktrees and no branch
- **AND** line 2's trailing edge shows the default instance's progress meter (or completion ✓) and then its relative modification time, and the row shows no divergence label

#### Scenario: Completed sole change row shows its completion glyph on the detail line

- **WHEN** a sole change row's change has at least one task and every task is complete
- **THEN** the row's trailing status shows the completion ✓ in place of the progress meter, on line 2 or, for a one-line row, on line 1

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
- **THEN** its row is one line: the glyph, the title, the favorite toggle's slot, then the progress meter or completion ✓ and the relative time
- **AND** the row is shorter than a two-line row by line 2 and the gap above it
- **AND** its relative time ends on the edge a two-line row's does
- **AND** the row keeps its workspace-colour rail, or the completion rail when every task is complete

#### Scenario: A status chip keeps the second line

- **WHEN** a git singleton's spec is untracked or modified, or its worktree carries a divergence label
- **THEN** its row is two lines, with the title alone on line 1 and the label on line 2's leading edge
- **AND** line 2's trailing edge shows the progress meter or the completion ✓ and then the time, which ends the line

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

### Requirement: Pull-Request Rows in the Workspace Tree

While the BitBucket or the GitHub pull-request feature is enabled, every pull request its snapshot lists SHALL be a **pull-request row** of the workspace tree, in the desktop application and the browser skin: every row of the BitBucket snapshot, and every row of both lists of the GitHub snapshot (see the *BitBucket Pull Requests in the Workspace Tree* requirement in the `bitbucket-pull-requests` capability and the *GitHub Pull Requests in the Workspace Tree* requirement in the `github-pull-requests` capability). A provider that is disabled, or whose snapshot has not been read yet, SHALL contribute no row. The tree SHALL be the only list of these pull requests, and SHALL offer no filter of its own over them: the tree's filter narrows them with every other row (see *Workspace Tree Filter*).

**Placement.** A pull-request row is a second-level row and a leaf. A pull request SHALL have one row under **every** registered repository it belongs to (see the *Pull Requests Belong to Tracked Repositories* requirement in the `pull-request-worktree-links` capability), in that repository's Repo group, inside the branch group that *Workspace Row Ordering by Branch* assigns it. A pull request that belongs to two registered clones therefore has two rows. A pull request that belongs to no registered repository SHALL have one row in the Other repositories section (see *Other Repositories Section*). A flat workspace SHALL hold no pull-request row. Where a pull request and a change are the only rows of one branch group, the pull request's row there SHALL be the merged row it shares with that change (see *Merged Change and Pull-Request Row*): it is placed, counted, opened and selected as this requirement states, and differs only where that requirement says so.

The pull-request snapshots and the links snapshot are separate reads that arrive in either order. A pull request a provider's snapshot lists and the links snapshot held does not name yet (see *The Pull-Request Links Snapshot* in the `pull-request-worktree-links` capability) SHALL have no row until the links snapshot names it. It SHALL NOT be shown in the Other repositories section meanwhile, and the selection SHALL NOT be revealed there. A pull request without a web URL has no entry to wait for and SHALL be listed at once.

**Top-level rows.** A top-level row with at least one pull-request row beneath it SHALL show their number beside its change count, with the accessible name "n pull requests" ("1 pull request" for one). A top-level row with none SHALL show no such number. A Repo group with pull-request rows and no active change SHALL show those rows beneath it (see *Workspace Tree Hierarchy*).

**Content.** A pull-request row SHALL render as a title line and a line of signals within a single row, in one layout shared by both providers:

- **Line 1** SHALL show a pull-request glyph and the pull request's title. The title is the row's label, the text first-letter typeahead matches (see *Workspace Tree Keyboard Navigation*), and it SHALL ellipsize when it exceeds the available width.
- **Line 2** SHALL show, in this order: `#` followed by the pull request's number; the **target**, an arrow followed by the destination branch, only when the destination branch is not the default branch of the repository the row is listed under; the draft marker and the conflict marker, where they apply; on a row awaiting the viewer's review, a "Review" tag; the review cell, the checks indicator and the open-task count or the unresolved-conversation count; on a row awaiting the viewer's review, the author's login, last; and, at the trailing edge of its first line, the updated time relative to now. Which of these a provider's rows carry, and when each is omitted, is stated by that provider's requirement.

A top-level row already names its repository's default branch, so a pull request into it says nothing by repeating it, and one into any other branch stands out. Under an other-repository row, whose default branch is not known, the target SHALL always be shown. Branch names SHALL be compared exactly. The row's tooltip SHALL name the destination branch whether or not line 2 does.

When line 2's items do not fit the row's width they SHALL wrap beneath the number, and the row grows by a line; no item SHALL be clipped or dropped. The review cell, the checks indicator and the count SHALL wrap together, as one unit. Only the target and the author's login MAY ellipsize. The author's login is the last item and the one that gives up width: it SHALL take the room the line has left and be cut short there, and SHALL move to a further line only when not even a few characters of it fit, so the items before it keep their places from row to row.

The checks indicator SHALL be as loud as what it asks for: failing checks SHALL read "Failing" in the warning ink, pending checks "Pending" in the ink of the line, and passing checks SHALL be a quiet dot. No two states SHALL differ by colour alone. The updated time SHALL take the primary ink while it is within the last hour, as a change row's time does (see *Two-Line Change-Row Layout*). The "Review" tag and the conflict marker SHALL share one outlined shape in every theme.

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
- **AND** line 2 shows `#42`, no target, the draft marker, the review cell, the checks indicator reading "Failing", the count two for conversations, and the relative updated time at the trailing edge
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
- **THEN** the first reads "Failing" in the warning ink, the second "Pending" in the ink of its line, and the third shows a dot
- **AND** no two of them differ by colour alone

### Requirement: Merged Change and Pull-Request Row

A change and the pull request that carries it are one piece of work. Where they are the only rows of a branch group, the Repo group SHALL draw them as a single **merged row**, in the desktop application and the browser skin, in place of the change row and the pull-request row.

**When.** A branch group (see *Workspace Row Ordering by Branch*) SHALL be drawn as a merged row when, and only when, all of these hold:

- it is a worktree's group, not a not-checked-out one;
- it holds exactly one change, and that change has exactly one rendered instance;
- it holds exactly one pull request, and that pull request has a web URL, so it can be opened.

Every other group SHALL keep a row per change and a row per pull request. A group SHALL become a merged row, and stop being one, as its rows come and go, without a restart.

**What it is.** A merged row is a second-level row and a leaf, and the tree stays two levels. It is the pull request's row (see *Pull-Request Rows in the Workspace Tree*) that also stands for the change; it is not a change row. The top-level row's change count and pull-request count SHALL count the change and the pull request as they would with two rows.

**Content.** The row SHALL render two lines:

- **Line 1** SHALL show the pull-request glyph and the pull request's title, as a pull-request row does. It SHALL NOT show the change's title or name.
- **Line 2, leading edge** SHALL show the pull request's number, target, markers, review tag, author and signals, exactly as a pull-request row's line 2 does.
- **Line 2, trailing edge** SHALL show the change's status, as a single-instance change row's line 2 does (see *Two-Line Change-Row Layout*): the divergence label when present and the uncommitted-spec label when present, then the task-progress meter or the completion ✓, and last one relative time, which ends the line as it does on a change row. The time SHALL be the later of the change's modification time and the pull request's updated time, so the row says when the work last moved.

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

### Requirement: Other Repositories Section

Pull requests that belong to no registered repository (see the *Pull Requests Belong to Tracked Repositories* requirement in the `pull-request-worktree-links` capability) SHALL be listed in an **Other repositories** section of the workspace tree, after the last workspace's rows. These are the pull requests of repositories that are not registered or are disabled, and any pull request listed without a web URL. The section SHALL be headed by a label reading "Other repositories". The label is not a tree row: it SHALL NOT be focusable, activatable or selectable. While no such pull request is listed, neither the section nor its label SHALL be rendered.

**Groups.** The section SHALL hold one **other-repository row** per provider and destination repository, comparing the repository's `owner/repo` ignoring ASCII case. An other-repository row is a top-level row that always shows the rows beneath it, as every top-level row does (see *Workspace Tree Hierarchy*). The row SHALL be labelled `owner/repo`, SHALL name its provider in its meta and in its tooltip, and SHALL show the number of pull-request rows beneath it with the accessible name "n pull requests". The rows SHALL be ordered by `owner/repo`, and by provider, BitBucket before GitHub, where both providers list a repository of the same name.

Nothing local stands behind an other-repository row, so it SHALL select nothing and open nothing: a click on it, and Enter or Space while it holds focus, SHALL NOT change the detail pane, the tree's selection or the address, and SHALL leave its rows shown. For the same reason it SHALL show no swatch, no dirty indicator and no change count. It SHALL lead with its provider's mark, in the muted ink, in the box every top-level row's glyph fills (see *Top-Level Row Display Name and Swatch*), so its label starts on the edge every top-level label starts on.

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
