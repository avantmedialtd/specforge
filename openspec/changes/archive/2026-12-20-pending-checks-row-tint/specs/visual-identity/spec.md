## MODIFIED Requirements

### Requirement: Tree Row Selection Model

A selected row in the workspace tree (and in any other list surface that conforms to the row grammar, such as the settings workspaces list) SHALL render a 2px solid `--accent` left bar AND a full-row `--accent-tint` background wash, together with a soft accent glow via `--shadow-accent` (a 1px accent edge plus a low-alpha, wide-blur outward glow capped at 0.35 alpha). The `--text` label SHALL retain at least 4.5:1 on the wash. Inline links rendered on a selected row SHALL use `--accent-hover` rather than `--accent`. Hover over an already-selected row SHALL deepen the wash to `--accent-tint-strong`.

Hover state on an UNSELECTED row SHALL render `background: var(--surface-2)` uniformly on every row, regardless of depth, with no accent bar and no glow, except a pull-request row carrying the passing wash, which deepens to the full `--ok-tint` instead, and one carrying the pending wash, which deepens to the full `--accent-tint` (see *Build Mark* in the `spec-browser` capability). A completed change row is no exception: it carries no wash of its own (see the *Completion Styling* requirement), so it hovers as every other row does. Keyboard focus SHALL render the `--shadow-focus` recipe (a `--bg`-colored gap, then a 2px `--accent` ring, then an `--accent-glow` halo) via `box-shadow` with `outline: none`, replacing the previous flat outline — except on a workspace-tree row, which SHALL draw a 2px `--accent` ring INSIDE its own box. Tree rows span a scroll port that clips them, and the row beneath paints over the edge between them, so an outer ring there shows as two slivers.

The prior prohibition on an `--accent-tint` selection background is explicitly LIFTED; the wash + bar + glow together are the selection signal. A fill on a tree row SHALL mean selection, hover or a pull request's passing or pending checks, and nothing else: a completed change row has no wash. The passing wash and the pending wash are fainter than the selection fill, take no edge and no glow, and are replaced by the selection fill on a selected row, so they never compete with it. The pending wash is the accent tint thinned, so in a theme whose selection fill is the accent tint a pending row is told from the selected one by the depth of the fill and by the selected row's edge.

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

#### Scenario: A passing pull-request row is washed, and selection replaces the wash

- **WHEN** an unselected pull-request row's checks are passing
- **THEN** the row carries the faint done-green wash, with no bar and no glow
- **AND** hovering deepens it to `--ok-tint`, and selecting the row replaces it with the selection fill and edge

#### Scenario: A pending pull-request row is washed, and selection replaces the wash

- **WHEN** an unselected pull-request row's checks are pending
- **THEN** the row carries the faint accent wash, with no bar and no glow
- **AND** hovering deepens it to `--accent-tint`, and selecting the row replaces it with the selection fill and edge

### Requirement: Outlined Chip Badges

Status badges (e.g., `DIVERGED`, branch-name labels, change-id labels, count badges) SHALL render as outlined chips with `border: 1px solid <color>`, `background: transparent`, `text-transform: uppercase` (where applicable), `letter-spacing: 0.05em`, `font-family: var(--font-mono)`, and `font-size: var(--text-xs)`. The previous tinted-fill pill style MUST NOT be used.

Where horizontal space is tight, a status indicator MAY collapse to a 4px circular dot rendered in the same color (`--warn` for problem states, `--ok` for healthy states). A dot indicator SHALL always carry a `title` attribute with the full label for hover disclosure and accessibility.

A pull request's build mark (see *Build Mark* in the `spec-browser` capability) is a stroked glyph, neither a chip nor a status dot, and carries no fill beyond its own lines and no glow. Passing and pending checks are not a mark on a tree row or a chip but the passing wash and the pending wash defined there.

Informational chips and status dots SHALL remain outlined / transparent and SHALL NOT carry any `box-shadow` glow or halo. The one exception to transparency is a pull-request chip whose checks are passing or pending, which keeps its outline and its neutral ink and takes the passing wash or the pending wash behind them. The accent and status glow tokens (`--accent-glow`, `--shadow-accent`, `--shadow-accent-strong`, `--glow-ok`) are reserved EXCLUSIVELY for the selected tree row, the primary button, focused inputs, the focus ring, and the in-progress meter.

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
