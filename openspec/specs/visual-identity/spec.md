# visual-identity Specification

## Purpose

Defines the **Mycelium** theme of the `theme-system` capability — the indigo identity SpecForge shipped before themes were selectable — together with the design-token vocabulary every theme shares. It covers the token layer (color, type, space, radii, borders), the typography system, the single accent color, the row-selection model, the outlined chip / status-dot vocabulary, the inline SVG icon set, the macOS hidden inset titlebar layout, and the markdown-body type pass. The colours, depth and treatments pinned here hold when Mycelium is active; its type sizes, line heights and spacing are the Forge theme's, and its type families are Inter for interface and prose with Meslo for code and identifiers (see the *Pinned Values Describe the Mycelium Theme* requirement, which also says which older pixel figures in this capability are superseded). The other themes are not constrained by these values; what they share is the token names and the legibility floors of `theme-system`.

## Requirements

### Requirement: Design Token Layer

The application SHALL expose a single vocabulary of design tokens as CSS custom properties. The *names* are shared by every theme of the `theme-system` capability; the *values* SHALL be supplied by the active theme, with that theme's dark-scheme values applied when the resolved scheme is dark (see the *The Scheme Is a Selectable Preference* requirement in the `theme-system` capability). All UI chrome (sidebar, tree rows, detail pane, settings, badges, buttons, dividers) SHALL consume these tokens rather than inline literal color, size, spacing, or radius values, and rules that are not part of a theme SHALL contain no identity value of their own.

The token set SHALL include, at minimum:

- Color: `--bg`, `--surface`, `--surface-2`, `--surface-3`, `--border`, `--border-strong`, `--text`, `--text-muted`, `--text-faint`, `--accent`, `--accent-hover`, `--accent-active`, `--accent-strong`, `--accent-tint`, `--accent-tint-strong`, `--accent-glow`, `--ok`, `--warn`.
- Elevation: `--border-hairline-top`, `--shadow-0`, `--shadow-1`, `--shadow-2`, `--shadow-3`, `--shadow-accent`, `--shadow-accent-strong`, `--glow-ok`, `--shadow-focus`, `--sidebar-edge`.
- Type sizes: `--text-xs`, `--text-sm`, `--text-base`, `--text-md`, `--text-lg`, `--text-xl`, `--text-2xl`.
- Type families: `--font-ui`, `--font-mono`.
- Line heights: `--leading-tight`, `--leading-prose`, `--leading-code`.
- Space: `--space-1` (4px), `--space-2` (8px), `--space-3` (12px), `--space-4` (16px), `--space-5` (24px), `--space-6` (32px), `--space-7` (48px).
- Radii: `--radius-sm`, `--radius`, `--radius-md`.

Every theme SHALL define every token of the vocabulary in both schemes, so that no rule resolves a token to nothing under any theme. A theme that does not use a treatment SHALL define its token to the neutral value (for example an elevation token of `none`) rather than leave it undefined. The space scale is the same in every theme.

In the Mycelium theme the type-size and line-height tokens SHALL resolve to the Forge theme's values: type sizes `--text-xs` 13px, `--text-sm` 14px, `--text-base` 15px, `--text-md` 15px, `--text-lg` 17px, `--text-xl` 22px, `--text-2xl` 30px; line heights `--leading-tight` 1.5, `--leading-prose` 1.6, `--leading-code` 1.6. Its radii remain its own: `--radius-sm` 4px, `--radius` 6px, `--radius-md` 8px.

In the Mycelium theme the neutral surfaces SHALL form a four-step ladder `--bg` → `--surface` → `--surface-2` → `--surface-3`, each a genuinely distinct value so that stacked surfaces read as separate planes. `--border` SHALL be a quiet DECORATIVE hairline that is never the sole signal of a control boundary; `--border-strong` SHALL be the LOAD-BEARING control edge. The elevation tokens SHALL carry plane separation (a drop shadow plus a 1px inner top-light via `--border-hairline-top`) so that depth does not depend on the hairline.

The pre-existing legacy custom properties `--row-hover`, `--row-selected`, `--text-muted` (in its previous untyped form), `--divider`, and `--divider-hover` SHALL be removed once their callers consume the new tokens.

#### Scenario: Tokens defined on :root

- **WHEN** the application stylesheet is loaded and any theme is active
- **THEN** the root element resolves the full color, elevation, type, space, radii, and border token set to that theme's values
- **AND** every UI rule in the stylesheet references at least one token rather than a literal value (color literals are permitted only inside a theme's token definitions and inside a theme's syntax-highlight palette)

#### Scenario: Type-size tokens render at the retuned px values

- **WHEN** the application stylesheet is loaded and the Mycelium theme is active
- **THEN** `--text-xs` resolves to 13px, `--text-sm` to 14px, `--text-base` to 15px, `--text-md` to 15px, `--text-lg` to 17px, `--text-xl` to 22px, and `--text-2xl` to 30px
- **AND** `--leading-tight` resolves to 1.5

#### Scenario: Dark mode token overrides

- **WHEN** the resolved scheme is dark
- **THEN** the active theme's dark values override at least `--bg`, `--surface`, `--surface-2`, `--surface-3`, `--border`, `--border-strong`, `--text`, `--text-muted`, and `--text-faint`
- **AND** in the Mycelium theme the drop-shadow alphas and accent rgba of the elevation tokens are redefined for the dark scheme
- **AND** the accent and status tokens otherwise remain consistent in intent across light and dark

#### Scenario: Every theme defines the whole vocabulary

- **WHEN** each theme is activated in turn, in light and in dark
- **THEN** every token of the vocabulary resolves to a value under each

### Requirement: Accent Color

The application SHALL use a vivid indigo accent system in the indigo/violet family. The raw macOS system blue (`rgb(0, 122, 255)`) MUST NOT appear in user-visible chrome.

