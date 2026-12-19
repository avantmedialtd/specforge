## MODIFIED Requirements

### Requirement: Two-Line Change-Row Layout

A change row — the **sole row for its change**, since the tree renders exactly one row per change (see *Workspace Tree Hierarchy*) — SHALL render as a single selectable row of one line or of two stacked lines, by what it has to say. Exactly two row types are change rows:

- a **logical-change row** — one row per git logical change, whatever its rendered instance count; and
- a **flat-workspace change row** — a `ChangeData` row rendered directly under a non-git workspace node.

Repo-group and workspace header rows are excluded and SHALL remain single-line. A pull-request row is not a change row: its two lines are specified by *Pull-Request Rows in the Workspace Tree*.

**One line or two.** A change row SHALL have a line 2 only while it has something to show on line 2's leading edge or a status chip: an instance-count chip, a flat-workspace change's identifier, a divergence label, or an uncommitted spec state. A row with none of these — a git singleton whose spec is committed and whose worktree has not diverged — SHALL be a **one-line row**: it has no line 2 and no space reserved for one, and its status (the task-progress meter or the completion ✓, and the relative modification time) SHALL end line 1 at the row's trailing edge, at line 2's type tier, with the relative time ending on the edge a two-line row's trailing status ends on. A row SHALL change between the two forms as what it has to say changes. Where another requirement says "two-line change row" of the rail, the completion wash, selection or hover, it means a change row in either form.

**No indentation.** A second-level row — a change row, a pull-request row or a merged row — SHALL NOT be indented beneath its top-level row: it SHALL start on the leading edge its top-level row's content starts on, so its glyph sits under the top-level row's swatch slot. What tells the two levels apart is the top-level row's hairline, swatch and trailing chips, and the second-level row's glyph and rail.

**Line 1 (primary).** Line 1 SHALL lead with a **change glyph**: a document mark, decorative and hidden from assistive technology, drawn at the size, in the ink and in the place of a pull-request row's glyph (see *Pull-Request Rows in the Workspace Tree*), so that every second-level row leads with a mark and the mark tells a change from a pull request. The glyph SHALL start on the edge its top-level row's swatch slot starts on (see **No indentation** above). After the glyph, line 1 SHALL display the change's `proposal.md` title when one is extractable (see *Proposal Title Extraction*) — falling back, for a git singleton, to the logical change name, and for a flat-workspace change row, to its directory name. When a git singleton's line 1 shows the proposal title, the row SHALL expose the logical change name via its hover tooltip so the directory identity stays recoverable. The label SHALL render with slightly heavier weight than the tree's meta text so it reads as the row's heading, and on a two-line row SHALL own the full row width — no trailing branch chip or status meta shares the line — except for the favorite toggle's reserved trailing slot (see *Change-Row Favorite Toggle*); it SHALL ellipsize against that slot when it exceeds the available width. On a one-line row the label SHALL share the line with the favorite toggle's reserved slot and then the status, in that order, and SHALL ellipsize against them. Line 1 carries no worktree identity, swatch, or colour tint on its text.

**Line 2 (detail).** Where a row has a line 2, it SHALL render at the tree's dense meta type tier, visually subordinate, and SHALL be indented to begin at line 1's text origin (past the glyph) so it reads as belonging to the row above it. Line 2 SHALL place what identifies the row's worktrees or its change on its leading edge, where the row carries any, and status on its trailing edge:

- **Leading edge.** For a git singleton row the leading edge SHALL be empty: the row SHALL show no branch chip, no worktree folder name and no other worktree identity (see *Workspace Row Ordering by Branch*). The status elements are then the only content of line 2, where the row has one. For a **logical-change row with two or more rendered instances** the leading edge SHALL show an **instance-count chip** (`2 worktrees`) as an outlined chip (per *visual-identity → Outlined Chip Badges*), untinted, and SHALL name no branch: the instances' branches are named in the change header's instance switcher (see *Instance Switcher in the Change Header*). A flat-workspace change row has no git worktree identity; in its place the leading edge SHALL show the change's identifier (`changeId`), the same identifier the row shows today.
- **Status (trailing).** Line 2 SHALL carry the row's existing status elements, with their existing presence rules, on its trailing edge; a one-line row carries them at the trailing edge of line 1. For a **git singleton row** these are the task-progress meter while work is in progress or the completion ✓ when every task is complete (per *Change-Row Completion Glyph* and the *Task Progress Meter* requirement in `visual-identity`), the relative modification time, and the divergence label when present (per *Per-Instance Divergence Label*). For a **multi-instance logical-change row** the status elements are those of the change's **default instance** (see *Workspace Tree Hierarchy*), and no divergence label is shown on the row: divergence is a per-instance property and is shown per instance in the change header's switcher. For a **flat-workspace change row** the only status element is the completion ✓ when every task is complete; a flat-workspace row carries no progress meter, modification time, or divergence label.

**Workspace-colour rail.** A sole change row SHALL tint its inline-start border — the 2px slot the selection bar occupies — with the owning workspace's palette colour, so each change reads as belonging to its workspace. While the row is selected the selection bar (the 2px `--accent` border, per *visual-identity → Tree Row Selection Model*) SHALL take precedence and replace the rail; the rail SHALL reappear when the row is deselected. A workspace with no configured palette colour renders no rail. Header rows and the other excluded row types do not render the rail.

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
- **AND** line 2's trailing edge shows the default instance's progress meter (or completion ✓) and relative modification time, and no divergence label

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
- **AND** the two glyphs share one leading edge, the edge the repository row's swatch slot starts on, and each row's line 2, where it has one, starts at its own title's edge
- **AND** neither glyph is exposed to assistive technology

#### Scenario: A change row with nothing more to say is one line

- **WHEN** a git logical change has exactly one instance, its spec is committed and its worktree has not diverged
- **THEN** its row is one line: the glyph, the title, the favorite toggle's slot, then the progress meter or completion ✓ and the relative time
- **AND** the row is shorter than a two-line row by line 2 and the gap above it
- **AND** its relative time ends on the edge a two-line row's does
- **AND** the row keeps its workspace-colour rail, or the completion rail and wash when every task is complete

#### Scenario: A status chip keeps the second line

- **WHEN** a git singleton's spec is untracked or modified, or its worktree carries a divergence label
- **THEN** its row is two lines, with the title alone on line 1 and the status and the chip on line 2's trailing edge

#### Scenario: Second-level rows are not indented

- **WHEN** a repository lists a change row, a pull-request row and a merged row
- **THEN** each row's glyph starts on the edge the repository row's swatch slot starts on
- **AND** no second-level row carries a leading indent of its own
