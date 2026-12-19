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
- **AND** the full task-progress meter stays, so the row still reads as complete

#### Scenario: Keyboard focus uses the shadow-focus recipe

- **WHEN** a row-grammar surface other than a workspace-tree row receives keyboard focus
- **THEN** it renders `box-shadow: var(--shadow-focus)` with `outline: none`
- **AND** the 2px accent ring clears at least 3:1 against `--bg`
- **AND** a workspace-tree row instead draws its 2px accent ring inside its own box, whole on all four sides

#### Scenario: A neutral selection still has an edge

- **WHEN** a row is selected in a theme whose selection fill is neutral
- **THEN** the row shows the fill and a 2px neutral edge on its inline-start side
- **AND** it is told from a hovered row by more than the depth of its fill

### Requirement: Outlined Chip Badges

Status badges (e.g., `DIVERGED`, branch-name labels, change-id labels, count badges) SHALL render as outlined chips with `border: 1px solid <color>`, `background: transparent`, `text-transform: uppercase` (where applicable), `letter-spacing: 0.05em`, `font-family: var(--font-mono)`, and `font-size: var(--text-xs)`. The previous tinted-fill pill style MUST NOT be used.

Where horizontal space is tight, a status indicator MAY collapse to a 4px circular dot rendered in the same color (`--warn` for problem states, `--ok` for healthy states). A dot indicator SHALL always carry a `title` attribute with the full label for hover disclosure and accessibility.

A pull request's build mark (see *Build Mark* in the `spec-browser` capability) is a stroked glyph, neither a chip nor a status dot, and carries no fill beyond its own lines and no glow.

Informational chips and status dots SHALL remain outlined / transparent and SHALL NOT carry any `box-shadow` glow or halo. The accent and status glow tokens (`--accent-glow`, `--shadow-accent`, `--shadow-accent-strong`, `--glow-ok`) are reserved EXCLUSIVELY for the selected tree row, the primary button, focused inputs, the focus ring, and the in-progress meter.