In the dark scheme the accent tokens SHALL be: `--accent` `#7c8cff` (the ink/line color used for links, the selection bar, focus rings, syntax-highlight titles, and the edge and knob of a settings switch that is on — see the *Settings Switch Control* requirement — while markdown task checkboxes are status glyphs in the ok family per the *Markdown Task-Checkbox Treatment* requirement, not accent-coloured controls); `--accent-hover` `#93a1ff` (hover BRIGHTENS on dark); `--accent-active` `#5d6ef0` (pressed); `--accent-strong` `#4f5fe0` (the fill-under-white-text surface, used ONLY as the primary-button background, where the white label SHALL reach at least 4.5:1 — `#4f5fe0` yields 5.19:1); `--accent-tint` `rgba(124, 140, 255, 0.14)`; `--accent-tint-strong` `rgba(124, 140, 255, 0.22)`; `--accent-glow` `rgba(124, 140, 255, 0.35)`.

In the light scheme the accent SHALL hold its indigo identity with the INVERSE hover direction (on a light background, lift = darken): `--accent` `#4f5bd9`, `--accent-hover` `#3f4bc4`, `--accent-active` `#3a46b8`.

The accent SHALL appear FILLED or GLOWING in exactly four places — the selected tree row, the primary button, the in-progress task-progress meter, and the favorite star on a favorited change row (a solid `--accent` star glyph, glow-free; see the *Change-Row Favorite Toggle* requirement in the `spec-browser` capability) — plus focused inputs and the focus ring. Everywhere else (links, informational chips, status dots, settings switches) the accent or status color SHALL be ink/outline only and SHALL carry no fill or glow. The sanctioned *done* fills — the completion mark in the row grammar and the checked markdown task checkbox in the document surface (see the *Outlined Chip Badges* and *Markdown Task-Checkbox Treatment* requirements) — are the only status-colour fills beyond the in-progress meter's sanctioned `--ok` fill (see the *Task Progress Meter* requirement), and both carry no glow.

#### Scenario: Accent stays in the indigo family

- **WHEN** the application stylesheet is inspected
- **THEN** the `--accent` family resolves to an indigo/violet hue (approximately hue 231)
- **AND** the raw macOS system blue `rgb(0, 122, 255)` does not appear in any user-visible chrome

#### Scenario: Accent is filled or glowing in exactly four places

- **WHEN** the UI is rendered
- **THEN** an accent fill or glow appears only on the selected tree row, the primary button, the in-progress meter, the favorited row's solid star, focused inputs, and the focus ring
- **AND** the favorite star's fill carries no glow
- **AND** links, informational chips, status dots and settings switches render their color as ink/outline with no fill or glow

#### Scenario: Primary button uses the accent

- **WHEN** a primary button is rendered (for example "Add workspace" in settings)
- **THEN** its background is `--accent-strong` with a white label at at least 4.5:1
- **AND** its hover background is `--accent-hover` and its pressed background is `--accent-active`

#### Scenario: Links in rendered markdown use the accent

- **WHEN** the detail pane renders an `<a>` element from markdown
- **THEN** the link color is `--accent`
- **AND** a link rendered on a selected row uses `--accent-hover` so it clears AA on the selection wash

### Requirement: Cool Neutral Palette

Neutral tokens SHALL carry a slight blue tint rather than pure gray, with no warm drift and no system blue. The dark-scheme neutrals SHALL be: `--bg` `#0a0d12`, `--surface` `#13171e`, `--surface-2` `#1b212b`, `--surface-3` `#242c38`, `--border` `#2b323d`, `--border-strong` `#6a7587`, `--text` `#f1f4f8`, `--text-muted` `#a3aebf`, `--text-faint` `#7d889a`. The previous `rgba(127, 127, 127, …)` helper pattern MUST NOT appear in the stylesheet.

The neutrals SHALL satisfy these contrast floors:

- `--text-muted` SHALL clear at least 4.5:1 on `--surface` and `--surface-2` (it carries information; 8.01 / 7.21).
- `--text-faint` SHALL clear at least 4.5:1 on `--surface` and `--surface-2` (it carries change-id and mtime, and `--surface-2` is the row-hover fill; 5.01 / 4.51).
- `--border-strong` SHALL clear at least 3:1 on all four neutral planes — `--surface` (3.86), `--surface-2` (3.47), `--surface-3` (3.02), and `--bg` (4.18).

The decorative `--border` is DELIBERATELY below 3:1 against the neutral planes. It SHALL NOT be the sole signal of any control boundary; every load-bearing edge SHALL route to `--border-strong`, and plane separation SHALL be carried by the elevation tokens. This two-tier strategy is the intended treatment for surface boundaries and is not a contrast defect.

In the light scheme `--text-faint` darkens to `#687380` (4.82:1 on `--surface`, 4.50:1 on `--surface-2`, 4.70:1 on `--bg` — the previous `#6f7a86` measured only 4.37:1 on `--surface`, under the faint floor above despite its recorded ~4.7:1) and `--surface-3` is `#edf0f5`; the other light neutrals are unchanged.

#### Scenario: No translucent gray helpers remain

- **WHEN** the final stylesheet is inspected
- **THEN** no rule uses `rgba(127, 127, 127, …)` as a fill, border, or text color
- **AND** all neutral surfaces resolve to one of the declared neutral tokens

#### Scenario: Informational neutral text clears AA

- **WHEN** `--text-muted` or `--text-faint` renders informational content on `--surface` or `--surface-2`
- **THEN** its contrast ratio against that surface is at least 4.5:1

#### Scenario: Load-bearing edges route to border-strong

- **WHEN** a control edge is the sole boundary signal (input-hover border, divider hover, the dashed "none" swatch)
- **THEN** it uses `--border-strong`, which clears at least 3:1 on every neutral plane
- **AND** the decorative `--border`, which is below 3:1 by design, is never relied on as the sole boundary signal

### Requirement: Typography System

In the Mycelium theme the application SHALL use Inter Variable as its UI typeface (`--font-ui`) and Meslo as its monospaced typeface (`--font-mono`). Both fonts SHALL be vendored locally as `woff2` files under `src/assets/fonts/` and declared via `@font-face` with `font-display: swap` and a metric-compatible system fallback stack. The typefaces of the other themes are specified by the *The Theme Is a Selectable Preference* requirement in the `theme-system` capability and SHALL be vendored and declared the same way.

Mono SHALL be used as a *type system* across the chrome — not only for code blocks but also for change identifiers, branch names, file paths, and timestamps — so that these elements line up vertically across rows. Task progress is no longer a textual element in the tree row (it renders as a fill meter — see the *Task Progress Meter* requirement), so it is not part of this mono type system.

