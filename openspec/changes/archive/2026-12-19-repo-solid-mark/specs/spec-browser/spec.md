## MODIFIED Requirements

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

### Requirement: Two-Line Change-Row Layout

A change row — the **sole row for its change**, since the tree renders exactly one row per change (see *Workspace Tree Hierarchy*) — SHALL render as a single selectable row of one line or of two stacked lines, by what it has to say. Exactly two row types are change rows:

- a **logical-change row** — one row per git logical change, whatever its rendered instance count; and
- a **flat-workspace change row** — a `ChangeData` row rendered directly under a non-git workspace node.

Repo-group and workspace header rows are excluded and SHALL remain single-line. A pull-request row is not a change row: its two lines are specified by *Pull-Request Rows in the Workspace Tree*.

**One line or two.** A change row SHALL have a line 2 only while it has something to show on line 2's leading edge: an instance-count chip, a flat-workspace change's identifier, a divergence label, or an uncommitted spec state. A row with none of these — a git singleton whose spec is committed and whose worktree has not diverged — SHALL be a **one-line row**: it has no line 2 and no space reserved for one, and its status (the task-progress meter or the completion ✓, and the relative modification time) SHALL end line 1 at the row's trailing edge, at line 2's type tier, with the relative time ending on the edge a two-line row's trailing status ends on. A row SHALL change between the two forms as what it has to say changes. Where another requirement says "two-line change row" of the rail, selection or hover, it means a change row in either form.

**No indentation.** A second-level row — a change row, a pull-request row or a merged row — SHALL NOT be indented beneath its top-level row: it SHALL start on the leading edge its top-level row's content starts on, so its glyph starts on the edge the top-level row's name starts on. What tells the two levels apart is the top-level row's hairline, the thicker head of its rail, its heavier name and its trailing chips, and the second-level row's glyph.

**Line 1 (primary).** Line 1 SHALL lead with a **change glyph**: a document mark, decorative and hidden from assistive technology, drawn at the size, in the ink and in the place of a pull-request row's glyph (see *Pull-Request Rows in the Workspace Tree*), so that every second-level row leads with a mark and the mark tells a change from a pull request. The glyph SHALL start on the edge its top-level row's name starts on (see **No indentation** above). After the glyph, line 1 SHALL display the change's `proposal.md` title when one is extractable (see *Proposal Title Extraction*) — falling back, for a git singleton, to the logical change name, and for a flat-workspace change row, to its directory name. When a git singleton's line 1 shows the proposal title, the row SHALL expose the logical change name via its hover tooltip so the directory identity stays recoverable. The label SHALL render with slightly heavier weight than the tree's meta text so it reads as the row's heading, and on a two-line row SHALL own the full row width — no trailing branch chip or status meta shares the line — except for the favorite toggle's reserved trailing slot (see *Change-Row Favorite Toggle*); it SHALL ellipsize against that slot when it exceeds the available width. On a one-line row the label SHALL share the line with the favorite toggle's reserved slot and then the status, in that order, and SHALL ellipsize against them. Line 1 carries no worktree identity, swatch, or colour tint on its text.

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