The row grammar sanctions exactly **three** filled elements. Two are symmetric — the two task-states of a change: the **task-progress meter** (see the *Task Progress Meter* requirement) is a fill inside an outlined track, in `--ok` while work is in progress and in `--ok-strong` once every task is complete, which is how a workspace-tree row shows a finished change, and the **completion mark** (see the *Completion Styling* requirement) is the *done* fill, a solid `--ok-strong` disc with a knocked-out check, on the surfaces that mark completion with a glyph (the change header's Tasks tab, a completed section) and on no workspace-tree row. The third is the **favorite star** (see the *Change-Row Favorite Toggle* requirement in the `spec-browser` capability): a solid star glyph in `--accent` ink marking a favorited change row — a glyph-ink fill like the completion mark. None of these is a chip fill; the selected-row accent wash and the primary-button fill are governed by the *Tree Row Selection Model* and *Accent Color* requirements respectively. No OTHER chip, badge, or status dot SHALL use a filled background. Of the three sanctioned filled elements only the in-progress meter MAY carry a glow (its optional `--glow-ok` halo); the completion mark and the favorite star SHALL carry none, so the reserved-glow set above is unchanged. Outside the row grammar, the markdown view's checked task checkbox (see the *Markdown Task-Checkbox Treatment* requirement) is the document-surface sibling of the completion mark — a sanctioned `--ok-strong` done fill with a knocked-out check, likewise glow-free — so the reserved-glow set above remains unchanged.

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

- **WHEN** a row renders the task-progress meter or the completion disc or the favorite star alongside outlined chips (change-id, divergence) and status dots
- **THEN** the meter's fill (inside its outlined track), the completion disc, and the favorited row's solid star are the only elements with a filled, non-transparent background within the row grammar
- **AND** every other chip, badge, and dot in the row remains outlined or transparent-backed
- **AND** only the in-progress meter carries an `--ok` glow; the completion disc and the favorite star carry none

### Requirement: Task Progress Meter

Task progress in workspace-tree rows SHALL be rendered as a fixed-width fill meter rather than as a textual `completed/total` count. The meter SHALL consist of an outlined track — `border: var(--border-width) solid var(--border-strong)`, the stronger edge so that an empty track still reads as a meter that has not started, transparent background, `border-radius: var(--radius-sm)`, a fixed inline width (≈56px), and a small fixed block height (≈4–6px) — containing a fill element rendered in `--ok` whose inline width is `completed / total` of the track. While at least one task is incomplete the fill SHALL NOT be drawn wider than 88% of the track, so that "one task left" is never drawn as done. The meter SHALL render no inline digits. In the dark scheme `--ok` is `#34d399` (9.34:1 on `--surface`).

The in-progress fill MAY carry a faint `--glow-ok` halo (`box-shadow: 0 0 8px -1px rgba(52, 211, 153, 0.45)` in dark) so that in-progress work reads as live. This is the single sanctioned `--ok` glow; the meter is not rendered at `total === 0`, and the complete meter SHALL carry no halo, so the halo is omitted on an empty track and at full completion.

The exact count SHALL be exposed non-visually rather than dropped: the meter SHALL carry `role="progressbar"` with `aria-valuemin` `0`, `aria-valuemax` equal to the total task count, `aria-valuenow` equal to the completed task count, and a `title` (and matching `aria-label`) of the form "N of M tasks".

The meter SHALL NOT be rendered when the change has no parseable tasks (`total === 0`).

**Complete.** At full completion (`completed === total`) the meter is a state of its own: the fill SHALL span the whole track, and the fill and the track's edge SHALL take `--ok-strong`, the done green, whatever ink a theme gives work in progress. A workspace-tree row SHALL show this full meter as its completion, and no completion glyph (see *Change-Row Completion Glyph* in the `spec-browser` capability), so a row's tasks are always the meter. A surface that marks completion with the completion disc instead (the change header's Tasks tab) SHALL hide the meter at full completion and show the disc.

The fill width MAY animate via a CSS `transition` so that a watcher-driven completion change visibly nudges the bar. This transition SHALL be disabled under `@media (prefers-reduced-motion: reduce)`.

#### Scenario: In-progress meter is an outlined track with a green fill

- **WHEN** the meter is rendered for a change with at least one incomplete task
- **THEN** it renders an outlined transparent-background track with an inner fill in `--ok`
- **AND** the fill's inline width is proportional to `completed / total`
- **AND** no digits are rendered inside the meter

#### Scenario: In-progress fill may carry a faint ok glow

- **WHEN** the in-progress meter fill is rendered
- **THEN** it MAY carry the `--glow-ok` halo
- **AND** the halo is omitted at zero tasks, where the meter is not rendered, and at full completion, where the complete fill carries none

#### Scenario: Count is exposed via aria and tooltip, not digits

- **WHEN** the meter is rendered
- **THEN** its element carries `role="progressbar"` with `aria-valuenow` = completed, `aria-valuemax` = total
- **AND** hovering the meter discloses a `title` of the form "N of M tasks"

#### Scenario: Meter is omitted at zero tasks and at full completion

- **WHEN** a change has no parseable tasks (`total === 0`)
- **THEN** no meter is rendered
- **WHEN** a change has every task complete (`completed === total`, `total > 0`) and the surface marks completion with the completion disc
- **THEN** no meter is rendered and the surface shows the disc instead

#### Scenario: Reduced motion disables the fill transition

- **WHEN** the OS reports `prefers-reduced-motion: reduce`
- **THEN** the meter's fill width changes without an animated transition

#### Scenario: A full meter is the done state

- **WHEN** a workspace-tree row renders the meter for a change whose every task is complete
- **THEN** the fill spans the whole track, and the fill and the track's edge are `--ok-strong`, with no glow
- **AND** the row renders no completion disc

#### Scenario: An unfinished meter never looks full

- **WHEN** the meter is rendered for a change with 19 of 20 tasks complete
- **THEN** its fill is drawn no wider than 88% of the track
- **AND** its `aria-valuenow` and its tooltip still state 19 of 20

### Requirement: Completion Styling

The workspace tree SHALL render completion in the success-green family rather than in a muted or dimmed neutral, so that a finished item reads as complete at a glance. This applies at three levels — the milestone completion glyph, a completed change's rail, and a completed leaf task — and at every level a colour-independent shape carries the "done" meaning while green provides reinforcement (so the signal survives colour-vision deficiency).

A dedicated foreground token `--ok-strong` SHALL provide the "done" green for the foreground marks, distinct from `--ok` (which is tuned as the fill inside the outlined task-progress meter). `--ok` used as a foreground on the light scheme's white `--surface` is only ~2.6:1 — below AA for text and below the 3:1 non-text floor — so `--ok-strong` SHALL be a deeper green: `#047857` on light (≥4.5:1 on `--surface`) and `#34d399` on dark (9.34:1 on `--surface`). `--ok` retains its role as the progress-meter fill and as the source hue for the `--ok-tint` tokens.

A token pair `--ok-tint` / `--ok-tint-strong` SHALL stay defined in every theme as a success wash and its deepened variant, for surfaces that need one; no workspace-tree row uses it (see below). The pair mirrors the `--accent-tint` / `--accent-tint-strong` selection-wash pair: `--ok-tint` SHALL use the `--accent-tint` alpha and `--ok-tint-strong` the `--accent-tint-strong` alpha over the `--ok` hue, in both schemes, so text contrast on it is no worse than on the already-accepted selection wash. These wash tokens SHALL derive from `--ok` (the bright green), not from `--ok-strong` (a foreground colour).

**Milestone completion glyph.** When a Section, the Tasks artifact node, or a whole change/instance is fully complete, the trailing completion glyph SHALL render as a solid `--ok-strong` disc with a knocked-out check (a check in `--surface`, punched through to the surface plane), NOT as a muted outline checkmark. This disc is the *done* fill sanctioned by the *Outlined Chip Badges* requirement. It SHALL carry no `box-shadow` glow or halo. It SHALL be visually distinct from a 4px status dot — larger (on the order of 15px) and carrying an interior check — so it is not mistaken for a status dot. A workspace-tree change row is the exception to the disc: its completion is the full task-progress meter in `--ok-strong` (see *Task Progress Meter*), and it renders no disc, because a check on a tree row is kept for a pull request's build (see *Build Mark* in the `spec-browser` capability).

**Completed-change rail.** A completed change row SHALL render its left rail in `--ok-strong`, replacing the workspace-palette-colour rail (`tree-row--rail-{color}`) it would otherwise show. The rail is **additive** reinforcement layered on the row's full task-progress meter: the full track (a colour-independent shape, since an unfinished meter is never drawn full) remains the primary "done" signal and SHALL NOT be removed. The row SHALL NOT wash its body: a finished change is the least pressing row in the tree and SHALL NOT be its loudest, and a fill on a tree row is kept for selection and hover (see the *Tree Row Selection Model* requirement). A completed change row therefore hovers and is selected exactly as any other row, and selection overrides its rail.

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
- **AND** the full task-progress meter remains rendered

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
- **AND** their completion is signalled by the full meter, the completion disc, the rail or green struck text

#### Scenario: Completed leaf task is green and struck

- **WHEN** a leaf task is complete
- **THEN** its label renders in `--ok-strong` with `text-decoration: line-through`
- **AND** it does not render the filled completion disc

#### Scenario: Done state reads without colour

- **WHEN** any completed item is rendered
- **THEN** a colour-independent shape signals completion — the check inside the disc for a milestone, the full track of a change row's meter, the line-through for a leaf task
- **AND** the green (`--ok-strong`) reinforces but is not the sole carrier of the completion meaning
