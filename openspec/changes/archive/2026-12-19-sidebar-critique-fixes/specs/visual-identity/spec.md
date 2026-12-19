## ADDED Requirements

### Requirement: Completion Styling

The workspace tree SHALL render completion in the success-green family rather than in a muted or dimmed neutral, so that a finished item reads as complete at a glance. This applies at three levels — the milestone completion glyph, a completed change's rail, and a completed leaf task — and at every level a colour-independent shape carries the "done" meaning while green provides reinforcement (so the signal survives colour-vision deficiency).

A dedicated foreground token `--ok-strong` SHALL provide the "done" green for the foreground marks, distinct from `--ok` (which is tuned as the fill inside the outlined task-progress meter). `--ok` used as a foreground on the light scheme's white `--surface` is only ~2.6:1 — below AA for text and below the 3:1 non-text floor — so `--ok-strong` SHALL be a deeper green: `#047857` on light (≥4.5:1 on `--surface`) and `#34d399` on dark (9.34:1 on `--surface`). `--ok` retains its role as the progress-meter fill and as the source hue for the `--ok-tint` tokens.

A token pair `--ok-tint` / `--ok-tint-strong` SHALL stay defined in every theme as a success wash and its deepened variant, for surfaces that need one; no workspace-tree row uses it (see below). The pair mirrors the `--accent-tint` / `--accent-tint-strong` selection-wash pair: `--ok-tint` SHALL use the `--accent-tint` alpha and `--ok-tint-strong` the `--accent-tint-strong` alpha over the `--ok` hue, in both schemes, so text contrast on it is no worse than on the already-accepted selection wash. These wash tokens SHALL derive from `--ok` (the bright green), not from `--ok-strong` (a foreground colour).

**Milestone completion glyph.** When a Section, the Tasks artifact node, or a whole change/instance is fully complete, the trailing completion glyph SHALL render as a solid `--ok-strong` disc with a knocked-out check (a check in `--surface`, punched through to the surface plane), NOT as a muted outline checkmark. This disc is the *done* fill sanctioned by the *Outlined Chip Badges* requirement. It SHALL carry no `box-shadow` glow or halo. It SHALL be visually distinct from a 4px status dot — larger (on the order of 15px) and carrying an interior check — so it is not mistaken for a status dot.

**Completed-change rail.** A completed change row SHALL render its left rail in `--ok-strong`, replacing the workspace-palette-colour rail (`tree-row--rail-{color}`) it would otherwise show. The rail is **additive** reinforcement layered on the milestone completion disc: the disc (a colour-independent shape) remains the primary "done" signal and SHALL NOT be removed or replaced. The row SHALL NOT wash its body: a finished change is the least pressing row in the tree and SHALL NOT be its loudest, and a fill on a tree row is kept for selection and hover (see the *Tree Row Selection Model* requirement). A completed change row therefore hovers and is selected exactly as any other row, and selection overrides its rail.

**Completed leaf task.** A completed leaf task row SHALL render its label in `--ok-strong` and SHALL retain its `text-decoration: line-through`. The line-through is the colour-independent "done" signal for a leaf task (which carries no glyph); the green is reinforcement. A completed leaf task SHALL NOT receive the filled completion disc — the disc is reserved for milestone completion (Section / change), keeping the atom lighter than the milestone.

The foreground green `--ok-strong` covers the disc fill, the rail, and the completed-task label; the disc's knocked-out check resolves from `--surface`. `--ok-strong` clears AA for the completed-task text in both schemes, and `--text` on the `--ok-tint` wash clears at least 4.5:1 in both schemes wherever a surface uses it.

#### Scenario: Milestone completion glyph is a filled ok disc

- **WHEN** a Section, the Tasks artifact node, or a whole change is fully complete and its trailing completion glyph is rendered
- **THEN** the glyph is a solid `--ok-strong` disc with a knocked-out `--surface` check, not a muted outline checkmark
- **AND** the disc carries no glow
- **AND** the disc is larger than, and distinguishable from, a 4px status dot

#### Scenario: Completed change shows an ok rail and no wash

- **WHEN** an unselected change row is fully complete
- **THEN** its left rail renders in `--ok-strong` rather than in the workspace palette colour
- **AND** the row's body carries no wash
- **AND** the milestone completion disc remains rendered

#### Scenario: Hover over a completed change is the neutral hover

- **WHEN** the user hovers over an unselected completed change row
- **THEN** the row takes the neutral `--surface-2` hover background, as any other row does
- **AND** the row renders no `--accent` bar, accent wash, or glow

#### Scenario: Selection overrides the completed-change rail

- **WHEN** a fully-complete change row is selected
- **THEN** the selection fill and edge are shown, overriding the `--ok-strong` completion rail
- **AND** when the row is deselected the `--ok-strong` rail returns