#### Scenario: Fonts loaded from local assets, not the network

- **WHEN** the application is started offline
- **THEN** the active theme's typefaces render correctly — in Mycelium, Inter and Meslo
- **AND** no network request is made for font files

#### Scenario: Mono applies to identifier-like elements in the tree

- **WHEN** a workspace tree row displays a change ID, branch name, or mtime
- **THEN** that element is rendered in `--font-mono`
- **AND** identifier glyphs of equal character count align vertically across rows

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

### Requirement: Dim Row Style for Missing Artifacts

When the spec-browser capability indicates that a tree row represents a missing artifact, the row SHALL be rendered with a uniform opacity reduction applied to the entire row contents (label, chevron-spacer, and any other row chrome) rather than via a coloured chip, badge, or replacement icon. The opacity reduction SHALL resolve from a single design token so that the dim treatment is consistent across light and dark schemes and across tinted and untinted rows.

- The dim token SHALL resolve to `0.45` in the default theme.
- The dim treatment SHALL NOT alter the row's foreground colour, font, or layout footprint — only its opacity.
- The dim treatment SHALL compose under hover and selection states: an interactive row that becomes dim simultaneously loses pointer interactivity (per the spec-browser capability), so the hover and selection styles are never observed against a dim row in practice; the visual design need not paint a "dim + hovered" combined state.

#### Scenario: Missing artifact row uses the dim opacity token

- **WHEN** an artifact row is rendered for a missing artifact
- **THEN** the row's computed opacity is `0.45`
- **AND** no foreground colour shift, font change, or layout change is applied relative to a non-missing artifact row at the same depth

#### Scenario: Dim treatment composes consistently across tints

- **WHEN** a missing artifact row appears under a tinted top-level workspace row
- **THEN** the dim treatment is the same opacity reduction as for a missing artifact row under an untinted workspace
- **AND** the tint of the parent top-level row is unaffected (the tint is applied at top level only; the dimmed child row continues to sit on the default child-row background, now muted by the opacity reduction)

### Requirement: Uniform Row Grammar Across List Surfaces

All list-row-like surfaces in the application — including but not limited to the workspace tree row, the settings workspaces list row, and any future archived-changes list — SHALL share a common row template: same vertical padding, same horizontal padding, the same divider treatment between rows, and the same hover/selected states defined by the selection model requirement.

#### Scenario: Settings workspaces row matches tree row grammar

- **WHEN** the settings view renders a registered-workspace row
- **THEN** the row uses the same vertical padding, divider color, hover background, and selection border treatment as a workspace tree row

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

### Requirement: Inline SVG Icon Set

The application SHALL replace the placeholder text glyphs `▸`, `▾`, `●`, `✕` with hand-rolled inline SVG components exported from `src/components/icons.tsx`. The set SHALL include, at minimum: `ChevronRight`, `ChevronDown`, `Settings`, `Close`, and `Dot` (filled and outlined variants). Icons SHALL accept `width` and `height` props (default 14px), use `currentColor` for `fill` or `stroke`, and use a consistent `stroke-width` of 1.5 for outlined glyphs. No third-party icon library SHALL be added.

#### Scenario: Chevron in tree rows is an SVG

- **WHEN** a tree row with children renders its disclosure indicator
- **THEN** the indicator is an inline `<svg>` from `icons.tsx`
- **AND** no `▸` or `▾` text character appears in the rendered DOM

### Requirement: macOS Hidden Inset Titlebar Layout

On macOS, the main application window SHALL use a hidden / overlay titlebar so that the system traffic lights float over the top-left of the sidebar. The sidebar background on every platform — including macOS — SHALL render `var(--surface)` via the application stylesheet; no platform-specific transparent fallback or operating-system vibrancy effect is applied beneath the sidebar.

The sidebar MAY render a 1px inner right-edge highlight via `box-shadow: var(--sidebar-edge)` (`inset -1px 0 0 0 rgba(255, 255, 255, 0.03)` in dark, `rgba(0, 0, 0, 0.04)` in light) so that the solid sidebar reads as the front-most plane against the darker detail pane. This is a `box-shadow` on the same solid `--surface` element and introduces NO `NSVisualEffectView` / window-vibrancy material; the solid-background lock is unchanged.

The top of the sidebar SHALL reserve `--space-6` (32px) of safe-area padding on macOS so that traffic-light buttons do not overlap interactive content. The application SHALL provide an explicit drag region across the top 32px of the window on macOS so that the hidden inset titlebar remains draggable; the drag region MAY be either a `data-tauri-drag-region` element or an explicit `getCurrentWindow().startDragging()` call wired to mousedown. The `core:window:allow-start-dragging` permission SHALL be present in the Tauri capabilities ACL so the IPC drag call is allowed.

This layout is a property of the **native desktop window** and applies only there. Whether the frontend is running inside that native window SHALL be determined from the host itself and SHALL NOT be inferred from the browser user-agent string; only once the native host is established may the operating system be distinguished by any means available. The served web UI SHALL NOT reserve the traffic-light safe-area padding and SHALL NOT render the titlebar drag region on any platform or device — including a browser running on macOS, and including a browser whose user-agent reports a `Macintosh` or `Mac OS X` token while running on a mobile or tablet operating system. Because the drag region is an interaction surface layered over the top of the window, rendering it outside the native window would intercept input intended for the content beneath it; the served web UI SHALL therefore leave that area free.

On Windows and Linux, the operating system's default titlebar SHALL be used. The sidebar background SHALL be `var(--surface)`, matching macOS.

#### Scenario: macOS sidebar renders a solid surface background

- **WHEN** the application launches on macOS
- **THEN** the sidebar element's computed background resolves to `var(--surface)`
- **AND** no `NSVisualEffectView` / `window-vibrancy` material is applied to the main window
- **AND** the sidebar MAY carry the `--sidebar-edge` inner box-shadow highlight, which is not a vibrancy material
- **AND** the traffic-light buttons still appear inset over the sidebar's top-left

#### Scenario: macOS sidebar reserves traffic-light safe area

- **WHEN** the application launches on macOS
- **THEN** the `.split-pane-left` element has top padding of `--space-6` (32px)
- **AND** the first sidebar row clears the traffic-light buttons

#### Scenario: Window draggable from the titlebar strip on macOS

- **WHEN** the user presses and holds the primary mouse button anywhere in the top 32px of the window on macOS, outside the settings-toggle button
- **THEN** the window enters native drag mode
- **AND** moving the mouse moves the window

#### Scenario: Served web UI on macOS reserves no titlebar chrome

- **WHEN** the served web UI is loaded in a browser running on macOS
- **THEN** the side panes reserve no traffic-light safe-area padding
- **AND** no titlebar drag region is rendered over the top of the page
- **AND** the full width of the top of the detail pane accepts input

#### Scenario: A Mac-like mobile user-agent does not enable desktop titlebar chrome

- **WHEN** the served web UI is loaded in a browser whose user-agent contains a `Macintosh` or `Mac OS X` token but which is not the native desktop window
- **THEN** the side panes reserve no traffic-light safe-area padding
- **AND** no titlebar drag region is rendered
- **AND** no vertical space is consumed for window controls that do not exist

#### Scenario: Windows and Linux render solid chrome

- **WHEN** the application launches on Windows or Linux
- **THEN** the sidebar background is `var(--surface)`
- **AND** the operating system's default titlebar is used

### Requirement: Markdown Body Adopts the Type System

The markdown view in the detail pane SHALL render body text in `--font-ui` (Inter) at `--text-lg` (16px) with `--leading-prose` (1.65) line-height, inline code in `--font-mono` as unboxed colour-tinted text (a dedicated `--code-fg` colour at `font-weight: 500`, with no fill, border, or radius), and fenced code blocks in `--font-mono` with `--leading-code` (1.5).

The content column SHALL be two-tier. The column itself — the width available to object blocks (tables, fenced code, diagrams, SVG images, display mathematics) — SHALL be bounded by the configured reading width, whose default is 880px, at which fenced code at `--text-md` renders roughly 94 characters per line. Prose blocks — paragraphs, lists, and blockquotes — SHALL additionally be limited to a readable measure of their own font, defaulting to a measure between 70ch and 80ch, so body text wraps well short of the roughly 114 characters the default column would otherwise produce. Headings SHALL keep the full column, so the hairline rules beneath `h1` and `h2` span the whole reading surface; object blocks SHALL likewise keep the full column so wide content does not pay for the prose measure.