#### Scenario: No completed row is washed

- **WHEN** a fully-complete change's row, Sections, Tasks artifact node and leaf tasks are rendered
- **THEN** none of them receives an `--ok-tint` background wash
- **AND** their completion is signalled by the completion disc, the rail or green struck text

#### Scenario: Completed leaf task is green and struck

- **WHEN** a leaf task is complete
- **THEN** its label renders in `--ok-strong` with `text-decoration: line-through`
- **AND** it does not render the filled completion disc

#### Scenario: Done state reads without colour

- **WHEN** any completed item is rendered
- **THEN** a colour-independent shape signals completion — the check inside the disc for a milestone, the line-through for a leaf task
- **AND** the green (`--ok-strong`) reinforces but is not the sole carrier of the completion meaning

## MODIFIED Requirements

### Requirement: Tree Row Selection Model

A selected row in the workspace tree (and in any other list surface that conforms to the row grammar, such as the settings workspaces list) SHALL render a 2px solid `--accent` left bar AND a full-row `--accent-tint` background wash, together with a soft accent glow via `--shadow-accent` (a 1px accent edge plus a low-alpha, wide-blur outward glow capped at 0.35 alpha). The `--text` label SHALL retain at least 4.5:1 on the wash. Inline links rendered on a selected row SHALL use `--accent-hover` rather than `--accent`. Hover over an already-selected row SHALL deepen the wash to `--accent-tint-strong`.

Hover state on an UNSELECTED row SHALL render `background: var(--surface-2)` uniformly on every row, regardless of depth, with no accent bar and no glow. A completed change row is no exception: it carries no wash of its own (see the *Completion Styling* requirement), so it hovers as every other row does. Keyboard focus SHALL render the `--shadow-focus` recipe (a `--bg`-colored gap, then a 2px `--accent` ring, then an `--accent-glow` halo) via `box-shadow` with `outline: none`, replacing the previous flat outline — except on a workspace-tree row, which SHALL draw a 2px `--accent` ring INSIDE its own box. Tree rows span a scroll port that clips them, and the row beneath paints over the edge between them, so an outer ring there shows as two slivers.

The prior prohibition on an `--accent-tint` selection background is explicitly LIFTED; the wash + bar + glow together are the selection signal. A fill on a tree row SHALL mean selection or hover and nothing else: a completed row has no wash, so the selection fill never competes with one.

In every theme the selected row SHALL carry an edge or an outline besides its fill. A fill alone sits one step from the hover wash and does not mark the current row for a reader with low vision. A theme whose selection is a neutral fill SHALL draw the 2px inline-start edge in a neutral ink that clears 3:1 against the sidebar's plane. Clipping of the outer glow halo by an `overflow: hidden` / `auto` ancestor is acceptable — the 2px accent ring/bar remains visible and AA-compliant.

#### Scenario: Selected row in the tree

- **WHEN** the user clicks an unselected tree row
- **THEN** the row renders a 2px left bar in `--accent`, a full-row `--accent-tint` background wash, and an `--shadow-accent` glow
- **AND** the `--text` label retains at least 4.5:1 contrast on the wash

#### Scenario: Hover does not borrow selection styling

- **WHEN** the user hovers over an unselected tree row, a completed change row included
- **THEN** the row background is `--surface-2` on every such row, regardless of depth
- **AND** the row renders no accent bar, wash, or glow

#### Scenario: Hover over an unselected completed change row

- **WHEN** the user hovers over an unselected completed change row
- **THEN** the row's background is `--surface-2`, as on any other row, and its `--ok-strong` rail stays
- **AND** the row renders no `--accent` bar, accent wash, or glow

#### Scenario: Hover over an already-selected row

- **WHEN** the user hovers over a row that is already selected
- **THEN** the wash deepens to `--accent-tint-strong`
- **AND** the body label remains at least 4.5:1 on the deepened wash

#### Scenario: Selection wins over completion on a selected completed row

- **WHEN** a row is both selected and fully complete
- **THEN** the selection fill and the selection edge are shown, overriding the `--ok-strong` rail
- **AND** the completion disc stays, so the row still reads as complete

#### Scenario: Keyboard focus uses the shadow-focus recipe

- **WHEN** a row-grammar surface other than a workspace-tree row receives keyboard focus
- **THEN** it renders `box-shadow: var(--shadow-focus)` with `outline: none`
- **AND** the 2px accent ring clears at least 3:1 against `--bg`
- **AND** a workspace-tree row instead draws its 2px accent ring inside its own box, whole on all four sides

#### Scenario: A neutral selection still has an edge

- **WHEN** a row is selected in a theme whose selection fill is neutral
- **THEN** the row shows the fill and a 2px neutral edge on its inline-start side
- **AND** it is told from a hovered row by more than the depth of its fill

### Requirement: Task Progress Meter

Task progress in workspace-tree rows SHALL be rendered as a fixed-width fill meter rather than as a textual `completed/total` count. The meter SHALL consist of an outlined track — `border: var(--border-width) solid var(--border-strong)`, the stronger edge so that an empty track still reads as a meter that has not started, transparent background, `border-radius: var(--radius-sm)`, a fixed inline width (≈56px), and a small fixed block height (≈4–6px) — containing a fill element rendered in `--ok` whose inline width is `completed / total` of the track, clamped to `[0, 1]`. The meter SHALL render no inline digits. In the dark scheme `--ok` is `#34d399` (9.34:1 on `--surface`).

The in-progress fill MAY carry a faint `--glow-ok` halo (`box-shadow: 0 0 8px -1px rgba(52, 211, 153, 0.45)` in dark) so that in-progress work reads as live. This is the single sanctioned `--ok` glow; because the meter is not rendered at `total === 0` or at `completed === total`, the halo is inherently omitted on an empty track and at full completion.

The exact count SHALL be exposed non-visually rather than dropped: the meter SHALL carry `role="progressbar"` with `aria-valuemin` `0`, `aria-valuemax` equal to the total task count, `aria-valuenow` equal to the completed task count, and a `title` (and matching `aria-label`) of the form "N of M tasks".

The meter SHALL NOT be rendered when the change has no parseable tasks (`total === 0`), and SHALL NOT be rendered at full completion (`completed === total`). At full completion the consuming row surfaces its trailing `✓` glyph in place of the meter, so the meter only ever depicts genuinely-in-progress work.

The fill width MAY animate via a CSS `transition` so that a watcher-driven completion change visibly nudges the bar. This transition SHALL be disabled under `@media (prefers-reduced-motion: reduce)`.

#### Scenario: In-progress meter is an outlined track with a green fill

- **WHEN** the meter is rendered for a change with at least one incomplete task
- **THEN** it renders an outlined transparent-background track with an inner fill in `--ok`
- **AND** the fill's inline width is proportional to `completed / total`
- **AND** no digits are rendered inside the meter

#### Scenario: In-progress fill may carry a faint ok glow

- **WHEN** the in-progress meter fill is rendered
- **THEN** it MAY carry the `--glow-ok` halo
- **AND** the halo is omitted at zero tasks and at full completion because the meter is not rendered in those states

#### Scenario: Count is exposed via aria and tooltip, not digits

- **WHEN** the meter is rendered
- **THEN** its element carries `role="progressbar"` with `aria-valuenow` = completed, `aria-valuemax` = total
- **AND** hovering the meter discloses a `title` of the form "N of M tasks"

#### Scenario: Meter is omitted at zero tasks and at full completion

- **WHEN** a change has no parseable tasks (`total === 0`)
- **THEN** no meter is rendered
- **WHEN** a change has every task complete (`completed === total`, `total > 0`)
- **THEN** no meter is rendered and the consuming row shows its trailing `✓` glyph instead

#### Scenario: Reduced motion disables the fill transition

- **WHEN** the OS reports `prefers-reduced-motion: reduce`
- **THEN** the meter's fill width changes without an animated transition

### Requirement: List-Row Vertical Rhythm Tuned for 4K @ 100%

The vertical padding of list-row-like surfaces SHALL be set so that rows read comfortably on a 4K display at 100% OS scale (one CSS px = one device px) without losing the dense-browser character of the sidebar. Specifically:

- The workspace tree row (`.tree-row`) SHALL use `--space-2` (8px) vertical padding (top and bottom), and the two lines of a two-line row SHALL sit `--space-1` (4px) apart.
- The settings workspaces row (`.workspace-row`) SHALL use `--space-4` (16px) vertical padding.
- The settings row (`.settings-row`) SHALL use `--space-3` (12px) vertical padding. It is the row every setting other than a registered workspace renders in (see the *Settings Rows* requirement in the `settings-view` capability).

The workspace tree row's inline padding SHALL be `--space-2` at its start, after the 2px selection reserve, and `--space-3` at its end, so that its trailing content ends on the edge the sidebar's header and footer buttons use.

The rows beneath a top-level row SHALL end `--space-2` short of the next top-level row's hairline. That room SHALL follow the last group of rows only: the workspace-colour rail SHALL stay unbroken between the branch groups of one repository.

#### Scenario: Tree row breathes at the retuned padding

- **WHEN** a workspace tree row is rendered
- **THEN** the row's computed `padding-top` and `padding-bottom` both resolve from `--space-2`
- **AND** the row's computed `padding-right` resolves from `--space-3`