Three figures in the paragraph above were re-measured for this revision and differ from the numbers it previously carried: fenced code at the 880px column is ~94 characters rather than ~97 (the earlier figure did not subtract the code well's own padding), the unmeasured column runs ~114 rather than ~110, and the prose measure is as described next. Only the last changes any claim this requirement makes; the other two are recorded so the correction is traceable rather than silent.

The `ch` figures above SHALL NOT be read as character counts. `ch` is the advance of the digit zero, which in the prose font is about 1.3× the width of an average prose character, so the default 74ch measure renders approximately **97** characters per line — not the 74 the unit's name suggests, and not the ~78 an earlier statement of this requirement claimed. The default measure is therefore *above* the 60–90 characters conventionally called comfortable for continuous reading. That is recorded here as a known property of the default rendering rather than corrected, because it is what every existing installation already renders; a reader who wants a comfortable measure selects a narrower reading width (see the `document-width` capability). Any future retune of the default belongs to a change that argues for it on typographic grounds.

Both tiers SHALL be expressed as design tokens rather than as literal widths repeated per rule, so that one relationship is recorded in one place and the identity header above the document cannot fall out of alignment with the column it heads. Every declaration consuming those tokens SHALL carry an explicit fallback to the default rung, because a `max-width` whose custom property does not resolve is invalid at computed-value time and computes to `none` — silently removing the tier the declaration existed to impose.

Which reading width is in force is the `document-width` capability's concern. This requirement fixes the two-tier structure and its default rung; of every other reading width it requires only that the prose tier remain bounded and never exceed the object tier.

The object tier SHALL win wherever the two nest. A prose block that CONTAINS an object block — a fenced code block indented under a numbered step, a table inside a blockquote — SHALL NOT impose the measure on it, since a nested element cannot exceed the width of the block containing it. The narrowing SHALL be lifted from the containing block only, at the granularity of the individual list item, so that plain-prose items in the same list keep the measure.

Inline `<code>` (a `<code>` element not inside a `<pre>`) SHALL render as unboxed text — no background fill, no border, and no border-radius — distinguished from body prose by `--font-mono`, a `font-weight` of 500, and a dedicated `--code-fg` colour token. `--code-fg` SHALL be a hue distinct from `--accent` (which colours markdown links), so inline code and links remain separable even where they sit together, with the mono family reinforcing the distinction. `--code-fg` SHALL be defined per scheme and SHALL clear the AA 4.5:1 contrast floor against the markdown background in both schemes — a darker shade on light, a brighter shade on dark. The same unboxed-text recipe SHALL be used for `.settings-help code`, so the application has ONE inline-code recipe.

Fenced code blocks (`pre`) SHALL render as a lifted well: `--surface` background, 1px `--border`, `--radius`, and `--shadow-2` (which includes the inner top-light), distinct from the unboxed inline code. The `pre code` element SHALL remain transparent and borderless. Blockquotes SHALL render as `--surface-3` aside cards with a 3px accent-at-0.7 left rule and `--text-muted` body.

Markdown-rendering treatments beyond typography, the elevation/aside treatments described here, the block rhythm, table, and syntax-palette treatments (see the *Markdown Block Rhythm*, *Markdown Table Presentation*, and *Syntax Highlight Palette* requirements), and the task-checkbox treatment (see the *Markdown Task-Checkbox Treatment* requirement) — callouts, anchor links, custom code-block chrome — remain out of scope of this requirement and are not sanctioned by it.

#### Scenario: Body text uses Inter at the prose size

- **WHEN** the detail pane renders any markdown paragraph
- **THEN** the paragraph computed `font-family` is `--font-ui`
- **AND** the computed `font-size` is `--text-lg`
- **AND** the computed `line-height` is `--leading-prose`

#### Scenario: Prose wraps at the readable measure while objects keep the column

- **WHEN** the detail pane renders a long paragraph followed by a wide table in a pane wider than the content column, at the default reading width
- **THEN** the paragraph's text wraps at a measure between 70ch and 80ch — approximately 97 rendered characters
- **AND** the table may extend to the full 880px column

#### Scenario: The two tiers keep their relationship at every reading width

- **WHEN** any reading width offered by the `document-width` capability is in force
- **THEN** prose blocks are bounded to a measure rather than filling the column
- **AND** the prose tier is never wider than the object tier

#### Scenario: A tier whose token does not resolve falls back rather than disappearing

- **WHEN** a declaration's width token is unresolvable
- **THEN** the declaration takes the default rung's width through its own fallback
- **AND** neither the prose measure nor the object column is lost

#### Scenario: An object nested in a list keeps the full column

- **WHEN** a list item contains a fenced code block, and a sibling item in the same list contains only prose
- **THEN** the fenced code block renders at the full content column, not at the prose measure
- **AND** the prose-only sibling item still wraps at the measure

#### Scenario: Inline code is unboxed coloured text

- **WHEN** the detail pane renders a `<code>` element that is not inside a `<pre>`
- **THEN** the element has no background fill, no border, and no border-radius
- **AND** the element font-family is `--font-mono`
- **AND** the element font-weight is 500
- **AND** the element colour is `--code-fg`, a hue distinct from `--accent`

#### Scenario: Fenced code block is a lifted well

- **WHEN** the detail pane renders a `<pre>` fenced code block
- **THEN** it renders with a `--surface` background, a 1px `--border`, and `--shadow-2`
- **AND** the inner `pre code` element is transparent and borderless

### Requirement: Markdown Block Rhythm

Every block-level element of the markdown view SHALL take its vertical margins from the application stylesheet: no rendered block may ride a user-agent default margin or a vendor stylesheet margin. Block spacing SHALL form exactly two authored tiers — a prose tier for paragraphs and lists, and a wider object tier shared by every non-prose block (fenced code, display mathematics, tables, diagrams, SVG images, blockquotes) — so a document that interleaves prose with objects presents one consistent rhythm rather than a different gap per element kind. In particular, fenced code blocks (whose margin today is the user-agent `<pre>` default) and display mathematics (whose margin today comes from the bundled KaTeX stylesheet) SHALL be given the object tier's margin by the application stylesheet.

The GFM footnotes section SHALL be visually separated from the document body: a top rule, object-tier or larger top spacing, and footnote text rendered smaller and more muted than body prose. Footnote definitions SHALL NOT read as a continuation of the last paragraph.

#### Scenario: Code and math join the object tier

- **WHEN** the markdown view renders a fenced code block and a display-mathematics block
- **THEN** each computes the same authored vertical margin as a table or a diagram block
- **AND** neither margin comes from a user-agent or vendor stylesheet

#### Scenario: Footnotes are set off from the body

- **WHEN** an artifact uses GFM footnotes
- **THEN** the footnotes section renders below a separating rule with clear top spacing
- **AND** its text is smaller and more muted than body prose

### Requirement: Markdown Table Presentation

Table header cells SHALL render on a surface tier visually distinct from every body-row fill, including the alternating zebra fill, so the header row is identifiable by more than font weight alone. Table cell text SHALL render at `--text-md` — one step below body prose — so dense tables gain column room without a change in table structure. Zebra striping of body rows SHALL be preserved.

#### Scenario: The header row is distinct from zebra rows

- **WHEN** the markdown view renders a GFM table with three or more rows
- **THEN** the header cells' fill differs from the fill of every body row, striped and unstriped alike
- **AND** header text remains bolder than body-cell text

#### Scenario: Table text is one step denser than prose

- **WHEN** the markdown view renders a GFM table
- **THEN** its cell text computes to `--text-md`
- **AND** surrounding body prose remains at `--text-lg`

### Requirement: Syntax Highlight Palette

The syntax-highlight palette SHALL be scheme-aware, and SHALL be one palette for fenced code in the markdown view and for the lines of the diff view (see the `diff-view` capability). Every token class the palette colours (keywords, strings, numbers, types, comments, titles) SHALL clear the AA 4.5:1 contrast floor, in BOTH the light and the dark scheme, against every background it is drawn on: the code well's background, and the diff view's context, added and removed line backgrounds, in the unified and the side-by-side layout alike. The floor SHALL hold for a class coloured by a design token, such as comments at `--text-faint` and titles at `--accent`, exactly as for a class coloured by a literal value. With $$K$$ the palette's token classes, $$B_s$$ the backgrounds above in scheme $$s$$, and $$c_s(k, b)$$ the colour class $$k$$ takes on background $$b$$ in scheme $$s$$:

$$\forall\, s \in \{\text{light},\ \text{dark}\},\ \forall\, k \in K,\ \forall\, b \in B_s:\quad \operatorname{contrast}\big(c_s(k, b),\ b\big) \ge 4.5$$

where $$\operatorname{contrast}$$ is the contrast ratio of a text colour against its background.

Palette colours MAY be literal values (the *Design Token Layer* requirement's syntax-palette carve-out stands), but a literal SHALL then be defined per scheme rather than shared, whenever one value cannot clear the floor on both wells. Where a class's colour, literal or token-driven, cannot clear the floor on every background in $$B_s$$, the diff view SHALL give that class a per-scheme, per-background value on each background where it falls short; such values fall under the same carve-out.

The side-by-side layout's filler cell, the empty cell that a line with no partner faces, SHALL take its background from a neutral design token of its own, distinct in each scheme from each of the context, added and removed line backgrounds. A filler holds no text, so the floor does not apply to it and its background is not in $$B_s$$; that background, with the filler's missing line number, is what tells a filler from an empty line.

#### Scenario: Token colours clear AA on the light code well

- **WHEN** the light scheme is active and the markdown view renders a highlighted fence containing strings, numbers, keywords, types, comments, and titles
- **THEN** each token colour measures at least 4.5:1 against the code well background

#### Scenario: Token colours clear AA on the dark code well

- **WHEN** the dark scheme is active and the markdown view renders the same fence
- **THEN** each token colour measures at least 4.5:1 against the dark code well background

#### Scenario: Token colours clear AA on light diff lines

- **WHEN** the light scheme is active and the diff view renders a highlighted hunk in which a context line, an added line and a removed line each contain strings, numbers, keywords, types, comments, and titles
- **THEN** each token colour measures at least 4.5:1 against the background of the line it is drawn on
- **AND** this holds in the unified layout and in the side-by-side layout

#### Scenario: Token colours clear AA on dark diff lines

- **WHEN** the dark scheme is active and the diff view renders the same hunk
- **THEN** each token colour measures at least 4.5:1 against the background of the line it is drawn on
- **AND** this holds in the unified layout and in the side-by-side layout

#### Scenario: A token-driven class takes its own value where its token falls short

- **WHEN** the diff view draws a comment on an added or removed line whose background `--text-faint` does not clear at 4.5:1 in the active scheme (a removed-line tint such as `#ffebe9` would take it to 4.21:1 in the light scheme)
- **THEN** the comment takes a value for that scheme and that background which measures at least 4.5:1 against it
- **AND** the `--text-faint` token keeps its own value

#### Scenario: The filler cell has its own background

- **WHEN** side by side is in effect, in either scheme, and the diff view renders a change block that removes three lines and adds one blank line
- **THEN** the blank added line faces the first removed line, with its line number, on the added line background
- **AND** the two rows below it show a filler cell in the new column, with no line number, on the filler's own neutral background, which differs from the context, added and removed line backgrounds
- **AND** no contrast floor is measured against the fillers, which hold no text

### Requirement: Flat Tree Row Geometry

The workspace tree row (`.tree-row`) SHALL render without a `border-radius` and without an inline-axis margin (no side gutter between the row and the sidebar edge). The row's tint background, hover background, and selection left bar SHALL therefore fill the row edge-to-edge across the full sidebar width.

This geometry SHALL apply uniformly to every tree row regardless of depth or tint state, so tinted top-level rows and untinted child rows share the same horizontal footprint and the row grammar remains uniform across the tree.

The existing 2px inline-start transparent border (used to reserve space for the selection bar so selected and unselected rows do not shift horizontally) SHALL be preserved — only the corner radius and outer inline margin are removed.

#### Scenario: Tree row renders edge-to-edge

- **WHEN** a workspace tree row is rendered
- **THEN** the row's computed `border-radius` is `0`
- **AND** the row's computed inline-axis margin (left and right) is `0`
- **AND** the row's tint or hover background extends from the sidebar's inline-start edge to its inline-end edge without any gutter

#### Scenario: Tinted and untinted rows share row geometry

- **WHEN** a tinted top-level workspace row is rendered above an untinted child row
- **THEN** both rows resolve to the same `border-radius` (`0`) and the same inline margin (`0`)
- **AND** the visible difference between them is only the tint background on the parent, not the row footprint

### Requirement: Markdown Task-Checkbox Treatment

The markdown view SHALL render GFM task-list checkboxes as inline SVG glyphs from the application icon set, NOT as native `<input type="checkbox">` controls. The treatment SHALL apply on every surface that renders markdown through the shared `.markdown-view` renderer (the detail pane, the archive reading view, and the file-browser preview).

The glyphs SHALL render at 16px so they sit flush with the `--text-lg` markdown body text.

A checked task (`- [x]`) SHALL render as a solid `--ok-strong` rounded square with its check knocked out in `--bg` (the plane every markdown surface sits on) — the same knocked-out-check construction as the tree's completion mark (identical check geometry, stroke-width 2.5, round caps and joins in the 24×24 viewBox), squared off, so the two marks read as siblings. The checked glyph SHALL carry no `box-shadow` glow or halo. An unchecked task (`- [ ]`) SHALL render as an outlined square stroked in `--text-faint` with no fill. The pending box is a meaningful status boundary, so its ink SHALL clear the 3:1 non-text floor on `--bg` in both schemes (`--text-faint`: 4.70:1 light / 5.43:1 dark); the light scheme's `--border-strong` (1.53:1 on `--bg`) is decorative-grade there and MUST NOT carry this boundary.

The checkbox is a STATUS glyph, not a control: it SHALL NOT use the accent family, preserving the accent-fill discipline of the *Accent Color* requirement. The checked fill SHALL be `--ok-strong` (the AA-clearing foreground "done" green), NOT `--ok` (which stays reserved as the in-progress meter fill).

A checked task's line text SHALL render in `--text-faint` with NO line-through — on this surface the glyph is the colour-independent "done" signal (unlike the tree's leaf-task rows, which carry no glyph and strike their labels). The dimming cascades to nested content of the checked task, EXCEPT that a pending (unchecked) task line nested under a checked task SHALL keep the default `--text` colour.

The glyphs SHALL remain inert — satisfying the spec-browser *Read-Only Viewer* requirement structurally, with no click behaviour to suppress — and SHALL expose checkbox semantics to assistive technology: an element with `role="checkbox"`, `aria-checked` reflecting the task state, and `aria-disabled="true"`, without introducing a keyboard focus stop per task line.

The settings view's on/off controls are real interactive controls, not markdown status glyphs. They SHALL render as the settings switch (see the *Settings Switch Control* requirement), a native checkbox input exposed as a switch, unaffected by this glyph treatment.

#### Scenario: Checked task renders the filled done glyph

- **WHEN** the detail pane renders a `tasks.md` line `- [x] <label>`
- **THEN** the line's leading glyph is a 16px solid `--ok-strong` rounded square with a `--bg` knocked-out check matching the completion mark's check construction
- **AND** no native `<input>` element is rendered for the task line
- **AND** the glyph carries no glow

#### Scenario: Unchecked task renders the outlined pending glyph

- **WHEN** the detail pane renders a `tasks.md` line `- [ ] <label>`
- **THEN** the line's leading glyph is a 16px outlined square stroked in `--text-faint` with no fill
- **AND** the stroke ink clears 3:1 against `--bg` in both colour schemes

#### Scenario: Checked line text dims without strikethrough

- **WHEN** a task line is checked
- **THEN** its line text renders in `--text-faint`
- **AND** it carries no line-through decoration

#### Scenario: Pending subtask under a checked parent keeps full-strength text

- **WHEN** an unchecked task line is nested under a checked task line
- **THEN** the nested pending line's text renders in the default `--text` colour

#### Scenario: Checkbox state reaches assistive technology without a focus stop

- **WHEN** a task checkbox glyph is rendered
- **THEN** it exposes `role="checkbox"` with `aria-checked` matching the task state and `aria-disabled="true"`
- **AND** it is not keyboard-focusable

#### Scenario: Settings toggle keeps its native control rendering

- **WHEN** the settings view renders an on/off setting (for example notifications)
- **THEN** it renders a native checkbox input exposed with `role="switch"` and drawn as the settings switch
- **AND** it is unaffected by the markdown glyph treatment

#### Scenario: Treatment applies on every markdown surface

- **WHEN** the archive reading view or the file-browser preview renders markdown containing task lines
- **THEN** the task checkboxes render with the same glyph treatment as the detail pane

### Requirement: Settings Switch Control

Every on/off setting in the settings view SHALL be operated by one **settings switch** (see the *Settings Rows* requirement in the `settings-view` capability). The switch SHALL be a native checkbox input exposed to assistive technology with `role="switch"`. It thereby keeps the native control's keyboard operation, label association and checked state, but SHALL be drawn as a fully rounded track holding a round knob rather than with the platform's checkbox appearance.

The switch SHALL draw its two states as follows:

- **Off.** The track SHALL render `--surface-2` with a `--border-strong` edge, and the knob SHALL sit at the leading end in `--text-faint`.
- **On.** The track's edge and the knob SHALL render in `--accent`, with the knob at the trailing end, and the track SHALL keep a neutral `--surface` background.

In neither state SHALL the switch carry an accent fill or glow, which preserves the accent-fill discipline of the *Accent Color* requirement. The accent is the switch's ink, exactly as it is the selected segment's border in the settings view's multi-way choices. Because the knob's position differs between the states, the state SHALL remain legible without relying on colour.

When focused from the keyboard, the switch SHALL show the application's keyboard-focus ring. The knob SHALL move with a short transition, and with no transition when `prefers-reduced-motion: reduce` is set. A switch whose row title does not also operate it SHALL present the enlarged hit area the *Interactive Targets Meet a Minimum Size on Coarse Pointers* requirement in the `touch-input` capability requires of a bounded control, on a device whose primary pointer is coarse. An example is the switch in a registered-workspace row.

#### Scenario: A switch that is on is drawn in accent ink

- **WHEN** a settings switch is on
- **THEN** its track's edge and its knob render in `--accent`
- **AND** its track carries no accent fill and no glow
- **AND** its knob sits at the trailing end

#### Scenario: A switch that is off is neutral

- **WHEN** a settings switch is off
- **THEN** its track renders `--surface-2` with a `--border-strong` edge
- **AND** its knob renders in `--text-faint` at the leading end

#### Scenario: The switch is a native control exposed as a switch

- **WHEN** a settings switch is rendered
- **THEN** it is an `<input type="checkbox">` exposed with `role="switch"`
- **AND** pressing Space while it is focused flips it

#### Scenario: The state reads without colour

- **WHEN** a settings switch is rendered in either state
- **THEN** the knob's position alone distinguishes on from off

#### Scenario: Reduced motion moves the knob without a transition

- **WHEN** `prefers-reduced-motion: reduce` is set and a settings switch flips
- **THEN** the knob moves to its new end without a transition

### Requirement: Pinned Values Describe the Mycelium Theme

This capability specifies the **Mycelium** theme of the `theme-system` capability. Every concrete value and treatment it pins — hex and rgba colours, radii, the Inter typeface, the elevation and glow recipes, the row-selection model, the chip and status-dot vocabulary, the task-progress meter, the markdown type pass and the syntax-highlight palette — SHALL hold when the Mycelium theme is active, and SHALL NOT be read as constraining the Forge, Blueprint or Folio themes.

Mycelium keeps its indigo identity but not its original density. Its type sizes, line heights, document body size and the spacing of its rows and controls SHALL be those of the Forge theme, so that Mycelium is as spacious as the default and no text in it renders smaller than 13px; and its monospaced typeface SHALL be Meslo (see the *Typography System* requirement). Where another requirement of this capability states a type size, a line height, a row height or a padding in pixels, or names JetBrains Mono, that figure describes Mycelium as it shipped before themes existed and is superseded by this paragraph; the colours, depth, selection model, chip vocabulary and label casing those requirements specify are unaffected.

What every theme shares is the token *vocabulary* (see the *Design Token Layer* requirement) and the legibility floors (see the *Every Theme Meets the Same Legibility Floors* requirement in the `theme-system` capability). Where a requirement of this capability states a contrast floor, that floor applies to Mycelium through this capability and to every theme through `theme-system`.

Parts of this capability that are not a matter of identity apply under every theme: the inline SVG icon set, the macOS hidden inset titlebar layout and its traffic-light clearance, and the uniform row grammar's structure (which elements a row has, and in what order).

#### Scenario: Mycelium renders the pinned values

- **WHEN** the Mycelium theme is active in the dark scheme
- **THEN** `--accent` resolves to `#7c8cff` and `--bg` to `#0a0d12`
- **AND** the UI typeface is Inter Variable and the monospaced typeface is Meslo

#### Scenario: Mycelium is as spacious as Forge

- **WHEN** the same view is rendered in Mycelium and in Forge
- **THEN** every type-size and line-height token resolves to the same value in both
- **AND** rows and controls have the same padding and height in both
- **AND** no text in Mycelium is smaller than 13px

#### Scenario: Another theme is not held to Mycelium's values

- **WHEN** the Forge theme is active
- **THEN** its accent, neutrals, typefaces, type sizes and selection treatment are Forge's own
- **AND** no requirement of this capability is violated by their differing from the values pinned here

#### Scenario: Identity-free structure holds in every theme

- **WHEN** the desktop application runs on macOS in any theme with the sidebar hidden
- **THEN** the detail pane reserves the traffic-light clearance this capability specifies

### Requirement: Dashboard Section Rhythm

The Dashboard SHALL lay its sections (the hero, the haul, each card, the heatmap and the commit garden) out as one column with one gap between them, `--space-5` (24px), and no section SHALL set a block margin of its own. Cards and haul tiles SHALL take `--space-5` padding.

In a window 720px wide or narrower the section gap and the card and tile padding SHALL be `--space-4` (16px), and the Dashboard's inline padding SHALL be `--space-4`.

Inside a card, the title, a group heading and the text of a row SHALL share one leading edge. A row's hover wash SHALL extend past that edge into the card's padding rather than indenting the row's text. A row SHALL never extend past its card's padding, whether it renders as a button or as a link.

#### Scenario: Sections are evenly spaced

- **WHEN** the Dashboard renders its hero, haul and cards in a window wider than 720px
- **THEN** each section is `--space-5` from the next

#### Scenario: Card content shares one edge

- **WHEN** the Waiting on you card renders a group of pull requests
- **THEN** the card's title, the group's heading and each row's glyph start at the same inline position

#### Scenario: A link row stays inside its card

- **WHEN** a queue row renders as a link in the browser skin
- **THEN** the row's trailing content ends at the card's padding edge, where a ships row's does

### Requirement: Completion Styling

The workspace tree SHALL render completion in the success-green family rather than in a muted or dimmed neutral, so that a finished item reads as complete at a glance. This applies at three levels — the milestone completion glyph, a completed change's rail, and a completed leaf task — and at every level a colour-independent shape carries the "done" meaning while green provides reinforcement (so the signal survives colour-vision deficiency).

A dedicated foreground token `--ok-strong` SHALL provide the "done" green for the foreground marks, distinct from `--ok` (which is tuned as the fill inside the outlined task-progress meter). `--ok` used as a foreground on the light scheme's white `--surface` is only ~2.6:1 — below AA for text and below the 3:1 non-text floor — so `--ok-strong` SHALL be a deeper green: `#047857` on light (≥4.5:1 on `--surface`) and `#34d399` on dark (9.34:1 on `--surface`). `--ok` retains its role as the progress-meter fill and as the source hue for the `--ok-tint` tokens.

A token pair `--ok-tint` / `--ok-tint-strong` SHALL stay defined in every theme as a success wash and its deepened variant, for surfaces that need one. No completed change row uses it (see below); a pull-request row whose checks are passing does, thinned, as its passing wash (see *Build Mark* in the `spec-browser` capability). The pair mirrors the `--accent-tint` / `--accent-tint-strong` selection-wash pair: `--ok-tint` SHALL use the `--accent-tint` alpha and `--ok-tint-strong` the `--accent-tint-strong` alpha over the `--ok` hue, in both schemes, so text contrast on it is no worse than on the already-accepted selection wash. These wash tokens SHALL derive from `--ok` (the bright green), not from `--ok-strong` (a foreground colour).

**Milestone completion glyph.** When a Section, the Tasks artifact node, or a whole change/instance is fully complete, the trailing completion glyph SHALL render as a solid `--ok-strong` disc with a knocked-out check (a check in `--surface`, punched through to the surface plane), NOT as a muted outline checkmark. This disc is the *done* fill sanctioned by the *Outlined Chip Badges* requirement. It SHALL carry no `box-shadow` glow or halo. It SHALL be visually distinct from a 4px status dot — larger (on the order of 15px) and carrying an interior check — so it is not mistaken for a status dot. A workspace-tree change row is the exception to the disc: its completion is the full task-progress meter in `--ok-strong` (see *Task Progress Meter*), and it renders no disc, because a check on a tree row is kept for a pull request's build (see *Build Mark* in the `spec-browser` capability).

**Completed-change rail.** A completed change row SHALL render its left rail in `--ok-strong`, replacing the workspace-palette-colour rail (`tree-row--rail-{color}`) it would otherwise show. The rail is **additive** reinforcement layered on the row's full task-progress meter: the full track (a colour-independent shape, since an unfinished meter is never drawn full) remains the primary "done" signal and SHALL NOT be removed. The row SHALL NOT wash its body: a finished change is the least pressing row in the tree and SHALL NOT be its loudest, and a fill on a tree row is kept for selection and hover (see the *Tree Row Selection Model* requirement). A completed change row therefore hovers and is selected exactly as any other row, and selection overrides its rail.

**Completed leaf task.** A completed leaf task row SHALL render its label in `--ok-strong` and SHALL retain its `text-decoration: line-through`. The line-through is the colour-independent "done" signal for a leaf task (which carries no glyph); the green is reinforcement. A completed leaf task SHALL NOT receive the filled completion disc — the disc is reserved for milestone completion (Section / change), keeping the atom lighter than the milestone.

The foreground green `--ok-strong` covers the disc fill, the rail, and the completed-task label; the disc's knocked-out check resolves from `--surface`. `--ok-strong` clears AA for the completed-task text in both schemes, and `--text`, `--text-muted` and `--text-faint` on the `--ok-tint` wash clear at least 4.5:1 in both schemes of every theme, Mycelium's faint tone excepted as it is on the selection fill.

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

### Requirement: Bundled Typefaces Carry Their Licences

SpecForge SHALL ship, with the typefaces it bundles, one text that names every bundled font file and gives its family's copyright notice and the full text of its licence. Where a licence asks for changes to be stated, the text SHALL state them. The text SHALL be readable inside the product (see the *The Appearance Group Shows the Font Licences* requirement in the `settings-view` capability).

#### Scenario: Every bundled font is covered

- **WHEN** the licence text is compared with the `woff2` files under `src/assets/fonts/`
- **THEN** every file is named in the text
- **AND** each family has its copyright notice and the full text of its licence

#### Scenario: A modified font says so

- **WHEN** the entry for Meslo is read
- **THEN** it states that the files were subset and converted from the upstream release
- **AND** it includes the notices Meslo inherits from the fonts it derives from

### Requirement: Every Bundled Font File Is Named in the Licence Text

An automated test SHALL fail when a font file under `src/assets/fonts/` is not named in the licence text.

#### Scenario: A font added without a licence fails the tests

- **WHEN** a `woff2` file is added under `src/assets/fonts/` and the licence text does not name it
- **THEN** the frontend test suite fails and names the file