#### Scenario: Settings workspaces row tracks the tree row

- **WHEN** a registered-workspace row is rendered in settings
- **THEN** the row's computed vertical padding resolves from `--space-4`
- **AND** the row does not feel visually tighter than a sidebar tree row at the same display scale

#### Scenario: Settings row breathes at its padding

- **WHEN** a settings row is rendered
- **THEN** the row's computed `padding-top` and `padding-bottom` both resolve from `--space-3`

#### Scenario: The last row of a repository clears the next hairline

- **WHEN** a repository with several branch groups is followed by another top-level row
- **THEN** `--space-2` of room separates its last row from the next top-level row's hairline
- **AND** no gap separates one of its branch groups from the next

### Requirement: Outlined Chip Badges

Status badges (e.g., `DIVERGED`, branch-name labels, change-id labels, count badges) SHALL render as outlined chips with `border: 1px solid <color>`, `background: transparent`, `text-transform: uppercase` (where applicable), `letter-spacing: 0.05em`, `font-family: var(--font-mono)`, and `font-size: var(--text-xs)`. The previous tinted-fill pill style MUST NOT be used.

Where horizontal space is tight, a status indicator MAY collapse to a 4px circular dot rendered in the same color (`--warn` for problem states, `--ok` for healthy states). A dot indicator SHALL always carry a `title` attribute with the full label for hover disclosure and accessibility.

Informational chips and status dots SHALL remain outlined / transparent and SHALL NOT carry any `box-shadow` glow or halo. The accent and status glow tokens (`--accent-glow`, `--shadow-accent`, `--shadow-accent-strong`, `--glow-ok`) are reserved EXCLUSIVELY for the selected tree row, the primary button, focused inputs, the focus ring, and the in-progress meter.

The row grammar sanctions exactly **three** filled elements. Two are symmetric — the two task-states of a change: the **task-progress meter** (see the *Task Progress Meter* requirement) is the *in-progress* fill, a fill rendered in `--ok` inside an outlined track, and the **completion mark** (see the *Completion Styling* requirement) is the *done* fill, a solid `--ok-strong` disc with a knocked-out check. The third is the **favorite star** (see the *Change-Row Favorite Toggle* requirement in the `spec-browser` capability): a solid star glyph in `--accent` ink marking a favorited change row — a glyph-ink fill like the completion mark. None of these is a chip fill; the selected-row accent wash and the primary-button fill are governed by the *Tree Row Selection Model* and *Accent Color* requirements respectively. No OTHER chip, badge, or status dot SHALL use a filled background. Of the three sanctioned filled elements only the in-progress meter MAY carry a glow (its optional `--glow-ok` halo); the completion mark and the favorite star SHALL carry none, so the reserved-glow set above is unchanged. Outside the row grammar, the markdown view's checked task checkbox (see the *Markdown Task-Checkbox Treatment* requirement) is the document-surface sibling of the completion mark — a sanctioned `--ok-strong` done fill with a knocked-out check, likewise glow-free — so the reserved-glow set above remains unchanged.

Missing-artifact rows are NOT represented as outlined chips; they follow the dim-row treatment defined in the spec-browser capability and the *Dim Row Style for Missing Artifacts* requirement.

#### Scenario: Divergence dot replaces a chip in dense rows

- **WHEN** divergence is indicated in a dense row where a full chip would not fit
- **THEN** a 4px circular dot in `--warn` (for diverged) or another status color is rendered instead
- **AND** the dot's container exposes a `title` attribute carrying the human-readable status label

#### Scenario: Chips and dots carry no glow

- **WHEN** a row renders informational chips (change-id, branch, DIVERGED, count) and status dots
- **THEN** none of them carry a `box-shadow` glow or halo
- **AND** the accent and status glow tokens appear only on the selected row, the primary button, focused inputs, the focus ring, and the in-progress meter

#### Scenario: The meter, completion mark, and favorite star are the only filled row elements

- **WHEN** a tree row renders the task-progress meter or the completion disc or the favorite star alongside outlined chips (change-id, divergence) and status dots
- **THEN** the meter's fill (inside its outlined track), the completion disc, and the favorited row's solid star are the only elements with a filled, non-transparent background within the row grammar
- **AND** every other chip, badge, and dot in the row remains outlined or transparent-backed
- **AND** only the in-progress meter carries an `--ok` glow; the completion disc and the favorite star carry none

## REMOVED Requirements

### Requirement: Completed-State Styling

**Reason**: Replaced by *Completion Styling*, added above. A completed change row no longer washes its body, and four scenario names described that wash.

**Migration**: None. The rail and the completion disc are unchanged; `--ok-tint` and `--ok-tint-strong` stay defined.
